"""Native hierarchy commands, presentation pacing and graphite UI. No OS input injection."""
from __future__ import annotations
import argparse,hashlib,json,shutil,subprocess,tempfile,time,uuid
from pathlib import Path
from smoke_studio import Bridge
ROOT=Path(__file__).resolve().parents[1]

def measure(client,seconds=2.0):
    before=client.tool('engine_status');start=time.monotonic();time.sleep(seconds)
    after=client.tool('engine_status');elapsed=time.monotonic()-start
    return {'frames_per_second':(after['gpu']['frames']-before['gpu']['frames'])/elapsed,'interval_seconds':elapsed,'presentation':after['gpu'].get('presentation'),'reported_fps':after['fps']}

def run(executable,output,backend):
    output.mkdir(parents=True,exist_ok=True);client=None;checks=[]
    with tempfile.TemporaryDirectory(prefix='torutgen-interaction-') as temporary:
        root=Path(temporary);shutil.copytree(ROOT/'examples/playable/harvest-run',root/'project');project=root/'project/game.scene.json';original=project.read_bytes();endpoint='torutgen-interaction-'+uuid.uuid4().hex
        with (output/'server.log').open('w',encoding='utf-8') as log:
            server=subprocess.Popen([str(executable),'--project',str(project),'--output-dir',str(output),'--backend',backend,'--endpoint',endpoint],stdout=log,stderr=log,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
            try:
                time.sleep(.8);assert server.poll() is None;client=Bridge(executable,output,project,endpoint)
                scene=client.tool('scene_inspect');guard={'project_id':scene['project_id']}
                client.tool('editor_command',{**guard,'command':'layout_scene'})
                parent,child,nested=[str(uuid.uuid4()) for _ in range(3)]
                def apply(commands,**extra):
                    current=client.tool('scene_inspect');return client.tool('scene_apply',{**guard,'base_revision':current['revision'],'commands':commands,**extra})
                def spawn(id,name,parent,position):return {'op':'spawn_entity','id':id,'name':name,'kind':'empty','parent':parent,'transform':{'position':position,'rotation_degrees':[0,0,0],'scale':[1,1,1]},'color':[1,1,1]}
                apply([spawn(parent,'Architecture',None,[5,0,0]),spawn(child,'Group',None,[1,2,3]),spawn(nested,'Nested child',child,[2,0,0])])
                before=client.tool('scene_inspect');apply([{'op':'reparent','ids':[child,nested],'parent':parent,'keep_world':True}])
                moved=client.tool('scene_inspect');assert moved['entities'][child]['parent']==parent;assert moved['entities'][child]['components']['transform']['position']==[-4,2,3];assert moved['entities'][nested]==before['entities'][nested]
                failed=client.tool('scene_apply',{**guard,'base_revision':moved['revision'],'commands':[{'op':'reparent','ids':[parent],'parent':nested,'keep_world':True}]},fail=True);assert 'PARENT_CYCLE' in str(failed);assert client.tool('scene_inspect')==moved
                client.tool('scene_undo',{**guard,'base_revision':moved['revision']});assert client.tool('scene_inspect')['entities']==before['entities']
                checks.append('public reparent preserves world placement and selected descendants, rejects cycles atomically, one undo restores all entities')
                model=next(id for id,a in scene['assets'].items() if a['kind']=='model');model_entity=str(uuid.uuid4());current=client.tool('scene_inspect')
                client.tool('asset_instantiate',{**guard,'base_revision':current['revision'],'asset_id':model,'entity_id':model_entity,'parent':parent})
                assert client.tool('scene_inspect')['entities'][model_entity]['parent']==parent
                client.tool('editor_select',{**guard,'ids':[model_entity]});client.tool('studio_capture',{'name':'hierarchy-theme.png'})
                checks.append('model instantiation accepts a parent, native tree shows expanded selected branch')
                canonical=client.tool('scene_inspect');preferences=client.tool('editor_inspect')['ui']['presentation'];rates={}
                client.tool('editor_preferences',{**guard,'vsync':True,'max_fps':0});time.sleep(.4);rates['vsync']=measure(client)
                assert rates['vsync']['presentation']['mode']=='Fifo'
                client.tool('editor_preferences',{**guard,'vsync':False,'max_fps':30});time.sleep(.4);rates['limited_30']=measure(client)
                assert 20<=rates['limited_30']['frames_per_second']<=34,rates
                client.tool('editor_preferences',{**guard,'vsync':False,'max_fps':0});time.sleep(.4);rates['unlimited']=measure(client)
                modes=rates['unlimited']['presentation']['available_modes'];expected='Immediate' if 'Immediate'in modes else 'Mailbox' if 'Mailbox'in modes else 'Fifo';assert rates['unlimited']['presentation']['mode']==expected
                current_preferences=client.tool('editor_inspect')['ui']['presentation'];client.tool('editor_preferences',{**guard,'max_fps':1},fail=True);assert client.tool('editor_inspect')['ui']['presentation']==current_preferences
                client.tool('editor_command',{**guard,'command':'toggle_focus'});client.tool('editor_preferences',{**guard,'vsync':False,'max_fps':120});client.tool('editor_command',{**guard,'command':'toggle_focus'});assert client.tool('editor_inspect')['ui']['presentation']=={'vsync':False,'max_fps':120}
                client.tool('editor_command',{**guard,'command':'reset_layout'});assert client.tool('editor_inspect')['ui']['presentation']=={'vsync':False,'max_fps':120}
                client.tool('editor_preferences',{**guard,'ui_scale':5,'vsync':True},fail=True);assert client.tool('editor_inspect')['ui']['presentation']=={'vsync':False,'max_fps':120}
                client.tool('editor_preferences',{**guard,**preferences});assert client.tool('scene_inspect')==canonical;assert project.read_bytes()==original
                checks.append('native measured FPS cap, selected presentation mode, unlimited option and focus/layout preference preservation; canonical scene and disk remain unchanged')
                status=client.tool('engine_status');assert status['gpu']['validation_ok'];client.tool('engine_shutdown');transcript=client.transcript;client.close();client=None;assert server.wait(timeout=15)==0
                report={'passed':True,'version':status['version'],'studio_sha256':hashlib.sha256(executable.read_bytes()).hexdigest(),'backend':status['gpu']['backend'],'rates':rates,'checks':checks,'limitations':'One desktop and static scene; egui pointer regression tests are separate from native physical mouse validation.'}
                (output/'report.json').write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding='utf-8');(output/'transcript.json').write_text(json.dumps(transcript,ensure_ascii=False,indent=2),encoding='utf-8')
                return report
            finally:
                if client is not None:
                    (output/'transcript.json').write_text(json.dumps(client.transcript,ensure_ascii=False,indent=2),encoding='utf-8');client.abort()
                if server.poll() is None:server.terminate();server.wait(timeout=10)

def main():
    parser=argparse.ArgumentParser();parser.add_argument('--exe',type=Path,default=ROOT/'target/release/torutgen-studio.exe');parser.add_argument('--output',type=Path,required=True);parser.add_argument('--backend',default='auto');a=parser.parse_args();print(json.dumps(run(a.exe.resolve(),a.output.resolve(),a.backend),ensure_ascii=False))
if __name__=='__main__':main()
