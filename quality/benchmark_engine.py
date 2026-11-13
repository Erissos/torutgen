"""Measure real 1k/5k imported-mesh instances, persistent simulation and GPU timestamps."""
from __future__ import annotations
import argparse,ctypes,json,math,shutil,subprocess,tempfile,time,uuid
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def percentile(values,p):return sorted(values)[min(len(values)-1,int(len(values)*p))]
def memory(process):
    class Counters(ctypes.Structure):_fields_=[('cb',ctypes.c_ulong),('faults',ctypes.c_ulong)]+[(name,ctypes.c_size_t)for name in ['peak_working','working','peak_paged','paged','peak_nonpaged','nonpaged','pagefile','peak_pagefile']]
    c=Counters();c.cb=ctypes.sizeof(c)
    ok=ctypes.windll.psapi.GetProcessMemoryInfo(ctypes.c_void_p(int(process._handle)),ctypes.byref(c),c.cb)
    return c.working if ok else 0
def run(player,model_project,output,backend):
    output.mkdir(parents=True,exist_ok=True);template=json.loads(model_project.read_text());record=next(a for a in template['assets'].values()if a['name']=='Block.gltf');results=[]
    for count in [1000,5000]:
        with tempfile.TemporaryDirectory(prefix='torutgen-benchmark-')as temporary:
            directory=Path(temporary);artifact=directory/record['artifact_path'];artifact.parent.mkdir(parents=True);shutil.copy2(model_project.parent/record['artifact_path'],artifact)
            entities={};width=math.ceil(math.sqrt(count))
            for i in range(count):
                id=str(uuid.UUID(int=i+1));x=(i%width-width/2)*.65;z=(i//width-width/2)*.65
                components={'transform':{'position':[x,0,z],'scale':[.22]*3},'mesh_renderer':{'asset':record['id'],'color':[.3+(i%3)*.25,.65,.75]}}
                if i%10==0:components['motion']={'angular_velocity_degrees':[0,25,0]}
                entities[id]={'id':id,'name':f'Instance {i}','parent':None,'visible':True,'components':components}
            scene={'schema_version':4,'project_id':str(uuid.uuid4()),'revision':0,'assets':{record['id']:record},'entities':entities,'background':[.02,.03,.05],'camera':{'distance':max(25,width*.9),'yaw_degrees':25,'pitch_degrees':55,'target':[0,0,0],'fov_degrees':55}}
            project=directory/'benchmark.scene.json';project.write_text(json.dumps(scene),encoding='utf-8');report=output/f'{count}-{backend}.json'
            args=[str(player),'--project',str(project),'--backend',backend,'--benchmark','--exit-after-frames','150','--report',str(report)]
            started=time.monotonic();peak=0
            with (output/f'{count}-{backend}.log').open('w')as log:
                process=subprocess.Popen(args,stdout=log,stderr=log,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
                while process.poll() is None:
                    peak=max(peak,memory(process));assert time.monotonic()-started<45,'Benchmark timeout';time.sleep(.02)
                assert process.returncode==0,report
            data=json.loads(report.read_text());metrics=data['metrics'][30:];assert len(metrics)>=100 and data['gpu']['validation_ok'];gpu=[f['gpu_ms'][2]for f in metrics if f['gpu_ms']is not None]
            assert gpu,'GPU timestamp queries are required for this machine acceptance'
            result={'entities':count,'animated_entities':math.ceil(count/10),'backend':data['gpu']['backend'],'adapter':data['gpu']['name'],'samples':len(metrics),'resolution':[1280,800],'prepare_cpu_p95_ms':percentile([f['prepare_cpu_ms']for f in metrics],.95),'tick_cpu_p95_ms':percentile([f['tick_cpu_ms']for f in metrics],.95),'shadow_and_main_gpu_p95_ms':percentile(gpu,.95),'working_set_peak_mib':peak/(1024*1024),'mesh_uploads':data['gpu']['meshes']['mesh_uploads'],'resident_meshes':data['gpu']['meshes']['resident_meshes'],'draw_calls':data['gpu']['meshes']['draw_calls'],'instance_buffer_bytes':data['gpu']['meshes']['gpu_bytes_estimate'],'source_unchanged':data['source_unchanged'],'timing_scope':'GPU timestamp shadow + main passes; HUD/present excluded. CPU prepare and fixed simulation tick measured separately; timings are not total frame time.'}
            assert result['prepare_cpu_p95_ms']<8 and result['tick_cpu_p95_ms']<8 and result['shadow_and_main_gpu_p95_ms']<12 and result['working_set_peak_mib']<1024,result
            assert result['mesh_uploads']==1 and result['resident_meshes']==1 and result['source_unchanged'];results.append(result)
    (output/'summary.json').write_text(json.dumps({'results':results,'budgets':{'prepare_cpu_p95_ms':8,'tick_cpu_p95_ms':8,'gpu_p95_ms':12,'working_set_mib':1024},'passed':True},indent=2),encoding='utf-8');return results
def main():
    p=argparse.ArgumentParser();p.add_argument('--player',type=Path,default=ROOT/'target/release/torutgen-player.exe');p.add_argument('--model-project',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--backend',default='auto');a=p.parse_args();print(json.dumps(run(a.player.resolve(),a.model_project.resolve(),a.output.resolve(),a.backend)))
if __name__=='__main__':main()
