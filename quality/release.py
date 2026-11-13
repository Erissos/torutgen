"""One local release gate: exact source, tests, real games, GPU evidence and portable packages."""
from __future__ import annotations
import argparse,datetime,hashlib,json,os,re,shutil,subprocess,tomllib,uuid,zipfile
from pathlib import Path
from contracts import TOOL_COUNT, COMPONENT_COUNT, MIN_RUST_TESTS, MIN_PYTHON_TESTS
ROOT=Path(__file__).resolve().parents[1]
GAMES=('harvest-run','island-relay')
def digest(path):return hashlib.sha256(Path(path).read_bytes()).hexdigest()
def version(root=ROOT):
    value=tomllib.loads((root/'Cargo.toml').read_text(encoding='utf-8'))['workspace']['package']['version']
    if (root/'VERSION').read_text(encoding='utf-8').strip()!=value:raise ValueError('VERSION/Cargo.toml mismatch')
    return value
def source_files(root=ROOT):
    files=[]
    for path in root.iterdir():
        if path.is_file()and(path.suffix in {".md",".toml",".lock",".ps1"}or path.name in {"VERSION","DOCS_VERSION",".gitignore"}):files.append(path)
    for folder in ['crates','apps','quality','docs','examples','.github']:
        files.extend(p for p in (root/folder).rglob('*')if p.is_file()and not any(part in {'__pycache__','target'}for part in p.relative_to(root).parts))
    return sorted(files)
def source_hash(root=ROOT):
    result=hashlib.sha256()
    for path in source_files(root):
        data=path.read_bytes();result.update(path.relative_to(root).as_posix().encode());result.update(b'\0');result.update(len(data).to_bytes(8,'little'));result.update(data)
    return result.hexdigest()
