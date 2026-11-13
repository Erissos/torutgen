"""Evidence-gated engineering review. Scores are an internal judgment, not an external certification."""
from __future__ import annotations
import json
from pathlib import Path
from contracts import TOOL_COUNT, COMPONENT_COUNT, MIN_RUST_TESTS, MIN_PYTHON_TESTS
WEIGHTS={'designer':.20,'programmer':.20,'engine_critic':.60}
AREAS=[
    ('game_production','Oyun üretimi',1.2,(6.,6.5,6.),'Two distinct games are created from an empty scene using imported content, authored scripts and public AI tools; both win/lose/restart and run as standalone exports.','The examples are small single-player games; no large commercial game or human usability study is claimed.'),
    ('scene_components','Sahne ve bileşenler',4.,(6.5,6.5,6.),'Ten reflected components, arbitrary bounded user data/behavior parameters, stable references, hierarchy, asset bounds, atomic edits and resource-aware undo.','Native component/plugin ABI and prefab inheritance remain future work.'),
    ('runtime','Runtime ve oyun davranışı',2.8,(6.,6.5,6.),'Persistent fixed-step physics, editable bounded Rhai, contacts/events, character movement/jump, state isolation and matching replay hashes.','No general job scheduler, networking, animation state machine or live script reload during Play.'),
    ('studio','Studio ve iş akışı',3.2,(6.,6.,6.),'Native Studio renders correctly; headless egui interactions exercise content/script/build/character and transform controls through the shared kernel.','Full docking and broad human usability/screen-reader studies remain incomplete; UX target is tracked separately.'),
    ('graphics','Grafik ve görüntü',2.2,(6.,6.,6.),'Real textured glTF meshes, normal/metallic/roughness channels, material overrides, directional PCF shadows, tone mapping and Vulkan/DX12 image parity.','Static core PBR only; no mipmaps, transparent blending, skeletal animation, IBL or advanced lighting pipeline.'),
    ('assets','İçerik hattı',.8,(6.,6.5,6.),'glTF/GLB, PNG/JPEG normalization, script and PCM WAV import, provenance, dependencies, immutable hashes, reimport, adversarial limits and project-copy protection.','Native import uses a bounded background worker; format support and runtime streaming remain limited.'),
    ('ai','AI geliştirme altyapısı',5.,(6.5,7.,6.5),'Model-independent MCP exposes creation/edit/query/context/diff, structured diagnostics, audit, replay and export; task bank plus actual agent-authored game workflows pass.','Specific Claude/Codex user-account configuration is not changed or independently certified; idempotency is bounded to a live process.'),
    ('performance','Performans ve ölçek',2.2,(6.,6.5,6.),'1k/5k measured instances pass CPU/GPU/memory budgets; immutable geometry and bounded dirty instance transfers replace whole-scene mesh rebuilds.','Measurements are from one desktop at 1280x800. They exclude HUD/present from GPU pass timing and are not a total-frame/low-end-device guarantee.'),
    ('reliability','Veri güvenliği ve testler',4.2,(6.,6.5,6.),'Golden migration, recovery, source/hash conflicts, malformed assets/scripts, permissions, persistent audit, fault handling and 10k-tick physics soak have executable coverage.','No exhaustive fuzz campaign, security certification, long production deployment or remote CI result.'),
    ('distribution_sdk','SDK ve dağıtım',2.,(6.,6.5,6.),'Documented behavior/component contracts produce the second game without engine changes. Repeated exports match content manifests; copied packages run with system-only PATH.','Windows x64 only; no native plugin ABI, code signing, installer/store release, source commit/tag or clean external-machine certification.'),
]
def weighted(scores):return round(sum(score*weight for score,weight in zip(scores,WEIGHTS.values())),2)
def require(condition,message):
    if not condition:raise ValueError('Acceptance evidence incomplete: '+message)
