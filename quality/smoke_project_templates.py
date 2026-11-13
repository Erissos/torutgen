"""Exercise actual bundled project creation through public MCP, including root/source isolation."""
from __future__ import annotations
import argparse,hashlib,json,tempfile
from pathlib import Path
from smoke_studio import Bridge
ROOT=Path(__file__).resolve().parents[1]

def run(executable,output):
    output.mkdir(parents=True,exist_ok=True);results=[];snapshots={}
    with tempfile.TemporaryDirectory(prefix='torutgen-template-mcp-')as temporary:
        root=Path(temporary).resolve();client=Bridge(executable,output,root/'initial.scene.json',headless=True)
        try:
            for template in ['harvest_run','island_relay','empty']:
                before=client.tool('scene_inspect');old_root=Path(client.tool('engine_status')['project_path']).parent
                status=client.tool('project_create',{'project_id':before['project_id'],'base_revision':before['revision'],'filename':template+'.scene.json','template':template})
                path=Path(status['project_path']);scene=client.tool('scene_inspect')
                assert path==old_root/template/'game.scene.json' and path.is_file() and path.resolve().is_relative_to(root)
                assert scene['project_id']!=before['project_id'];assert path.parent!=old_root
                for asset in scene['assets'].values():
                    source=path.parent/asset['source_path'];snapshots[source]=hashlib.sha256(source.read_bytes()).hexdigest()
                assert all(hashlib.sha256(source.read_bytes()).hexdigest()==expected for source,expected in snapshots.items())
                results.append({'template':template,'entities':len(scene['entities']),'assets':len(scene['assets']),'independent_root':True,'prior_sources_preserved':True})
            client.tool('engine_shutdown');transcript=client.transcript.copy();client.close()
        finally:
            if client.process.poll()is None:client.abort()
    report={'passed':True,'studio_sha256':hashlib.sha256(executable.read_bytes()).hexdigest(),'results':results,'scope':'Public MCP through executable; does not inject native picker input or claim human onboarding results.'}
    (output/'report.json').write_text(json.dumps(report,indent=2),encoding='utf-8');(output/'transcript.json').write_text(json.dumps(transcript,ensure_ascii=False,indent=2),encoding='utf-8');return report

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--exe',type=Path,default=ROOT/'target/release/torutgen-studio.exe');parser.add_argument('--output',type=Path,required=True);args=parser.parse_args();print(json.dumps(run(args.exe.resolve(),args.output.resolve())))
