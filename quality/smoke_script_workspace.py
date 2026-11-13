"""Native script workspace plus catalog-to-runtime workflow through public MCP. No OS input."""
from __future__ import annotations
import argparse,hashlib,json,subprocess,tempfile,time,uuid
from pathlib import Path
from smoke_studio import Bridge
ROOT=Path(__file__).resolve().parents[1]

def run(exe,output,backend):
    output.mkdir(parents=True,exist_ok=True);client=None;checks=[]
    with tempfile.TemporaryDirectory(prefix='torutgen-script-workspace-')as temporary:
        project=Path(temporary)/'game.scene.json';endpoint='torutgen-script-'+uuid.uuid4().hex
        with (output/'server.log').open('w',encoding='utf-8')as log:
            server=subprocess.Popen([str(exe),'--project',str(project),'--output-dir',str(output),'--backend',backend,'--endpoint',endpoint],stdout=log,stderr=log,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
            try:
                time.sleep(.8);assert server.poll()is None;client=Bridge(exe,output,project,endpoint)
                scene=client.tool('scene_inspect');guard={'project_id':scene['project_id']};cube=next(iter(scene['entities']));before=scene.copy()
                starters=client.tool('script_templates')['templates'];assert {s['id']for s in starters}=={'empty','spin','contact_score'};assert client.tool('scene_inspect')==before;checks.append('read-only starter catalog shares source and component requirements with Studio')
                scripts={}
                for starter in starters:
                    client.tool('script_validate',{'source':starter['source']})
                    current=client.tool('scene_inspect')
                    created=client.tool('script_create',{**guard,'base_revision':current['revision'],'filename':starter['filename'],'name':starter['title'],'source':starter['source'],'license':{'identifier':'LicenseRef-Test','attribution':'Owned temporary QA fixture','source_url':'local:test'}})
                    scripts[starter['id']]=created['asset']['id']
                client.tool('editor_select',{**guard,'ids':[cube]})
                for key in ['empty','contact_score','spin']:
                    client.tool('editor_command',{**guard,'command':'show_behavior','script_id':scripts[key]})
                deadline=time.monotonic()+10
                while client.tool('editor_inspect')['ui']['script_editor']['asset_id']!=scripts['spin']:assert time.monotonic()<deadline;time.sleep(.03)
                state=client.tool('editor_inspect')['ui']['script_editor'];assert set(state['open'])==set(scripts.values())and not state['dirty'];client.tool('studio_capture',{'name':'behavior-tabs.png'});checks.append('native script selection opens bounded tabs with the correct source and clean state')
                current=client.tool('scene_inspect');client.tool('scene_apply',{**guard,'base_revision':current['revision'],'commands':[{'op':'set_component','id':cube,'component':{'type':'behavior','data':{'script':scripts['spin'],'enabled':True,'parameters':{}}}}]});client.tool('scene_save',guard)
                source=client.tool('scene_inspect');saved=project.read_bytes();started=client.tool('runtime_play',{**guard,'base_revision':source['revision']});session={**guard,'session_id':started['session_id']};client.tool('runtime_pause',session);initial=client.tool('runtime_inspect',session)['entities'][cube]['components']['transform']['rotation_degrees'][1];client.tool('runtime_step',{**session,'ticks':60});rotated=client.tool('runtime_inspect',session)['entities'][cube]['components']['transform']['rotation_degrees'][1];assert abs(rotated-initial-60)<.01
                client.tool('runtime_stop',session);assert client.tool('scene_inspect')==source and project.read_bytes()==saved;checks.append('catalog spin source creates, binds, saves and rotates 60 degrees in 60 ticks; Stop preserves source')
                client.tool('viewport_resize',{'width':1000,'height':680});client.tool('editor_preferences',{**guard,'ui_scale':2.0,'high_contrast':True,'reduced_motion':True});client.tool('editor_command',{**guard,'command':'show_behavior','script_id':scripts['spin']});time.sleep(.15);client.tool('studio_capture',{'name':'behavior-200.png'});status=client.tool('engine_status');assert status['gpu']['validation_ok'];client.tool('engine_shutdown');transcript=client.transcript.copy();client.close();client=None;assert server.wait(timeout=15)==0
                report={'passed':True,'version':status['version'],'backend':status['gpu']['backend'],'studio_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'checks':checks,'source_unchanged_after_play':True,'human_usability_study':'Not run; no OS input'}
                (output/'report.json').write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding='utf-8');(output/'transcript.json').write_text(json.dumps(transcript,ensure_ascii=False,indent=2),encoding='utf-8');return report
            finally:
                if client is not None:client.abort()
                if server.poll()is None:server.terminate();server.wait(timeout=10)

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--exe',type=Path,default=ROOT/'target/release/torutgen-studio.exe');p.add_argument('--output',type=Path,required=True);p.add_argument('--backend',default='auto');a=p.parse_args();print(json.dumps(run(a.exe.resolve(),a.output.resolve(),a.backend),ensure_ascii=False))
