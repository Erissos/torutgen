"""Registered Inspector fields, native accessibility/scaling and shared AI physics recipes. No OS input."""
from __future__ import annotations
import argparse,os,hashlib,json,shutil,subprocess,sys,tempfile,time,uuid
from pathlib import Path
from smoke_studio import Bridge
ROOT=Path(__file__).resolve().parents[1]
def legacy_probe(executable,project,output,backend):
    output.mkdir(parents=True,exist_ok=True);source=json.loads(project.read_bytes());player=next(e for e in source['entities'].values() if e['name']=='Player');scope=str(project.resolve())
    if sys.platform=='win32':scope=(scope if scope.startswith('\\\\?\\') else '\\\\?\\'+scope).lower()
    original=json.dumps({'type':'collider','data':player['components']['collider']},sort_keys=True,separators=(',',':'));text='{broken legacy collider'
    document={'kind':{'type':'component','component':'collider'},'scope':scope,'project_id':source['project_id'],'asset_id':player['id'],'name':'Legacy collider draft','source_path':'Inspector QA','text':text,'original':original,'source_hash':hashlib.sha256(original.encode()).hexdigest(),'edited_ms':int(time.time()*1000)}
    journals=output/'working-copies';journals.mkdir(exist_ok=True);seed=journals/'legacy-seed.json';seed.write_text(json.dumps({'version':2,'documents':[document]}),encoding='utf-8');seed_bytes=seed.read_bytes();disk=project.read_bytes();endpoint='torutgen-legacy-'+uuid.uuid4().hex;client=None
    with(output/'server.log').open('w',encoding='utf-8')as log:
        server=subprocess.Popen([str(executable),'--project',str(project),'--output-dir',str(output),'--backend',backend,'--endpoint',endpoint],stdout=log,stderr=log,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
        try:
            time.sleep(.8);client=Bridge(executable,output,project,endpoint);guard={'project_id':source['project_id']};baseline=client.tool('scene_inspect');client.tool('editor_select',{**guard,'ids':[player['id']]});client.tool('editor_command',{**guard,'command':'show_components','component':'collider'});time.sleep(.2);client.tool('studio_capture',{'name':'legacy-protected.png'});ui=client.tool('editor_inspect')['ui'];assert ui['inspector']['advanced_draft_conflicts']==['collider'];assert any(d['kind']=={'type':'component','component':'collider'}for d in ui['working_copies'])
            client.tool('editor_command',{**guard,'command':'show_component_json','component':'collider'});client.tool('scene_save',guard);assert any(d['kind']=={'type':'component','component':'collider'}for d in client.tool('editor_inspect')['ui']['working_copies']);assert client.tool('scene_inspect')==baseline and project.read_bytes()==disk;client.tool('engine_shutdown');(output/'transcript.json').write_text(json.dumps(client.transcript,ensure_ascii=False,indent=2),encoding='utf-8');client.close();client=None;assert server.wait(timeout=15)==0
            documents=[d for p in journals.glob('*.json')for d in json.loads(p.read_text())['documents'] if d['scope']==scope and d['asset_id']==player['id']];assert any(d['text']==text and d['original']==original for d in documents);assert seed.read_bytes()==seed_bytes;return True
        finally:
            if client is not None:client.abort()
            if server.poll() is None:server.terminate();server.wait(timeout=10)

def run(executable,output,backend):
    output.mkdir(parents=True,exist_ok=True);client=None;checks=[]
    with tempfile.TemporaryDirectory(prefix='torutgen-inspector-') as temporary:
        directory=Path(temporary).resolve();shutil.copytree(ROOT/'examples/playable/harvest-run',directory/'project');project=directory/'project/game.scene.json';disk=project.read_bytes();endpoint='torutgen-inspector-'+uuid.uuid4().hex
        with (output/'server.log').open('w',encoding='utf-8') as log:
            server=subprocess.Popen([str(executable),'--project',str(project),'--output-dir',str(output),'--backend',backend,'--endpoint',endpoint],stdout=log,stderr=log,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
            try:
                time.sleep(.8);assert server.poll() is None;client=Bridge(executable,output,project,endpoint);source=client.tool('scene_inspect');guard={'project_id':source['project_id']}
                def apply(commands):
                    current=client.tool('scene_inspect');return client.tool('scene_apply',{**guard,'base_revision':current['revision'],'commands':commands})
                def spawn(id,name,pos,scale=None):return {'op':'spawn_entity','id':id,'name':name,'kind':'cube','parent':None,'transform':{'position':pos,'scale':scale or [1,1,1]},'color':[.3,.6,.9]}
                state=client.tool('scene_inspect');script=client.tool('script_create',{**guard,'base_revision':state['revision'],'filename':'assets/inspector-probe.rhai','name':'Inspector probe','source':'fn tick(ctx){#{actions:[]}}','license':{'identifier':'LicenseRef-Project-Authored','attribution':'Local QA fixture','source_url':'local:project'}})['asset']['id']
                entity,floor,actor=[str(uuid.uuid4())for _ in range(3)];commands=[spawn(entity,'Inspector coverage',[50,3,0])];registry=client.tool('component_types')['components']
                for entry in registry:
                    if entry['type']=='transform':continue
                    data=entry['default'].copy()
                    if entry['type']=='behavior':data['script']=script
                    if entry['type']=='rigid_body':data['mode']='kinematic'
                    commands.append({'op':'set_component','id':entity,'component':{'type':entry['type'],'data':data}})
                apply(commands);baseline=client.tool('scene_inspect');client.tool('editor_select',{**guard,'ids':[entity]})
                kinds=[e['type']for e in registry if e['type']!='transform']
                for kind in kinds:
                    client.tool('editor_command',{**guard,'command':'show_components','component':kind});time.sleep(.15);client.tool('studio_capture',{'name':'inspector-'+kind+'.png'});ui=client.tool('editor_inspect')['ui']['inspector'];assert set(ui['available_components'])==set(kinds);assert ui['selected_component']==kind;assert ui['selected_visible'],ui;assert ui['validation_error'] is None;assert client.tool('scene_inspect')==baseline;assert not client.tool('editor_inspect')['ui']['working_copies']
                checks.append('all nine optional registered components are reachable directly in Inspector; views/forms do not mutate source')
                client.tool('editor_command',{**guard,'command':'show_component_json','component':'collider'});assert client.tool('editor_inspect')['ui']['layout']['tab']==5;assert client.tool('scene_inspect')==baseline
                client.tool('viewport_resize',{'width':1000,'height':680});client.tool('editor_preferences',{**guard,'ui_scale':2.0,'high_contrast':True,'reduced_motion':True});client.tool('editor_command',{**guard,'command':'show_components','component':'collider'});time.sleep(.3);client.tool('studio_capture',{'name':'inspector-200.png'});assert client.tool('editor_inspect')['ui']['inspector']['selected_visible']
                uia=json.loads(subprocess.check_output([str(Path(os.environ['SystemRoot'])/'System32/WindowsPowerShell/v1.0/powershell.exe'),'-NoProfile','-ExecutionPolicy','Bypass','-File',str(ROOT/'quality/probe_uia.ps1'),'-ProcessId',str(server.pid)],timeout=20));assert uia['passed'];assert any('Tetikleyici' in node['name'] and not node['offscreen'] and node['bounds']['height']>0 for node in uia['nodes']),uia;assert any('Yarı boyutlar X' in node['name']for node in uia['nodes']),uia
                (output/'native-accessibility.json').write_text(json.dumps(uia,ensure_ascii=False,indent=2),encoding='utf-8');checks.append('compact 200% Inspector renders focused collider and exposes named sensor/axis controls in read-only native UI Automation')
                client.tool('editor_preferences',{**guard,'ui_scale':1.0,'high_contrast':False});apply([spawn(floor,'Preset floor',[30,-.1,0],[10,.1,10]),spawn(actor,'Preset character',[30,2,0])]);before=client.tool('scene_inspect');apply([{'op':'configure_physics','ids':[floor],'preset':'static'},{'op':'configure_physics','ids':[actor],'preset':'character'}]);configured=client.tool('scene_inspect');assert configured['entities'][actor]['components']['rigid_body']['mode']=='kinematic';assert configured['entities'][actor]['components']['collider']['shape']=='capsule';assert 'character'in configured['entities'][actor]['components']
                play=client.tool('runtime_play',{**guard,'base_revision':configured['revision']});session={**guard,'session_id':play['session_id']};client.tool('runtime_pause',session);client.tool('runtime_step',{**session,'ticks':90});world=client.tool('runtime_inspect',session);assert abs(world['entities'][actor]['components']['transform']['position'][1]-1.01)<.06
                client.tool('runtime_stop',session);assert client.tool('scene_inspect')==configured;client.tool('scene_undo',{**guard,'base_revision':configured['revision']});assert client.tool('scene_inspect')['entities']==before['entities'];assert project.read_bytes()==disk;checks.append('public AI uses the shared model-fitted character/static recipes, real runtime collision and one undo; source file unchanged')
                engine=client.tool('engine_status');assert engine['gpu']['validation_ok'];client.tool('engine_shutdown');transcript=client.transcript;client.close();client=None;assert server.wait(timeout=15)==0
                assert legacy_probe(executable,project,output/'legacy',backend);checks.append('legacy malformed component journal remains protected in Inspector/advanced view; source-only save preserves the protected editor working copy and source text')
                report={'passed':True,'version':engine['version'],'studio_sha256':hashlib.sha256(executable.read_bytes()).hexdigest(),'backend':engine['gpu']['backend'],'registered_components':len(registry),'checks':checks,'limitations':'Native GPU/read-only accessibility and public MCP; real egui editing is covered by Rust tests, not physical mouse/keyboard certification.'}
                (output/'report.json').write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding='utf-8');(output/'transcript.json').write_text(json.dumps(transcript,ensure_ascii=False,indent=2),encoding='utf-8');return report
            finally:
                if client is not None:
                    (output/'transcript.json').write_text(json.dumps(client.transcript,ensure_ascii=False,indent=2),encoding='utf-8');client.abort()
                if server.poll() is None:server.terminate();server.wait(timeout=10)
def main():
    parser=argparse.ArgumentParser();parser.add_argument('--exe',type=Path,default=ROOT/'target/release/torutgen-studio.exe');parser.add_argument('--output',type=Path,required=True);parser.add_argument('--backend',default='auto');a=parser.parse_args();print(json.dumps(run(a.exe.resolve(),a.output.resolve(),a.backend),ensure_ascii=False))
if __name__=='__main__':main()
