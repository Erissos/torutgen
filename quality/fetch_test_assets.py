"""Fetch the documented CC0 Khronos test model; verify cached bytes on later runs."""
import hashlib,json,urllib.request
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
DEST=ROOT/'examples/source-assets/avocado'
DEST.mkdir(parents=True,exist_ok=True)
manifest=DEST/'provenance.json'
def get(url):
    with urllib.request.urlopen(urllib.request.Request(url,headers={'User-Agent':'Torutgen-asset-fixture'}),timeout=30)as r:
        data=r.read(32*1024*1024+1)
        if len(data)>32*1024*1024:raise ValueError('Download exceeds fixture size limit')
        return data
if manifest.exists():
    metadata=json.loads(manifest.read_text(encoding='utf-8'));data=(DEST/'Avocado.glb').read_bytes()
    assert hashlib.sha256(data).hexdigest()==metadata['sha256'],'Cached asset modified'
else:
    commits=json.loads(get('https://api.github.com/repos/KhronosGroup/glTF-Sample-Assets/commits?path=Models/Avocado&per_page=1'))
    revision=commits[0]['sha'];prefix=f'https://raw.githubusercontent.com/KhronosGroup/glTF-Sample-Assets/{revision}/Models/Avocado'
    readme=get(prefix+'/README.md').decode('utf-8');assert 'Creative Commons Zero' in readme
    data=get(prefix+'/glTF-Binary/Avocado.glb');assert data[:4]==b'glTF'
    (DEST/'Avocado.glb').write_bytes(data);(DEST/'UPSTREAM_README.md').write_text(readme,encoding='utf-8')
    metadata={'name':'Avocado','upstream_revision':revision,'url':prefix+'/glTF-Binary/Avocado.glb','sha256':hashlib.sha256(data).hexdigest(),'license':{'identifier':'CC0-1.0','attribution':'Avocado, Microsoft, 2017. Public / Creative Commons Zero 1.0 Universal.','source_url':'https://github.com/KhronosGroup/glTF-Sample-Assets/tree/main/Models/Avocado'}}
    manifest.write_text(json.dumps(metadata,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print(json.dumps({'asset':str(DEST/'Avocado.glb'),'bytes':len(data),'sha256':metadata['sha256'],'license':metadata['license']['identifier']}))
