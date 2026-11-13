"""Public AI creates a parented playable level + compound rig, then exports a real GPU Player."""
from __future__ import annotations
import argparse,hashlib,json,math,os,shutil,subprocess,tempfile,time,uuid
from pathlib import Path
from smoke_studio import Bridge
ROOT=Path(__file__).resolve().parents[1]

def run(executable,output,backend):
    output.mkdir(parents=True,exist_ok=True);client=None;checks=[]
    with tempfile.TemporaryDirectory(prefix='torutgen-physics-hierarchy-') as temporary:
        directory=Path(temporary);shutil.copytree(ROOT/'examples/playable/harvest-run',directory/'project');project=directory/'project/game.scene.json';endpoint='torutgen-physics-'+uuid.uuid4().hex
        with (output/'server.log').open('w',encoding='utf-8') as log:
            server=subprocess.Popen([str(executable),'--project',str(project),'--output-dir',str(output),'--backend',backend,'--endpoint',endpoint],stdout=log,stderr=log,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
            try:
                time.sleep(.8);assert server.poll() is None;client=Bridge(executable,output,project,endpoint)
                source=client.tool('scene_inspect');guard={'project_id':source['project_id']};group,rig,sensor,target=[str(uuid.uuid4()) for _ in range(4)]
                def apply(commands):
                    current=client.tool('scene_inspect');return client.tool('scene_apply',{**guard,'base_revision':current['revision'],'commands':commands})
                def spawn(id,name,position,parent=None,rotation=None,scale=None):return {'op':'spawn_entity','id':id,'name':name,'kind':'empty','parent':parent,'transform':{'position':position,'rotation_degrees':rotation or [0,0,0],'scale':scale or [1,1,1]},'color':[1,1,1]}
                script='fn tick(ctx){let seen=false;if ctx.state.contains("seen"){seen=ctx.state.seen;}for c in ctx.contacts{if c.name=="Physics target" && c.entered{seen=true;}}#{state:#{seen:seen},actions:[#{op:"game",values:#{physics_probe:seen}}]}}'
                current=client.tool('scene_inspect');asset=client.tool('script_create',{**guard,'base_revision':current['revision'],'filename':'assets/physics-probe.rhai','name':'Physics probe','source':script,'license':{'identifier':'LicenseRef-Project-Authored','attribution':'Local QA-authored physics probe','source_url':'local:project'}})['asset']['id']
                commands=[spawn(group,'Playable level',[7,0,-5],rotation=[0,30,0],scale=[2,2,2]),spawn(rig,'Physics rig',[100,2,0]),{'op':'set_component','id':rig,'component':{'type':'rigid_body','data':{'mode':'kinematic'}}},{'op':'set_component','id':rig,'component':{'type':'behavior','data':{'script':asset}}}]
                # Motion is local. This is the inverse-parent vector for one world X unit/second.
                commands.append({'op':'set_component','id':rig,'component':{'type':'motion','data':{'linear_velocity':[math.cos(math.pi/6)/2,0,math.sin(math.pi/6)/2]}}})
                commands.extend([spawn(sensor,'Compound sensor',[0,0,0],rig),{'op':'set_component','id':sensor,'component':{'type':'collider','data':{'sensor':True,'half_extents':[.2,.2,.2]}}},spawn(target,'Physics target',[101,2,0]),{'op':'set_component','id':target,'component':{'type':'collider','data':{'half_extents':[.1,.1,.1]}}}])
                commands.append({'op':'reparent','ids':list(source['entities'])+[rig,target],'parent':group,'keep_world':True});apply(commands)
                current=client.tool('scene_inspect');player=json.loads((project.parent/'game-info.json').read_text())['player'];assert current['entities'][player]['parent']==group;assert current['entities'][sensor]['parent']==rig
                client.tool('scene_save',guard);canonical=client.tool('scene_inspect');disk=project.read_bytes()
                client.tool('editor_command',{**guard,'command':'layout_scene'});client.tool('editor_select',{**guard,'ids':[sensor]});client.tool('studio_capture',{'name':'hierarchy-physics.png'})
                started=client.tool('runtime_play',{**guard,'base_revision':canonical['revision']});session={**guard,'session_id':started['session_id']};client.tool('runtime_pause',session)
                assert client.tool('runtime_status')['physics']['compound_colliders']==1
                client.tool('runtime_set_input',{**session,'actions':{'move_x':1}});client.tool('runtime_step',{**session,'ticks':180});status=client.tool('runtime_status')
                assert status['game']['phase']=='won' and status['game']['score']==5,status
                assert status['game']['physics_probe'] is True,status
                checks.extend(['public AI groups real assets, character and colliders under translated/rotated/scaled level while preserving world placement','independent Rigidbody with compound sensor reaches same-tick contacts and reports them to the owning behavior','parented character collects five real assets and wins with existing world input'])
                replay=client.tool('runtime_replay',session);assert client.tool('runtime_verify_replay',{**guard,'replay':replay})['verified'];(output/'win-replay.json').write_text(json.dumps(replay,indent=2),encoding='utf-8');client.tool('studio_capture',{'name':'parented-win.png'})
                client.tool('runtime_stop',session);assert client.tool('scene_inspect')==canonical and project.read_bytes()==disk
                checks.append('nested physics replay matches state hash; Stop preserves source scene, file and hierarchy')
                build=client.tool('project_build',{**guard,'base_revision':canonical['revision'],'name':'physics-hierarchy'});folder=Path(build['directory'])
                for name,digest in build['manifest']['files'].items():assert hashlib.sha256((folder/name).read_bytes()).hexdigest()==digest
                environment={k:os.environ[k]for k in ['SystemRoot','WINDIR','TEMP','TMP','USERPROFILE','LOCALAPPDATA']if k in os.environ};environment['PATH']=str(Path(os.environ['SystemRoot'])/'System32')
                args=[str(folder/'torutgen-player.exe'),'--project',str(folder/'game.scene.json'),'--backend',backend,'--replay',str(output/'win-replay.json'),'--exit-after-frames','5','--capture',str(output/'portable-win.png'),'--report',str(output/'portable-gpu.json')]
                subprocess.run(args,cwd=folder,env=environment,check=True,timeout=60,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
                portable=json.loads((output/'portable-gpu.json').read_text());assert portable['source_unchanged'] and portable['runtime']['game']['phase']=='won' and portable['runtime']['game']['physics_probe'] is True and portable['gpu']['validation_ok'];assert portable['runtime']['physics']['compound_colliders']==1;assert portable['runtime']['state']=='paused' and portable['runtime']['tick']==replay['ticks']
                checks.append('exported Player replays nested character/compound world and renders a won game with system-only PATH')
                engine=client.tool('engine_status');client.tool('engine_shutdown');transcript=client.transcript;client.close();client=None;assert server.wait(timeout=15)==0
                report={'passed':True,'version':engine['version'],'studio_sha256':hashlib.sha256(executable.read_bytes()).hexdigest(),'player_sha256':hashlib.sha256((folder/'torutgen-player.exe').read_bytes()).hexdigest(),'backend':engine['gpu']['backend'],'game':status['game'],'physics':status['physics'],'checks':checks,'limitations':'Native GPU/public MCP and deterministic replay; no physical Windows input or timed human task claim.'}
                (output/'transcript.json').write_text(json.dumps(transcript,ensure_ascii=False,indent=2),encoding='utf-8');(output/'report.json').write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding='utf-8');return report
            finally:
                if client is not None:
                    (output/'transcript.json').write_text(json.dumps(client.transcript,ensure_ascii=False,indent=2),encoding='utf-8');client.abort()
                if server.poll() is None:server.terminate();server.wait(timeout=10)

def main():
    parser=argparse.ArgumentParser();parser.add_argument('--exe',type=Path,default=ROOT/'target/release/torutgen-studio.exe');parser.add_argument('--output',type=Path,required=True);parser.add_argument('--backend',default='auto');a=parser.parse_args();print(json.dumps(run(a.exe.resolve(),a.output.resolve(),a.backend),ensure_ascii=False))
if __name__=='__main__':main()
