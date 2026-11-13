"""Measure an actual Studio window and its virtual hierarchy at 1k/5k model instances."""
from __future__ import annotations
import argparse,copy,hashlib,json,math,shutil,subprocess,tempfile,time,uuid
from pathlib import Path
from benchmark_engine import memory
from smoke_studio import Bridge
ROOT=Path(__file__).resolve().parents[1]

def run(exe,output,backend):
    output.mkdir(parents=True,exist_ok=True);results=[]
    for count in [1000,5000]:
        with tempfile.TemporaryDirectory(prefix='torutgen-studio-bench-')as temporary:
            directory=Path(temporary).resolve();shutil.copytree(ROOT/'examples/playable/harvest-run',directory/'project')
            project=directory/'project/game.scene.json';scene=json.loads(project.read_text());entity=next(e for e in scene['entities'].values()if e['name']=='Courtyard');scene['entities']={};scene['revision']=0;scene['project_id']=str(uuid.uuid4())
            for index in range(count):
                item=copy.deepcopy(entity);item['id']=str(uuid.uuid4());item['name']=f'Instance {index+1}';item['parent']=None;item['components']={'transform':{'position':[(index%80-40)*2,0,(index//80-30)*2],'rotation_degrees':[0,0,0],'scale':[.7,.7,.7]},'mesh_renderer':item['components']['mesh_renderer']};scene['entities'][item['id']]=item
            project.write_text(json.dumps(scene),encoding='utf-8');original=project.read_bytes();endpoint='torutgen-bench-'+uuid.uuid4().hex;folder=output/str(count);folder.mkdir(exist_ok=True);client=None
            with (folder/'server.log').open('w')as log:
                server=subprocess.Popen([str(exe),'--project',str(project),'--output-dir',str(folder),'--backend',backend,'--endpoint',endpoint],stdout=log,stderr=log,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
                try:
                    time.sleep(.8);assert server.poll()is None;client=Bridge(exe,folder,project,endpoint);peak=0;deadline=time.monotonic()+30
                    while True:
                        status=client.tool('engine_status');peak=max(peak,memory(server))
                        if status['gpu']['frames']>=180:break
                        assert time.monotonic()<deadline,'Studio benchmark timeout';time.sleep(.05)
                    hierarchy=client.tool('editor_inspect')['ui']['hierarchy'];assert hierarchy['total_rows']==count and 0<hierarchy['visible_rows']<100 and hierarchy['rebuilds']==1,hierarchy
                    assert status['gpu']['validation_ok'] and status['cpu_render_submit_p95_ms']<33.34 and 0<peak<1024*1024*1024,status
                    client.tool('studio_capture',{'name':'studio.png'});client.tool('engine_shutdown');client.close();client=None;assert server.wait(timeout=15)==0;assert project.read_bytes()==original
                    results.append({'entities':count,'backend':status['gpu']['backend'],'physical_window':[1600,1000],'frames':status['gpu']['frames'],'cpu_render_submit_p95_ms':status['cpu_render_submit_p95_ms'],'working_set_peak_mib':peak/(1024*1024),'hierarchy':hierarchy,'source_unchanged':True,'scope':'Edit mode with actual Studio panels. Native frame CPU/submit/present wait; not GPU pass-only timing.'})
                finally:
                    if client is not None:client.abort()
                    if server.poll()is None:server.terminate();server.wait(timeout=10)
    report={'passed':True,'studio_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'results':results,'budgets':{'cpu_render_submit_p95_ms':33.34,'working_set_mib':1024,'visible_hierarchy_rows_less_than':100}}
    (output/'report.json').write_text(json.dumps(report,indent=2),encoding='utf-8');return report

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--exe',type=Path,default=ROOT/'target/release/torutgen-studio.exe');parser.add_argument('--output',type=Path,required=True);parser.add_argument('--backend',default='auto');args=parser.parse_args();print(json.dumps(run(args.exe.resolve(),args.output.resolve(),args.backend)))
