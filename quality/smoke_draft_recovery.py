"""A malformed inspector buffer survives native selection, source fallback and shutdown. No OS input."""
from __future__ import annotations
import argparse,hashlib,json,shutil,subprocess,sys,tempfile,time,uuid
from pathlib import Path
from smoke_studio import Bridge
ROOT=Path(__file__).resolve().parents[1]

def run(exe,output,backend):
    output.mkdir(parents=True,exist_ok=True);client=None
    with tempfile.TemporaryDirectory(prefix='torutgen-draft-recovery-')as temporary:
        directory=Path(temporary).resolve();assert directory.parent==Path(tempfile.gettempdir()).resolve()and directory.name.startswith('torutgen-draft-recovery-')
        shutil.copytree(ROOT/'examples/playable/harvest-run',directory/'project');project=directory/'project/game.scene.json';saved=project.read_bytes();scene=json.loads(saved);entity=next(e for e in scene['entities'].values()if e['name']=='Player');id=entity['id'];scope=str(project.resolve())
        if sys.platform=='win32':scope=(scope if scope.startswith('\\\\?\\')else '\\\\?\\'+scope).lower()
        original=json.dumps({'entity':entity,'selection':[id],'targets':{id:entity},'roots':[id]},ensure_ascii=False,separators=(',',':'))
        document={'kind':{'type':'entity'},'scope':scope,'project_id':scene['project_id'],'asset_id':id,'name':entity['name'],'source_path':'Inspector QA','text':'{broken inspector buffer','original':original,'source_hash':hashlib.sha256(original.encode()).hexdigest(),'edited_ms':int(time.time()*1000)}
        journals=output/'working-copies';journals.mkdir(exist_ok=True);seed=journals/('seed-'+uuid.uuid4().hex+'.json');seed.write_text(json.dumps({'version':2,'documents':[document]},ensure_ascii=False),encoding='utf-8');seed_bytes=seed.read_bytes();endpoint='torutgen-draft-'+uuid.uuid4().hex
        with (output/'server.log').open('w',encoding='utf-8')as log:
            server=subprocess.Popen([str(exe),'--project',str(project),'--output-dir',str(output),'--backend',backend,'--endpoint',endpoint],stdout=log,stderr=log,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
            try:
                time.sleep(.8);assert server.poll()is None;client=Bridge(exe,output,project,endpoint);guard={'project_id':scene['project_id']};baseline=client.tool('scene_inspect');client.tool('editor_command',{**guard,'command':'reset_layout'});client.tool('editor_select',{**guard,'ids':[id]});frames=client.tool('engine_status')['gpu']['frames'];deadline=time.monotonic()+10
                while client.tool('engine_status')['gpu']['frames']<frames+5:assert time.monotonic()<deadline;time.sleep(.03)
                copies=client.tool('editor_inspect')['ui']['working_copies'];assert len(copies)==1 and copies[0]['kind']=={'type':'entity'},'malformed draft was silently marked clean'
                assert client.tool('scene_inspect')==baseline;client.tool('studio_capture',{'name':'retained-draft.png'});client.tool('editor_select',{**guard,'ids':[]});client.tool('editor_select',{**guard,'ids':[id]});time.sleep(.1);assert len(client.tool('editor_inspect')['ui']['working_copies'])==1
                status=client.tool('engine_status');assert status['gpu']['validation_ok'];client.tool('engine_shutdown');transcript=client.transcript.copy();client.close();client=None;assert server.wait(timeout=15)==0
                recovered=[d for path in journals.glob('*.json')for d in json.loads(path.read_text(encoding='utf-8'))['documents']if d['scope']==scope and d['asset_id']==id];latest=max(recovered,key=lambda d:d['edited_ms']);assert latest['text']==document['text']and latest['original']==document['original'];assert seed.read_bytes()==seed_bytes and project.read_bytes()==saved
                report={'passed':True,'version':status['version'],'backend':status['gpu']['backend'],'studio_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'checks':['malformed entity text remains dirty after native inspector source fallback','selection away/back preserves the original malformed buffer','shutdown journal preserves the draft and original seed; source unchanged'],'source_unchanged':True,'human_usability_study':'Not run; no OS input'}
                (output/'report.json').write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding='utf-8');(output/'transcript.json').write_text(json.dumps(transcript,ensure_ascii=False,indent=2),encoding='utf-8');return report
            finally:
                if client is not None:client.abort()
                if server.poll()is None:server.terminate();server.wait(timeout=10)

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--exe',type=Path,default=ROOT/'target/release/torutgen-studio.exe');p.add_argument('--output',type=Path,required=True);p.add_argument('--backend',default='auto');a=p.parse_args();print(json.dumps(run(a.exe.resolve(),a.output.resolve(),a.backend),ensure_ascii=False))
