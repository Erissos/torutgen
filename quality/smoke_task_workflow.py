"""Native review/partial apply and actual asynchronous task checks. No OS input or human-study claims."""
from __future__ import annotations
import argparse,hashlib,json,subprocess,tempfile,time,uuid
from pathlib import Path
from smoke_studio import Bridge
from contracts import TOOL_COUNT
ROOT=Path(__file__).resolve().parents[1]
LICENSE={'identifier':'LicenseRef-Test','attribution':'Owned temporary QA fixture','source_url':'local:test'}

def run(exe,output,backend):
    output.mkdir(parents=True,exist_ok=True);client=None;checks=[]
    with tempfile.TemporaryDirectory(prefix='torutgen-task-workflow-')as temporary:
        directory=Path(temporary).resolve();assert directory.parent==Path(tempfile.gettempdir()).resolve()and directory.name.startswith('torutgen-task-workflow-')
        project=directory/'game.scene.json';endpoint='torutgen-tasks-'+uuid.uuid4().hex
        with (output/'server.log').open('w',encoding='utf-8')as log:
            server=subprocess.Popen([str(exe),'--project',str(project),'--output-dir',str(output),'--backend',backend,'--endpoint',endpoint],stdout=log,stderr=log,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
            try:
                time.sleep(.8);assert server.poll()is None;client=Bridge(exe,output,project,endpoint);scene=client.tool('scene_inspect');guard={'project_id':scene['project_id']};cube=next(iter(scene['entities']));assert len(client.rpc('tools/list',{})['result']['tools'])==TOOL_COUNT
                def current():return client.tool('scene_inspect')
                def apply(commands,title='QA source edit'):return client.tool('scene_apply',{**guard,'base_revision':current()['revision'],'commands':commands,'task_title':title})
                def inspect(task):return client.tool('task_inspect',{'task_id':task})['task']
                def wait(task):
                    deadline=time.monotonic()+18
                    while True:
                        view=inspect(task)['validation']
                        if view['phase']in ['passed','failed','cancelled']:return view
                        assert time.monotonic()<deadline;time.sleep(.02)
                def validate(task,spec):
                    start=time.perf_counter();result=client.tool('task_validate',{**guard,'base_revision':current()['revision'],'task_id':task,'spec':spec});elapsed=(time.perf_counter()-start)*1000;assert elapsed<250,elapsed;return result,elapsed
                ids=[str(uuid.UUID(int=i))for i in range(10,20)]
                apply([{'op':'spawn_cube','id':id,'name':f'Box {i}','color':[.3,.6,.8],'transform':{'position':[-4+2*(i%5),0,2+2*(i//5)]}}for i,id in enumerate(ids)]);client.tool('scene_save',guard);saved=project.read_bytes();baseline=current();history=client.tool('editor_inspect')['can_undo']
                proposal=client.tool('task_propose',{**guard,'base_revision':baseline['revision'],'title':'10 ad: beşini seçerek uygula','commands':[{'op':'rename','id':id,'name':f'Reviewed {i}'}for i,id in enumerate(ids)]})['task'];assert proposal['applied_revision']is None and current()==baseline and project.read_bytes()==saved and client.tool('editor_inspect')['can_undo']==history
                client.tool('editor_command',{**guard,'command':'layout_ai','task_id':proposal['id']});time.sleep(.15);client.tool('studio_capture',{'name':'proposal.png'});original=client.tool('task_inspect',{'task_id':proposal['id']})['proposed_changes'];selected=[i for i,change in enumerate(original)if int(uuid.UUID(change['path'][1]))%2==0]
                apply([{'op':'set_transform','id':ids[0],'transform':{'position':[7,0,2]}}],'Interleaved human-field simulation')
                client.tool('task_apply',{**guard,'base_revision':current()['revision'],'task_id':proposal['id'],'selected_indices':list(reversed(selected))});partial=current();assert all(partial['entities'][id]['name']==(f'Reviewed {i}'if i%2==0 else f'Box {i}')for i,id in enumerate(ids));assert partial['entities'][ids[0]]['components']['transform']['position']==[7,0,2]and not inspect(proposal['id'])['saved'];assert len(client.tool('task_inspect',{'task_id':proposal['id']})['changes'])==5
                client.tool('scene_save',guard);assert inspect(proposal['id'])['saved'];client.tool('task_revert',{**guard,'base_revision':current()['revision'],'task_id':proposal['id']});assert current()['entities'][ids[0]]['components']['transform']['position']==[7,0,2];checks.append('10-field proposal changes no source/history/disk; five chosen fields apply, save and reverse while an unrelated edit survives')
                conflict=client.tool('task_propose',{**guard,'base_revision':current()['revision'],'title':'Same-field conflict','commands':[{'op':'rename','id':cube,'name':'Proposal'},{'op':'set_visible','id':cube,'visible':False}]})['task'];apply([{'op':'rename','id':cube,'name':'Interleaved rename'}]);before=current();client.tool('task_apply',{**guard,'base_revision':before['revision'],'task_id':conflict['id'],'selected_indices':[0,1]},fail=True);assert current()==before;client.tool('task_cancel',{**guard,'task_id':conflict['id']});assert current()==before;checks.append('same-field conflict rejects the entire selection; proposal cancellation preserves source')
                def script(filename,source):return client.tool('script_create',{**guard,'base_revision':current()['revision'],'filename':filename,'name':filename,'source':source,'license':LICENSE})['asset']['id']
                spin=script('assets/spin-check.rhai','fn tick(ctx){#{actions:[#{op:"rotate",degrees:[0.0,60.0*ctx.dt,0.0]},#{op:"game",values:#{score:ctx.tick+1}}]}}')
                spin_task=apply([{'op':'set_component','id':cube,'component':{'type':'behavior','data':{'script':spin}}}],'Rhai dönüş ve skor denetimi')['task']['id'];client.tool('scene_save',guard);saved=project.read_bytes();source=current();history=client.tool('editor_inspect')['can_undo'];started=client.tool('runtime_play',{**guard,'base_revision':source['revision']});session={**guard,'session_id':started['session_id']};client.tool('runtime_pause',session);live=client.tool('runtime_status')
                _,ack=validate(spin_task,{'steps':[{'ticks':60}],'assertions':[{'kind':'game_value','key':'score','value':60},{'kind':'transform_near','id':cube,'field':'rotation','value':[0,60,0],'tolerance':.001}]});passed=wait(spin_task);assert passed['phase']=='passed'and passed['verified_current']and passed['report']['runtime_tick']==60;assert current()==source and project.read_bytes()==saved and client.tool('runtime_status')==live and client.tool('editor_inspect')['can_undo']==history
                client.tool('runtime_stop',session);client.tool('editor_command',{**guard,'command':'show_agents','task_id':spin_task});time.sleep(.1);client.tool('studio_capture',{'name':'validated.png'});apply([{'op':'set_visible','id':ids[1],'visible':False}]);assert not inspect(spin_task)['validation']['verified_current'];client.tool('studio_capture',{'name':'stale-proof.png'});checks.append('real Rhai score/rotation assertions pass in an isolated worker; live Play, source, disk and undo stay unchanged; later source edits stale the proof')
                contact=script('assets/contact-check.rhai','fn tick(ctx){for c in ctx.contacts{if c.entered && c.tags.contains("player"){return #{actions:[#{op:"game",values:#{score:ctx.game.score+1}}]};}}return #{actions:[]};}')
                player=str(uuid.UUID(int=300));contact_task=apply([{'op':'spawn_entity','id':player,'name':'Check player','kind':'empty'},{'op':'set_component','id':player,'component':{'type':'rigid_body','data':{'mode':'kinematic'}}},{'op':'set_component','id':player,'component':{'type':'collider','data':{}}},{'op':'set_component','id':player,'component':{'type':'user_data','data':{'tags':['player']}}},{'op':'set_component','id':cube,'component':{'type':'collider','data':{'sensor':True}}},{'op':'set_component','id':cube,'component':{'type':'behavior','data':{'script':contact}}}],'Gerçek temas ve puan denetimi')['task']['id']
                validate(contact_task,{'steps':[{'ticks':4}],'assertions':[{'kind':'game_value','key':'score','value':1}]});assert wait(contact_task)['verified_current'];validate(contact_task,{'steps':[{'ticks':4}],'assertions':[{'kind':'game_value','key':'score','value':99}]});failed=wait(contact_task);assert failed['phase']=='failed'and not failed['verified_current']and failed['report']['assertions'][0]['actual']==1;client.tool('editor_command',{**guard,'command':'show_agents','task_id':contact_task});time.sleep(.1);client.tool('studio_capture',{'name':'failed-expectation.png'});checks.append('real physics entered-contact behavior awards one point; an incorrect expected score fails with the actual value')
                slow=script('assets/slow-check.rhai','fn tick(ctx){let sum=0;for i in 0..1000{sum+=i;}return #{actions:[]};}')
                commands=[{'op':'set_component','id':cube,'component':{'type':'behavior','data':{'script':slow}}}]
                for i in range(63):
                    id=str(uuid.UUID(int=500+i));commands.extend([{'op':'spawn_entity','id':id,'name':f'Check worker {i}','kind':'empty'},{'op':'set_component','id':id,'component':{'type':'behavior','data':{'script':slow}}}])
                busy_task=apply(commands,'İptal ve arayüz yanıtı')['task']['id'];source=current();frames=client.tool('engine_status')['gpu']['frames'];validate(busy_task,{'steps':[{'ticks':600}]});validate(contact_task,{'steps':[{'ticks':1}]});queued=inspect(contact_task)['validation'];assert queued['phase']=='queued',queued
                client.tool('task_cancel_validation',{**guard,'task_id':contact_task});assert inspect(contact_task)['validation']['phase']=='cancelled';latencies=[]
                for _ in range(6):
                    start=time.perf_counter();client.tool('engine_status');latencies.append((time.perf_counter()-start)*1000);time.sleep(.02)
                client.tool('task_cancel_validation',{**guard,'task_id':busy_task});cancelled=wait(busy_task);assert cancelled['phase']=='cancelled'and cancelled['report']is None;assert current()==source and max(latencies)<250 and client.tool('engine_status')['gpu']['frames']>frames;checks.append('queued/running cancellation publishes no passing proof; native frames and RPC remain responsive while a 64-behavior check runs')
                client.tool('viewport_resize',{'width':1000,'height':680});client.tool('editor_preferences',{**guard,'ui_scale':2.0,'high_contrast':True,'reduced_motion':True});client.tool('editor_command',{**guard,'command':'layout_ai','task_id':busy_task});time.sleep(.15);client.tool('studio_capture',{'name':'tasks-200.png'});status=client.tool('engine_status');assert status['gpu']['validation_ok'];client.tool('engine_shutdown');transcript=client.transcript.copy();client.close();client=None;assert server.wait(timeout=15)==0
                report={'passed':True,'version':status['version'],'backend':status['gpu']['backend'],'studio_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'tool_count':TOOL_COUNT,'checks':checks,'validation_ack_ms':ack,'rpc_latency_while_checking_ms':latencies,'human_usability_study':'Not run; public MCP, native GPU and separate headless egui widget tests only'}
                (output/'report.json').write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding='utf-8');(output/'transcript.json').write_text(json.dumps(transcript,ensure_ascii=False,indent=2),encoding='utf-8');return report
            finally:
                if client is not None:client.abort()
                if server.poll()is None:server.terminate();server.wait(timeout=10)

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--exe',type=Path,default=ROOT/'target/release/torutgen-studio.exe');p.add_argument('--output',type=Path,required=True);p.add_argument('--backend',default='auto');a=p.parse_args();print(json.dumps(run(a.exe.resolve(),a.output.resolve(),a.backend),ensure_ascii=False))
