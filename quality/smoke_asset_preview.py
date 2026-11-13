"""Actual GPU asset preview, restored scene rendering and native browser at two scales. No OS input."""
from __future__ import annotations
import argparse,hashlib,json,shutil,subprocess,tempfile,time,uuid
from pathlib import Path
from PIL import Image,ImageChops
from smoke_studio import Bridge
ROOT=Path(__file__).resolve().parents[1]

def run(exe,output,backend):
    output.mkdir(parents=True,exist_ok=True);client=None;checks=[]
    with tempfile.TemporaryDirectory(prefix='torutgen-preview-')as temporary:
        directory=Path(temporary).resolve();shutil.copytree(ROOT/'examples/playable/harvest-run',directory/'project');project=directory/'project/game.scene.json';original=project.read_bytes();endpoint='torutgen-preview-'+uuid.uuid4().hex
        with (output/'server.log').open('w')as log:
            server=subprocess.Popen([str(exe),'--project',str(project),'--output-dir',str(output),'--backend',backend,'--endpoint',endpoint],stdout=log,stderr=log,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
            try:
                time.sleep(.8);assert server.poll()is None;client=Bridge(exe,output,project,endpoint);deadline=time.monotonic()+10
                while client.tool('engine_status')['gpu']['frames']<5:assert time.monotonic()<deadline;time.sleep(.03)
                scene=client.tool('scene_inspect');guard={'project_id':scene['project_id']};model=next(a for a in scene['assets'].values()if a['source_path'].lower().endswith('avocado.glb'));inspection=client.tool('editor_inspect');history=inspection['can_undo'];selection=inspection['selection']
                client.tool('viewport_capture',{'name':'before.png','width':640,'height':400})
                response=client.rpc('tools/call',{'name':'asset_preview','arguments':{**guard,'asset_id':model['id']}})['result'];assert not response['isError']and any(item['type']=='image'for item in response['content']);preview=response['structuredContent'];path=Path(preview['path']);image=Image.open(path).convert('RGB');assert image.size==(512,512)and max(high-low for low,high in image.getextrema())>100
                assert client.tool('scene_inspect')==scene and client.tool('editor_inspect')['can_undo']==history and client.tool('editor_inspect')['selection']==selection;checks.append('real textured GPU model preview returns an image without changing scene, camera, selection or undo history')
                client.tool('viewport_capture',{'name':'after.png','width':640,'height':400});assert ImageChops.difference(Image.open(output/'before.png').convert('RGB'),Image.open(output/'after.png').convert('RGB')).getbbox()is None;checks.append('source scene renders identically after preview renderer/cache use')
                client.tool('editor_command',{**guard,'command':'show_assets','asset_id':model['id']});deadline=time.monotonic()+10
                while not client.tool('editor_inspect')['ui']['asset_browser']['preview_ready']:assert time.monotonic()<deadline;time.sleep(.03)
                client.tool('studio_capture',{'name':'browser.png'});client.tool('editor_command',{**guard,'command':'show_asset_preview','asset_id':model['id']});time.sleep(.15);assert client.tool('editor_inspect')['ui']['asset_browser']['preview_window'];client.tool('studio_capture',{'name':'large-preview.png'})
                client.tool('viewport_resize',{'width':1000,'height':680});client.tool('editor_preferences',{**guard,'ui_scale':2.0,'high_contrast':True,'reduced_motion':True});time.sleep(.15);client.tool('studio_capture',{'name':'large-preview-200.png'});assert client.tool('scene_inspect')==scene;checks.append('native browser and enlarged preview render at 100% and 200% without source mutation')
                status=client.tool('engine_status');assert status['gpu']['validation_ok'];client.tool('engine_shutdown');transcript=client.transcript.copy();client.close();client=None;assert server.wait(timeout=15)==0;assert project.read_bytes()==original
                report={'passed':True,'version':status['version'],'backend':status['gpu']['backend'],'studio_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'checks':checks,'model_preview_png':str(path.relative_to(output)),'source_unchanged':True,'manual_input':'Not run; public MCP and native GPU snapshots only'}
                (output/'report.json').write_text(json.dumps(report,indent=2),encoding='utf-8');(output/'transcript.json').write_text(json.dumps(transcript,ensure_ascii=False,indent=2),encoding='utf-8');return report
            finally:
                if client is not None:client.abort()
                if server.poll()is None:server.terminate();server.wait(timeout=10)

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--exe',type=Path,default=ROOT/'target/release/torutgen-studio.exe');parser.add_argument('--output',type=Path,required=True);parser.add_argument('--backend',default='auto');args=parser.parse_args();print(json.dumps(run(args.exe.resolve(),args.output.resolve(),args.backend)))
