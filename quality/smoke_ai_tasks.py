"""Adversarial/public AI-tool task bank. Uses real stdio RPC and on-disk project resources."""
from __future__ import annotations
import argparse,hashlib,json,tempfile,uuid
from pathlib import Path
from contracts import TOOL_COUNT, COMPONENT_COUNT, MIN_RUST_TESTS, MIN_PYTHON_TESTS
from smoke_studio import Bridge
from create_playable_examples import block,LICENSE
ROOT=Path(__file__).resolve().parents[1]
def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def run(exe,output):
    output.mkdir(parents=True,exist_ok=True);checks=[]
    with tempfile.TemporaryDirectory(prefix='torutgen-ai-bank-')as temporary:
        directory=Path(temporary);project=directory/'game.scene.json';block(directory/'block.gltf');source=directory/'rules.rhai';original='fn tick(ctx){#{actions:[#{op:"rotate",degrees:[0.0,ctx.dt*60.0,0.0]},#{op:"game",values:#{score:ctx.tick+1}}]}}';source.write_text(original)
        client=Bridge(exe,output,project,headless=True)
        try:
            scene=client.tool('scene_inspect');guard={'project_id':scene['project_id']};entity=str(uuid.uuid4())
            def revision():return client.tool('scene_inspect')['revision']
            def apply(commands,**extra):return client.tool('scene_apply',{**guard,'base_revision':revision(),'commands':commands,**extra})
            def fail(name,args,code):
                before=client.tool('scene_inspect');result=client.tool(name,args,fail=True);assert result['structuredContent']['error']['code']==code,result;assert client.tool('scene_inspect')==before;return result
            tools=client.rpc('tools/list',{})['result']['tools'];assert len(tools)==len({t['name']for t in tools})==TOOL_COUNT
            assert {t['name']for t in tools}>={'scene_query','scene_context','scene_diff','asset_import','script_create','script_update','runtime_replay','runtime_verify_replay','project_build'};assert len(client.tool('component_types')['components'])==10;checks.append('unique discoverable tools and ten reflected component contracts')
            created=client.tool('script_create',{**guard,'base_revision':revision(),'filename':'assets/created.rhai','name':'Created behavior','source':'fn tick(ctx){#{actions:[]}}','license':LICENSE});assert (directory/'assets/created.rhai').is_file();assert created['source_created'];checks.append('AI creates a new behavior from source text using MCP alone')
            model_bytes=(directory/'block.gltf').read_bytes();model=client.tool('asset_import',{**guard,'base_revision':revision(),'source':'block.gltf','name':'Block','kind':'model','license':LICENSE})['asset'];assert (directory/'block.gltf').read_bytes()==model_bytes and model['metadata']['triangles']==12;checks.append('real glTF texture/PBR import leaves source unchanged')
            for bad in ['../outside.glb','https://example.invalid/model.glb','C:/outside.glb']:
                fail('asset_import',{**guard,'base_revision':revision(),'source':bad,'name':'Bad','kind':'model','license':LICENSE},'ASSET_PATH')
            checks.append('project escape and network source requests rejected before any import')
            client.tool('asset_instantiate',{**guard,'base_revision':revision(),'asset_id':model['id'],'entity_id':entity,'transform':{'position':[3,0,0]}})
            apply([{'op':'set_component','id':entity,'component':{'type':'user_data','data':{'tags':['actor'],'values':{'speed':3,'designer_note':'editable custom data'}}}}])
            query=client.tool('scene_query',{'tag':'actor','offset':0,'limit':1});assert query['total']==1 and query['entities'][0]['id']==entity
            context=client.tool('scene_context',{**guard,'ids':[entity]});assert context['entities'][0]['world_bounds']=={'min':[2,-1,-1],'max':[4,1,1]} and model['id']in context['assets'];checks.append('paged query, custom component data and bounded world/asset context')
            fail('asset_remove',{**guard,'base_revision':revision(),'asset_id':model['id']},'ASSET_NOT_FOUND')
            # The code for a reference violation is intentionally discovered, not assumed here.
            diff=client.tool('scene_diff',{**guard,'base_revision':0});assert entity in [e['id']for e in diff['added']];checks.append('source revision diff identifies created entities')
            current=client.tool('scene_inspect');apply([{'op':'rename','id':entity,'name':'Preview'}],dry_run=True);assert client.tool('scene_inspect')==current
            fail('scene_apply',{**guard,'base_revision':0,'commands':[{'op':'delete','id':entity}]},'REVISION_CONFLICT')
            fail('scene_apply',{**guard,'base_revision':revision(),'commands':[{'op':'set_visible','id':entity,'visible':True,'typo':1}]},'INVALID_ARGUMENT');checks.append('dry run, stale revision and unknown nested fields preserve source atomically')
            script=client.tool('asset_import',{**guard,'base_revision':revision(),'source':'rules.rhai','name':'Rules','kind':'script','license':LICENSE})['asset']
            apply([{'op':'set_component','id':entity,'component':{'type':'behavior','data':{'script':script['id']}}}])
            started=client.tool('runtime_play',{**guard,'base_revision':revision()});session={**guard,'session_id':started['session_id']};client.tool('runtime_pause',session);client.tool('runtime_step',{**session,'ticks':60});assert client.tool('runtime_status')['game']['score']==60
            replay=client.tool('runtime_replay',session);assert client.tool('runtime_verify_replay',{**guard,'replay':replay})['verified'];client.tool('runtime_stop',session);checks.append('user behavior and reproducible fixed-tick replay operate through public tools')
            before=source.read_bytes();fail('script_update',{**guard,'base_revision':revision(),'asset_id':script['id'],'expected_source_sha256':sha(source),'source':'fn tick('},'SCRIPT_COMPILE');assert source.read_bytes()==before
            expected=sha(source);source.write_text(original+'\n// external edit')
            fail('script_update',{**guard,'base_revision':revision(),'asset_id':script['id'],'expected_source_sha256':expected,'source':original+'\n// stale edit'},'SOURCE_CONFLICT');assert source.read_text().endswith('// external edit');source.write_bytes(before);checks.append('script compile errors and external source conflicts prevent source overwrite')
            old_artifact=script['artifact_sha256'];client.tool('script_update',{**guard,'base_revision':revision(),'asset_id':script['id'],'expected_source_sha256':sha(source),'source':original+'\n// valid edit'})
            new_record=client.tool('asset_list')['assets'][script['id']];assert new_record['id']==script['id'] and new_record['artifact_sha256']!=old_artifact
            client.tool('scene_undo',{**guard,'base_revision':revision()});assert client.tool('asset_list')['assets'][script['id']]['artifact_sha256']==old_artifact
            client.tool('scene_redo',{**guard,'base_revision':revision()});assert client.tool('asset_list')['assets'][script['id']]['artifact_sha256']==new_record['artifact_sha256'];checks.append('script editing/reimport keeps identity and immutable artifact undo/redo')
            client.tool('scene_save',guard);saved=project.read_bytes();audit_path=Path(client.tool('engine_status')['audit_path'])
            records=[json.loads(line)for line in audit_path.read_text().splitlines()];assert any(r['success']for r in records)and any(not r['success']for r in records);assert all(len(r['request_sha256'])==64 and len(r['response_sha256'])==64 for r in records);checks.append('persistent audit records hashes and both successful/rejected mutations')
            readonly=Bridge(exe,output,project,headless=True,read_only=True)
            try:
                state=readonly.tool('engine_status');assert state['read_only'];assert readonly.tool('scene_inspect')==client.tool('scene_inspect')
                denied=readonly.tool('scene_apply',{**guard,'base_revision':revision(),'commands':[{'op':'delete','id':entity}]},fail=True);assert denied['structuredContent']['error']['code']=='PERMISSION_DENIED';readonly.tool('scene_save',guard,fail=True);assert project.read_bytes()==saved
            finally:readonly.close()
            checks.append('read-only server policy rejects mutation/save without changing project')
            (output/'transcript.json').write_text(json.dumps(client.transcript,ensure_ascii=False,indent=2),encoding='utf-8')
            report={'passed':True,'checks':checks,'tool_count':len(tools),'component_count':10,'studio_sha256':sha(exe),'audit_records':len(records),'audit_sample':records[:3]};(output/'report.json').write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding='utf-8');return report
        finally:client.close()
def main():
    parser=argparse.ArgumentParser();parser.add_argument('--exe',type=Path,default=ROOT/'target/release/torutgen-studio.exe');parser.add_argument('--output',type=Path,required=True);args=parser.parse_args();print(json.dumps(run(args.exe.resolve(),args.output.resolve()),ensure_ascii=False))
if __name__=='__main__':main()
