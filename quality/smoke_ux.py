"""Native Studio UX smoke through public commands; no OS input injection or human-study claims."""
from __future__ import annotations
import argparse,os,hashlib,json,shutil,subprocess,tempfile,time,uuid
from pathlib import Path
from smoke_studio import Bridge
ROOT=Path(__file__).resolve().parents[1]
def run(executable,output,backend):
    output.mkdir(parents=True,exist_ok=True);checks=[];images=[];client=None
    with tempfile.TemporaryDirectory(prefix='torutgen-ux-')as temporary:
        directory=Path(temporary).resolve();assert directory.parent==Path(tempfile.gettempdir()).resolve()and directory.name.startswith('torutgen-ux-')
        shutil.copytree(ROOT/'examples/playable/harvest-run',directory/'project');project=directory/'project/game.scene.json';original=project.read_bytes();endpoint='torutgen-ux-'+uuid.uuid4().hex
        with (output/'server.log').open('w',encoding='utf-8')as log:
            server=subprocess.Popen([str(executable),'--project',str(project),'--output-dir',str(output),'--backend',backend,'--endpoint',endpoint],stdout=log,stderr=log,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
            try:
                time.sleep(.8);assert server.poll()is None;client=Bridge(executable,output,project,endpoint)
                deadline=time.monotonic()+10
                while client.tool('engine_status')['gpu']['frames']<3:assert time.monotonic()<deadline;time.sleep(.03)
                scene=client.tool('scene_inspect');guard={'project_id':scene['project_id']}
                tools=client.rpc('tools/list',{})['result']['tools'];assert len(tools)==len({tool['name']for tool in tools});assert {tool['name']for tool in tools}>={'editor_command','project_create','asset_import_async','job_status','job_cancel'}
                uia=json.loads(subprocess.check_output([str(Path(os.environ['SystemRoot'])/'System32/WindowsPowerShell/v1.0/powershell.exe'),'-NoProfile','-ExecutionPolicy','Bypass','-File',str(ROOT/'quality/probe_uia.ps1'),'-ProcessId',str(server.pid)],timeout=20));assert uia['passed'];(output/'native-accessibility.json').write_text(json.dumps(uia,ensure_ascii=False,indent=2),encoding='utf-8');checks.append('actual Windows UI Automation tree exposes named controls; read-only probe, no OS input or screen-reader usability claim')
                player=next(id for id,e in scene['entities'].items()if e['name']=='Player');client.tool('editor_select',{**guard,'ids':[player]})
                for name,command,extra in [('home','show_home',{}),('ai','layout_ai',{}),('collider','show_behavior',{'component':'collider'}),('assets','show_assets',{})]:
                    client.tool('editor_command',{**guard,'command':command,**extra});time.sleep(.12);client.tool('studio_capture',{'name':name+'.png'});images.append(name+'.png');assert client.tool('scene_inspect')==scene
                checks.append('home/AI/typed component/assets commands preserve canonical scene data')
                client.tool('viewport_resize',{'width':1000,'height':680});time.sleep(.15);client.tool('studio_capture',{'name':'compact.png'});images.append('compact.png');assert client.tool('engine_status')['gpu']['validation_ok'];checks.append('compact native Studio renders without GPU validation errors')
                for scale in [1.5,2.0]:
                    client.tool('editor_preferences',{**guard,'ui_scale':scale,'high_contrast':True,'reduced_motion':True})
                    for command in ['show_home','show_components','show_preferences']:
                        client.tool('editor_command',{**guard,'command':command});time.sleep(.12)
                        name=f'{command}-{scale}.png';client.tool('studio_capture',{'name':name});images.append(name)
                        assert client.tool('scene_inspect')==scene
                checks.append('150%/200% scale, high contrast and reduced motion render at minimum physical window size without changing scene data')
                client.tool('editor_preferences',{**guard,'ui_scale':1.0,'high_contrast':False,'reduced_motion':False})
                client.tool('editor_command',{**guard,'command':'show_agents'})
                original_player=scene['entities'][player]
                moved=list(original_player['components']['transform']['position']);moved[0]+=1
                task=client.tool('scene_apply',{**guard,'base_revision':scene['revision'],'task_title':'UX simulated agent move','commands':[{'op':'set_transform','id':player,'transform':{**original_player['components']['transform'],'position':moved}}]})['task']
                second=client.tool('scene_apply',{**guard,'base_revision':client.tool('scene_inspect')['revision'],'task_title':'UX simulated interleaved rename','commands':[{'op':'rename','id':player,'name':'Interleaved name'}]})['task']
                args={**guard,'base_revision':client.tool('scene_inspect')['revision'],'task_id':task['id']}
                client.tool('task_revert',{**args,'dry_run':True});assert client.tool('scene_inspect')['entities'][player]['components']['transform']['position']==moved
                client.tool('task_revert',args);assert client.tool('scene_inspect')['entities'][player]['name']=='Interleaved name'
                client.tool('task_revert',{**guard,'base_revision':client.tool('scene_inspect')['revision'],'task_id':second['id']})
                scene=client.tool('scene_inspect');assert scene['entities'][player]==original_player
                checks.append('named scene task dry-run and scoped reversal preserve an interleaved edit through native public MCP; both actors simulated')
                client.tool('studio_capture',{'name':'scene-tasks.png'});images.append('scene-tasks.png')
                before_frames=client.tool('engine_status')['gpu']['frames'];started=time.perf_counter();job=client.tool('asset_import_async',{**guard,'base_revision':scene['revision'],'source':'assets/Avocado.glb','name':'UX background model','kind':'model','license':{'identifier':'CC0-1.0','attribution':'Avocado, Microsoft, 2017','source_url':'https://github.com/KhronosGroup/glTF-Sample-Assets/tree/main/Models/Avocado'}})['job'];ack_ms=(time.perf_counter()-started)*1000
                samples=[];deadline=time.monotonic()+30
                while True:
                    tick=time.perf_counter();state=client.tool('job_status',{'job_id':job['id']})['job'];samples.append((time.perf_counter()-tick)*1000)
                    if state['phase']in ['applied','conflict','failed','cancelled']:break
                    assert time.monotonic()<deadline;time.sleep(.02)
                assert state['phase']=='applied',state;assert state['scene_applied']and not state['scene_saved'];assert ack_ms<250 and max(samples)<250,{'ack_ms':ack_ms,'poll_ms':samples}
                after_frames=client.tool('engine_status')['gpu']['frames'];client.tool('scene_save',guard);assert client.tool('job_status',{'job_id':job['id']})['job']['scene_saved'];checks.append('real GLB background import acknowledges promptly; applied and saved states remain separate')
                client.tool('studio_capture',{'name':'completed-job.png'});images.append('completed-job.png');status=client.tool('engine_status');assert status['gpu']['validation_ok']
                # No user project is edited: the only saved scene is an owned temporary fixture.
                assert project.read_bytes()!=original
                client.tool('engine_shutdown');transcript=client.transcript.copy();client.close();client=None;assert server.wait(timeout=15)==0
                from PIL import Image
                for name in images:
                    image=Image.open(output/name).convert('RGB');assert image.width>=1000 and image.height>=680 and max(high-low for low,high in image.getextrema())>80
                report={'passed':True,'version':status['version'],'studio_sha256':hashlib.sha256(executable.read_bytes()).hexdigest(),'backend':status['gpu']['backend'],'tool_count':len(tools),'checks':checks,'background_import_ack_ms':ack_ms,'poll_latency_ms':samples,'frames_during_import':after_frames-before_frames,'images':{name:hashlib.sha256((output/name).read_bytes()).hexdigest()for name in images},'manual_windows_input_test':'Not run; public UI commands and native GPU snapshots only','human_usability_study':'Not run; no participant/time/satisfaction claim'}
                (output/'report.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n',encoding='utf-8');(output/'transcript.json').write_text(json.dumps(transcript,ensure_ascii=False,indent=2),encoding='utf-8');return report
            finally:
                if client is not None:client.abort()
                if server.poll()is None:server.terminate();server.wait(timeout=10)
def main():
    p=argparse.ArgumentParser();p.add_argument('--exe',type=Path,default=ROOT/'target/release/torutgen-studio.exe');p.add_argument('--output',type=Path,required=True);p.add_argument('--backend',default='auto');a=p.parse_args();print(json.dumps(run(a.exe.resolve(),a.output.resolve(),a.backend),ensure_ascii=False))
if __name__=='__main__':main()