def run(args,log):
    result=subprocess.run([str(a)for a in args],cwd=ROOT,capture_output=True,text=True,encoding='utf-8',errors='replace',creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
    output=result.stdout+result.stderr;log.parent.mkdir(parents=True,exist_ok=True);log.write_text(output,encoding='utf-8')
    if result.returncode:raise RuntimeError(f'Failed: {args}; see {log}\n{output[-4000:]}')
    return output
def write_json(path,value):path.parent.mkdir(parents=True,exist_ok=True);path.write_text(json.dumps(value,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
def verify_package(folder):
    folder=folder.resolve();info=json.loads((folder/'build-info.json').read_text(encoding='utf-8'))
    for name,expected in info['files'].items():
        path=(folder/name).resolve()
        if not path.is_relative_to(folder)or not path.is_file()or digest(path)!=expected:raise ValueError(f'Package integrity mismatch: {name}')
    for name in ['torutgen.exe','torutgen-player.exe']:
        text=subprocess.check_output([str(folder/name),'--version'],text=True,encoding='utf-8',creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0)).strip()
        if text.split()[-1]!=info['version']:raise ValueError(f'Executable version mismatch: {name}')
    return info
def verify_game(folder):
    folder=folder.resolve();manifest=json.loads((folder/'manifest.json').read_text(encoding='utf-8'))
    for name,expected in manifest['files'].items():
        path=(folder/name).resolve()
        if not path.is_relative_to(folder)or not path.is_file()or digest(path)!=expected:raise ValueError(f'Game package integrity mismatch: {name}')
    actual=subprocess.check_output([str(folder/'torutgen-player.exe'),'--version'],text=True,encoding='utf-8',creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0)).strip()
    if actual.split()[-1]!=manifest['engine_version']:raise ValueError('Game player version mismatch')
    return manifest
def project_signature(path):
    scene=json.loads(path.read_text(encoding='utf-8'));
    if len({e['name']for e in scene['entities'].values()})!=len(scene['entities'])or len({a['name']for a in scene['assets'].values()})!=len(scene['assets']):raise ValueError('Example signatures require unique authored names')
    mapping={id:'entity:'+e['name']for id,e in scene['entities'].items()};mapping.update({id:'asset:'+a['name']for id,a in scene['assets'].items()})
    def normalized(value):
        if isinstance(value,str):return mapping.get(value,value)
        if isinstance(value,list):return [normalized(v)for v in value]
        if isinstance(value,dict):return {mapping.get(k,k):normalized(v)for k,v in value.items()}
        return value
    assets={a['name']:{k:a[k]for k in ['name','kind','source_sha256','artifact_sha256','license','metadata']}for a in scene['assets'].values()}
    return {'schema_version':scene['schema_version'],'camera':scene['camera'],'background':scene['background'],'entities':normalized(scene['entities']),'assets':assets}
def check_evidence(checks):
    if checks.get('status')!='Passed':raise ValueError('Release gate is not Passed')
    if checks['version']!=version()or checks['source_hash']!=source_hash():raise ValueError('Release checks do not match current source')
    for key,path in [('studio_sha256',ROOT/'target/release/torutgen-studio.exe'),('player_sha256',ROOT/'target/release/torutgen-player.exe')]:
        if checks[key]!=digest(path):raise ValueError('Executable changed after tests')
    for relative,expected in checks['evidence_files'].items():
        path=(ROOT/relative).resolve()
        if not path.is_relative_to(ROOT)or digest(path)!=expected:raise ValueError(f'Release evidence changed: {relative}')

def portable_guide(text,copied_names):
    """Keep portable links resolvable; mark repository-only references as plain paths."""
    def replace(match):
        label,target=match.groups()
        if not target or target.startswith('#')or re.match(r'^[a-z][a-z0-9+.-]*:',target,re.I):return match[0]
        name=Path(target.split('#',1)[0]).name
        if name in copied_names:return f'[{label}]({name})'
        return f'{label} (source reference: `{target}`)'
    return re.sub(r'\[([^\]]+)\]\(([^)]+)\)',replace,text)

def notices(cargo,output):
    metadata=json.loads(subprocess.check_output([cargo,'metadata','--offline','--locked','--format-version','1','--filter-platform','x86_64-pc-windows-msvc'],cwd=ROOT))
    ids={n['id'] for n in metadata['resolve']['nodes']};inventory=[];texts=['TÖRÜTGEN third-party notices. Resolved Windows build graph, including build dependencies. No license to TÖRÜTGEN itself is granted.']
    for p in sorted(metadata['packages'],key=lambda p:(p['name'],p['version'])):
        if not p['source'] or p['id'] not in ids:continue
        inventory.append({k:p[k] for k in ['name','version','license','repository','source']})
        base=Path(p['manifest_path']).parent;texts.append(f"\n{'='*72}\n{p['name']} {p['version']} — {p['license']}\n{p['repository'] or p['source']}")
        for f in sorted(base.rglob('*')):
            if f.is_file() and (f.name.lower().startswith(('license','copying','copyright','notice')) or ('fonts' in f.parts and f.suffix=='.txt')):
                texts.append(f'\n--- {f.relative_to(base).as_posix()} ---\n'+f.read_text(encoding='utf-8',errors='replace'))
    (output/'dependency-inventory.json').write_text(json.dumps(inventory,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
    (output/'THIRD_PARTY_LICENSES.txt').write_text('\n'.join(texts),encoding='utf-8')

def suite(ver,evidence):
    start_hash=source_hash()
    cargo=shutil.which('cargo')or str(Path(os.environ['USERPROFILE'])/'.cargo/bin/cargo.exe')
    run([cargo,'fmt','--all','--','--check'],evidence/'format.log')
    text=run([cargo,'test','--workspace','--release','--locked','--','--quiet'],evidence/'rust-tests.log');unit_count=sum(map(int,re.findall(r'test result: ok\. (\d+) passed;',text)))
    run([cargo,'clippy','--workspace','--all-targets','--release','--locked','--','-D','warnings'],evidence/'clippy.log')
    run(['python','quality/validate_docs.py'],evidence/'documents.log')
    text=run(['python','-m','unittest','discover','-s','quality','-p','test_*.py','-q'],evidence/'python-tests.log');python_count=int(re.search(r'Ran (\d+) tests',text)[1])
    run([cargo,'build','--workspace','--release','--locked'],evidence/'build.log');notices(cargo,ROOT/'target/release')
    studio=ROOT/'target/release/torutgen-studio.exe';player=ROOT/'target/release/torutgen-player.exe';proof=[evidence/name for name in ['format.log','rust-tests.log','clippy.log','documents.log','python-tests.log','build.log']]
    run(['python','quality/benchmark_studio.py','--output',evidence/'studio-benchmark'],evidence/'studio-benchmark.log');proof.extend([evidence/'studio-benchmark/report.json',evidence/'studio-benchmark/1000/studio.png',evidence/'studio-benchmark/5000/studio.png'])
    run(['python','quality/smoke_project_templates.py','--output',evidence/'project-templates'],evidence/'project-templates.log');proof.extend([evidence/'project-templates/report.json',evidence/'project-templates/transcript.json'])
    generated=evidence/('generated-'+uuid.uuid4().hex[:10])
    run(['python','quality/create_playable_examples.py','--directory',generated,'--output',evidence/'creation'],evidence/'creation.log')
    for name in GAMES:
        if project_signature(generated/name/'game.scene.json')!=project_signature(ROOT/'examples/playable'/name/'game.scene.json'):raise ValueError(f'Bundled example diverges from public AI generation: {name}')
        proof.append(evidence/'creation'/name/'creation-transcript.json')
    run(['python','quality/smoke_ai_tasks.py','--output',evidence/'ai-bank'],evidence/'ai-bank.log');proof.append(evidence/'ai-bank/report.json')
    for backend in ['auto','dx12']:
        for feature,script in [('asset-preview','smoke_asset_preview.py'),('script-workspace','smoke_script_workspace.py'),('draft-recovery','smoke_draft_recovery.py'),('task-workflow','smoke_task_workflow.py'),('editor-interactions','smoke_editor_interactions.py'),('physics-hierarchy','smoke_physics_hierarchy.py'),('inspector','smoke_inspector.py'),('scene-game','smoke_scene_game.py')]:
            feature_output=evidence/f'{feature}-{backend}'
            run(['python','quality/'+script,'--backend',backend,'--output',feature_output],evidence/f'{feature}-{backend}.log')
            proof.extend(feature_output/name for name in ['report.json','transcript.json']);proof.extend(sorted(feature_output.rglob('*.png')))
            if feature=='inspector':proof.extend(feature_output/name for name in ['native-accessibility.json','legacy/transcript.json'])
            if feature=='scene-game':proof.extend(feature_output/name for name in ['native-accessibility.json','win-replay.json','portable-gpu.json'])
        run(['python','quality/smoke_ux.py','--backend',backend,'--output',evidence/f'ux-{backend}'],evidence/f'ux-{backend}.log');proof.extend(evidence/f'ux-{backend}'/name for name in ['report.json','transcript.json','native-accessibility.json']);proof.extend(sorted((evidence/f'ux-{backend}').glob('*.png')))
        run(['python','quality/smoke_runtime.py','--backend',backend,'--output',evidence/f'runtime-{backend}'],evidence/f'runtime-{backend}.log');proof.append(evidence/f'runtime-{backend}/report.json')
        run(['python','quality/smoke_visual.py','--project',generated/'harvest-run/game.scene.json','--backend',backend,'--output',evidence/f'visual-{backend}'],evidence/f'visual-{backend}.log');proof.extend(evidence/f'visual-{backend}'/name for name in ['report.json','viewport.png','studio.png'])
        run(['python','quality/smoke_playable.py','--projects',generated,'--backend',backend,'--output',evidence/f'playable-{backend}'],evidence/f'playable-{backend}.log')
        for name in GAMES:proof.extend(evidence/f'playable-{backend}'/name/file for file in ['report.json','win-replay.json','portable-gpu.json','portable-replay.json','portable-win.png','transcript.json'])
    from smoke_visual import compare
    comparison=compare(evidence/'visual-auto/viewport.png',evidence/'visual-dx12/viewport.png');write_json(evidence/'backend-comparison.json',comparison);proof.append(evidence/'backend-comparison.json')
    run(['python','quality/smoke_studio.py','--backend','auto','--output',evidence/'studio-regression'],evidence/'studio-regression.log');proof.append(evidence/'studio-regression/report.json')
    run(['python','quality/benchmark_engine.py','--model-project',generated/'harvest-run/game.scene.json','--output',evidence/'benchmark-auto'],evidence/'benchmark-auto.log');proof.append(evidence/'benchmark-auto/summary.json')
    if source_hash()!=start_hash:raise ValueError('Source inputs changed while the release gate was running')
    return {'version':ver,'status':'Passed','date_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'source_hash':start_hash,'cargo':cargo,'cargo_lock_sha256':digest(ROOT/'Cargo.lock'),'studio_sha256':digest(studio),'player_sha256':digest(player),'rust_unit_tests_passed':unit_count,'python_regression_tests_passed':python_count,'format':'Passed','clippy':'Passed','documentation_validation':'Passed','tool_count':TOOL_COUNT,'component_count':10,'generated_projects':str(generated.relative_to(ROOT)),'example_signatures_match_public_generation':True,'evidence_files':{str(path.relative_to(ROOT).as_posix()):digest(path)for path in proof}}

def package_only(checks):
    check_evidence(checks);ver=checks['version'];evidence=ROOT/'evidence/releases'/ver;folder=ROOT.parent/'dist'/f'torutgen-{ver}'
    if folder.exists():
        info=verify_package(folder)
        if info.get('source_hash')!=checks['source_hash']:raise ValueError('Preserved release already exists for different inputs; increment VERSION before packaging')
        return json.loads((evidence/'package.json').read_text(encoding='utf-8'))
    final_folder=folder;folder=folder.parent/('.'+folder.name+'-staging-'+uuid.uuid4().hex[:8]);folder.mkdir(parents=True);shutil.copy2(ROOT/'target/release/torutgen-studio.exe',folder/'torutgen.exe');shutil.copy2(ROOT/'target/release/torutgen-player.exe',folder/'torutgen-player.exe')
    notices(checks['cargo'],folder);shutil.copy2(ROOT/'NOTICE.md',folder/'NOTICE.md')
    shutil.copytree(ROOT/'examples/playable',folder/'examples/playable')
    for path in (ROOT/'examples').glob('*.scene.json'):(folder/'examples').mkdir(exist_ok=True);shutil.copy2(path,folder/'examples'/path.name)
    guides=[ROOT/'docs/02-engineering'/name for name in ['PLAYABLE_SDK.md','AI_CONNECTION.md','AI_TASK_WORKFLOW.md','PLAYABLE_RUN_REPORT.md','UX_RUN_REPORT.md','EDITOR_COMPARISON.md']]+[ROOT/'docs/03-delivery/ASSESSMENT_0_4.md'];copied_names={path.name for path in guides}
    for path in guides:(folder/path.name).write_text(portable_guide(path.read_text(encoding='utf-8'),copied_names),encoding='utf-8')
    (folder/'README.txt').write_text(f'TÖRÜTGEN {ver} · Windows x64 development release\nStart-Studio.cmd copies an editable Harvest Run project on first use.\nStart-Harvest-Run.cmd / Start-Island-Relay.cmd run independent games.\nWASD move; Space jump; R restart; Esc close Player; F5 Play/Stop in Studio.\nSee PLAYABLE_SDK.md and AI_CONNECTION.md. No embedded model or provider key is required.\nRuntime assets and original editable sources are included in examples; standalone game exports omit original model sources.\nRead build-info.json and acceptance.json for exact local evidence and limitations.\n',encoding='utf-8')
    (folder/'Start-Studio.cmd').write_text('@echo off\r\nsetlocal\r\ncd /d "%~dp0"\r\nif not exist "projects\\harvest-run\\" xcopy "examples\\playable\\harvest-run" "projects\\harvest-run\\" /E /I /H /Q >nul\r\nif not exist "projects\\harvest-run\\game.scene.json" exit /b 1\r\nstart "" "%~dp0torutgen.exe" --project "%~dp0projects\\harvest-run\\game.scene.json" --output-dir "%~dp0captures" --welcome\r\n',encoding='ascii',newline='')
    for name,title in [('harvest-run','Harvest-Run'),('island-relay','Island-Relay')]:
        (folder/f'Start-{title}.cmd').write_text(f'@echo off\r\ncd /d "%~dp0"\r\nstart "" "%~dp0torutgen-player.exe" --project "%~dp0examples\\playable\\{name}\\game.scene.json"\r\n',encoding='ascii',newline='')
    info={k:v for k,v in checks.items()if k!='cargo'};info.update(product='TÖRÜTGEN',documentation_version=(ROOT/'DOCS_VERSION').read_text().strip(),target='x86_64-pc-windows-msvc',source_git_commit=None,source_state='Uncommitted workspace; original Git bundle unchanged',formal_milestone_closure=False)
    info['files']={p.relative_to(folder).as_posix():digest(p)for p in folder.rglob('*')if p.is_file()};write_json(folder/'build-info.json',info);verify_package(folder)
    # Execute copied binaries from another directory with no source tree or toolchain on PATH.
    package_smoke={}
    clean_env={key:os.environ[key]for key in ['SystemRoot','WINDIR','TEMP','TMP','USERPROFILE','LOCALAPPDATA']if key in os.environ};clean_env['PATH']=str(Path(os.environ['SystemRoot'])/'System32')
    for name in GAMES:
        report=evidence/f'packaged-{name}.json';result=subprocess.run([str(folder/'torutgen-player.exe'),'--project',str(folder/'examples/playable'/name/'game.scene.json'),'--headless','--ticks','1','--report',str(report)],cwd=folder,env=clean_env,capture_output=True,timeout=30,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0));result.check_returncode();value=json.loads(report.read_text());assert value['source_unchanged'];package_smoke[name]={'source_unchanged':True,'version':value['version']}
    from smoke_project_templates import run as test_templates
    package_smoke['project_templates']=test_templates(folder/'torutgen.exe',evidence/'packaged-project-templates')['passed']
    final_games=ROOT.parent/'dist'/f'torutgen-games-{ver}'
    if final_games.exists():raise ValueError('Preserved game distribution already exists; choose a new release version')
    games=final_games.parent/('.'+final_games.name+'-staging-'+uuid.uuid4().hex[:8]);games.mkdir()
    for name in GAMES:
        report=json.loads((evidence/'playable-auto'/name/'report.json').read_text(encoding='utf-8'));destination=games/name
        if not destination.exists():shutil.copytree(report['build']['directory'],destination)
        verify_game(destination)
    check_evidence(checks)
    from assess_release import assess
    assessment=assess(checks,evidence,folder,games,package_smoke);write_json(evidence/'acceptance.json',assessment);write_json(folder/'acceptance.json',assessment)
    info['all_areas_at_least_6']=assessment['all_areas_at_least_6'];info['files']['acceptance.json']=digest(folder/'acceptance.json');write_json(folder/'build-info.json',info);verify_package(folder)
    final_archive=final_folder.parent/(final_folder.name+'-windows-x64.zip')
    if final_archive.exists():raise ValueError('Preserved release archive already exists without its matching directory')
    archive=folder.parent/(folder.name+'.zip')
    with zipfile.ZipFile(archive,'w',compression=zipfile.ZIP_DEFLATED,compresslevel=9)as z:
        for name in list(info['files'])+['build-info.json']:z.write(folder/name,f'{final_folder.name}/{name}')
    with zipfile.ZipFile(archive)as z:
        if z.testzip():raise ValueError('ZIP CRC mismatch')
    folder.rename(final_folder);games.rename(final_games);archive.rename(final_archive)
    package={'version':ver,'folder':str(final_folder),'archive':str(final_archive),'archive_sha256':digest(final_archive),'studio_sha256':checks['studio_sha256'],'player_sha256':checks['player_sha256'],'games':str(final_games),'all_areas_at_least_6':assessment['all_areas_at_least_6']};write_json(evidence/'package.json',package);return package

def require_unpublished_version(ver,root=ROOT):
    folder=root.parent/'dist'/f'torutgen-{ver}'
    if folder.exists()or folder.with_name(folder.name+'-windows-x64.zip').exists():raise ValueError('Preserved published release: use --verify/--package-only or choose a new VERSION before rerunning evidence')

def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--package-only',action='store_true');parser.add_argument('--verify',type=Path);parser.add_argument('--verify-game',type=Path);parser.add_argument('--prepare-notices',action='store_true');args=parser.parse_args()
    if args.verify:print(json.dumps({'verified':verify_package(args.verify)['version']}));return
    if args.verify_game:print(json.dumps({'verified_game':verify_game(args.verify_game)['engine_version']}));return
    if args.prepare_notices:
        cargo=shutil.which('cargo')or str(Path(os.environ['USERPROFILE'])/'.cargo/bin/cargo.exe');output=ROOT/'target/release';output.mkdir(parents=True,exist_ok=True);notices(cargo,output);print('Prepared current dependency notices');return
    ver=version()
    if not args.package_only:require_unpublished_version(ver)
    evidence=ROOT/'evidence/releases'/ver;evidence.mkdir(parents=True,exist_ok=True);path=evidence/'checks.json'
    if args.package_only:checks=json.loads(path.read_text(encoding='utf-8'))
    else:
        write_json(path,{'version':ver,'status':'Running'})
        try:checks=suite(ver,evidence);write_json(path,checks)
        except Exception as error:write_json(path,{'version':ver,'status':'Failed','error':str(error)});raise
    print(json.dumps(package_only(checks),ensure_ascii=False))
if __name__=='__main__':main()