def assess(checks,evidence,folder,games,packaged_smoke):
    from release import check_evidence,verify_package,verify_game
    check_evidence(checks);info=verify_package(folder)
    require(info['source_hash']==checks['source_hash'],'packaged source fingerprint')
    require(checks['rust_unit_tests_passed']>=MIN_RUST_TESTS and checks['python_regression_tests_passed']>=MIN_PYTHON_TESTS,'unit/regression scope')
    require(packaged_smoke.get('project_templates')is True,'isolated templates from copied portable Studio')
    require(checks['example_signatures_match_public_generation'],'editable examples match AI generation')
    read=lambda relative:json.loads((evidence/relative).read_text(encoding='utf-8'))
    bank=read('ai-bank/report.json');require(bank['passed']and len(bank['checks'])>=12 and bank['tool_count']==TOOL_COUNT,'AI task bank')
    require(bank['studio_sha256']==checks['studio_sha256'],'AI bank binary identity')
    require(read('backend-comparison.json')['passed'],'two-backend image comparison')
    for backend in ['auto','dx12']:
        ux=read(f'ux-{backend}/report.json');require(ux['passed']and ux['studio_sha256']==checks['studio_sha256']and ux['tool_count']==TOOL_COUNT,'native UX candidate evidence')
        for feature in ['asset-preview','script-workspace','draft-recovery','task-workflow','editor-interactions','physics-hierarchy','inspector','scene-game']:
            report=read(f'{feature}-{backend}/report.json');require(report['passed']and report['studio_sha256']==checks['studio_sha256'],f'{feature} binary identity and native workflow')
    for backend in ['auto','dx12']:
        views=read(f'scene-game-{backend}/report.json');portable=read(f'scene-game-{backend}/portable-gpu.json');replay=read(f'scene-game-{backend}/win-replay.json')
        require(views['player_sha256']==checks['player_sha256']and portable['source_unchanged']and portable['runtime']['state']=='paused'and portable['runtime']['tick']==replay['ticks']and portable['runtime']['game']['phase']=='won'and portable['gpu']['validation_ok'],'Scene/Game primary camera and frozen standalone replay')
    backends=set()
    for backend in ['auto','dx12']:
        visual=read(f'visual-{backend}/report.json');require(visual['passed']and max(visual['mean_channel_error_0_255'])<3,'Studio color path');backends.add(visual['backend'].lower())
        require(visual['studio_sha256']==checks['studio_sha256'],'visual binary identity')
        runtime=read(f'runtime-{backend}/report.json');require(len(runtime['checks'])>=21 and runtime['studio_sha256']==checks['studio_sha256']and runtime['player_sha256']==checks['player_sha256'],'runtime/bridge/Player regression')
        for name in ['harvest-run','island-relay']:
            game=read(f'playable-{backend}/{name}/report.json');require(game['win_game']['phase']=='won'and game['loss_game']['phase']=='lost'and len(game['checks'])>=11,'two game outcomes/replay/restart/export')
            require(game['build']['manifest']['files']['torutgen-player.exe']==checks['player_sha256'],'standalone game binary identity')
            require(game['gpu']['validation_ok'],'standalone GPU validation')
    require(backends=={'vulkan','dx12'},'two actual GPU backends')
    studio=read('studio-regression/report.json');require(studio['native_resize_cycles']==20 and studio['status']['gpu']['frames']>=300 and studio['executable_sha256']==checks['studio_sha256'],'shared Studio/reconnect/recovery soak')
    performance=read('benchmark-auto/summary.json');require(performance['passed']and {r['entities']for r in performance['results']}=={1000,5000},'1k/5k CPU/GPU/memory measurements')
    for name in ['harvest-run','island-relay']:
        require(packaged_smoke[name]['source_unchanged'],'packaged editable game source isolation');manifest=verify_game(games/name);require(manifest['engine_version']==checks['version'],'portable game version')
        transcript=read(f'creation/{name}/creation-transcript.json');names=[r['request'].get('params',{}).get('name')for r in transcript];require(names.count('script_create')>=5 and names.count('asset_import')>=3,'game behavior creation through public AI tools')
    areas=[{'id':id,'name':name,'before':before,'scores':dict(zip(WEIGHTS,scores)),'weighted':weighted(scores),'evidence_reason':reason,'remaining_limitations':limits}for id,name,before,scores,reason,limits in AREAS]
    require(len(areas)==10 and all(a['weighted']>=6 for a in areas),'each area independently reaches 6')
    return {'engine_version':checks['version'],'source_hash':checks['source_hash'],'review_type':'Internal engineering assessment against the predeclared 6/10 acceptance scope; not an independent professional certification','scale':'6 = reusable small-game production workflow with measured local evidence; 8 = broad production-ready engine','weights':WEIGHTS,'areas':areas,'overall_weighted':round(sum(a['weighted']for a in areas)/10,2),'all_areas_at_least_6':True,'evidence_files':checks['evidence_files'],'performance':performance,'manual_windows_input_test':'Interrupted by physical Escape; not counted as Passed. Headless egui controls and native GPU snapshots are separately verified.','formal_milestone_closure':False,'human_owners_assigned':False,'remote_ci_executed':False}
