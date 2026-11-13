"""Public AI interface → two game outcomes/replays → independent portable Player/GPU."""
from __future__ import annotations
import argparse,hashlib,json,subprocess,time,os
from pathlib import Path
from smoke_studio import Bridge
ROOT=Path(__file__).resolve().parents[1]
def run(exe,project,output,backend):
    output.mkdir(parents=True,exist_ok=True);original=project.read_bytes();info=json.loads((project.parent/'game-info.json').read_text());client=Bridge(exe,output,project,headless=True);checks=[]
    try:
        source=client.tool('scene_inspect');guard={'project_id':source['project_id']};session={}
        def start():
            nonlocal session
            state=client.tool('runtime_play',{**guard,'base_revision':source['revision']});session={**guard,'session_id':state['session_id']};client.tool('runtime_pause',session)
        def step(ticks,actions=None):
            if actions is not None:client.tool('runtime_set_input',{**session,'actions':actions})
            while ticks:n=min(ticks,600);client.tool('runtime_step',{**session,'ticks':n});ticks-=n
            return client.tool('runtime_status')
        start()
        if info['name']=='harvest-run':state=step(180,{'move_x':1})
        else:
            step(30,{})
            # AI reads the level; jump, steer above each landing platform, then settle.
            platforms=sorted([e['components']['transform']['position'][0]for e in source['entities'].values()if e['name'].startswith('Island ')])
            for target in platforms[1:]:
                step(1,{'move_x':1,'jump':True});step(39,{'move_x':1});step(30,{})
                world=client.tool('runtime_inspect',session);position=world['entities'][info['player']]['components']['transform']['position'];assert abs(position[0]-target)<.15 and position[1]>.65,(target,position)
            state=step(12,{'move_x':1})
        assert state['game']['phase']=='won',state
        assert state['game']['score']==(5 if info['name']=='harvest-run'else 1)
        checks+=['AI input completes game','real asset collision triggers update script score','game reaches win state']
        replay=client.tool('runtime_replay',session);verified=client.tool('runtime_verify_replay',{**guard,'replay':replay});assert verified['verified'];(output/'win-replay.json').write_text(json.dumps(replay,indent=2),encoding='utf-8')
        checks+=['deterministic input replay matches world/game/custom-state SHA256']
        restarted=client.tool('runtime_restart',session);session={**guard,'session_id':restarted['session_id']};client.tool('runtime_pause',session);assert client.tool('runtime_status')['game']['score']==0
        if info['name']=='harvest-run':lost=step(5401,{})
        else:lost=step(150,{'move_z':1})
        assert lost['game']['phase']=='lost',lost;checks+=['independent loss condition','restart restores source game']
        client.tool('runtime_stop',session);assert client.tool('scene_inspect')==source and project.read_bytes()==original;checks+=['source scene/file unchanged by gameplay']
        build=client.tool('project_build',{**guard,'base_revision':source['revision'],'name':info['name']});folder=Path(build['directory']);assert not (folder/'assets/Avocado.glb').exists()
        second=client.tool('project_build',{**guard,'base_revision':source['revision'],'name':info['name']});assert second['manifest']==build['manifest'];checks.append('repeated exports of the same input produce identical content manifests')
        for name,digest in build['manifest']['files'].items():assert hashlib.sha256((folder/name).read_bytes()).hexdigest()==digest
        portable=folder/'torutgen-player.exe';portable_project=folder/'game.scene.json'
        # The working directory has no source content or editor. Run the exported executable.
        args=[str(portable),'--project',str(portable_project),'--headless','--replay',str(output/'win-replay.json'),'--report',str(output/'portable-replay.json')]
        clean_env={key:os.environ[key]for key in ['SystemRoot','WINDIR','TEMP','TMP','USERPROFILE','LOCALAPPDATA']if key in os.environ};clean_env['PATH']=str(Path(os.environ['SystemRoot'])/'System32')
        subprocess.run(args,cwd=folder,env=clean_env,check=True,timeout=45,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0));report=json.loads((output/'portable-replay.json').read_text());assert report['runtime']['game']['phase']=='won'and report['source_unchanged']
        args=[str(portable),'--project',str(portable_project),'--backend',backend,'--replay',str(output/'win-replay.json'),'--exit-after-frames','12','--capture',str(output/'portable-win.png'),'--report',str(output/'portable-gpu.json')]
        subprocess.run(args,cwd=folder,env=clean_env,check=True,timeout=45,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0));gpu=json.loads((output/'portable-gpu.json').read_text());assert gpu['gpu']['validation_ok']and gpu['gpu']['frames']>=12 and gpu['runtime']['game']['phase']=='won';assert gpu['runtime']['state']=='paused' and gpu['runtime']['tick']==replay['ticks'];checks+=['portable artifact hashes match','standalone player runs with system-only PATH and without source assets/Studio/Rust','independent GPU game with HUD and win state'];assert not [p for p in folder.rglob('*')if p.suffix in ['.log','.jsonl']or p.name.startswith('.env')]
        (output/'transcript.json').write_text(json.dumps(client.transcript,ensure_ascii=False,indent=2),encoding='utf-8');result={'project':str(project),'engine_version':client.tool('engine_status')['version'],'checks':checks,'build':build,'win_game':state['game'],'loss_game':lost['game'],'replay_sha256':replay['expected_state_sha256'],'gpu':gpu['gpu']};(output/'report.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8');return result
    finally:client.close()
def main():
    p=argparse.ArgumentParser();p.add_argument('--exe',type=Path,default=ROOT/'target/release/torutgen-studio.exe');p.add_argument('--projects',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--backend',default='auto');a=p.parse_args();results={}
    for name in ['harvest-run','island-relay']:results[name]=run(a.exe.resolve(),(a.projects/name/'game.scene.json').resolve(),(a.output/name).resolve(),a.backend)
    print(json.dumps({name:result['checks']for name,result in results.items()}))
if __name__=='__main__':main()
