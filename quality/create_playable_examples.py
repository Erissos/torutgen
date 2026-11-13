"""Build two editable games from an empty scene through the public AI tool interface."""
from __future__ import annotations
import argparse, base64, hashlib, json, math, shutil, struct, uuid, wave, zlib
from pathlib import Path
from smoke_studio import Bridge
ROOT=Path(__file__).resolve().parents[1]
NAMESPACE=uuid.UUID('a9c2970c-ff82-4cdf-8986-e017015e6ec3')
def uid(name):return str(uuid.uuid5(NAMESPACE,name))
def png():
    def chunk(kind,data):return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data))
    rows=b''.join(b'\0'+b''.join(bytes((90,115,135,255) if (x+y)%2 else (140,165,180,255)) for x in range(4)) for y in range(4))
    return b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',4,4,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(rows))+chunk(b'IEND',b'')
def block(path):
    faces=[([0,0,1],[[-1,-1,1],[1,-1,1],[1,1,1],[-1,1,1]]),([0,0,-1],[[1,-1,-1],[-1,-1,-1],[-1,1,-1],[1,1,-1]]),([1,0,0],[[1,-1,1],[1,-1,-1],[1,1,-1],[1,1,1]]),([-1,0,0],[[-1,-1,-1],[-1,-1,1],[-1,1,1],[-1,1,-1]]),([0,1,0],[[-1,1,1],[1,1,1],[1,1,-1],[-1,1,-1]]),([0,-1,0],[[-1,-1,-1],[1,-1,-1],[1,-1,1],[-1,-1,1]])]
    positions=[];normals=[];uv=[];indices=[]
    for normal,points in faces:
        start=len(positions);positions+=points;normals += [normal]*4;uv += [[0,0],[1,0],[1,1],[0,1]];indices += [start,start+1,start+2,start,start+2,start+3]
    data=bytearray();views=[];accessors=[]
    for values,fmt,kind,count,extra in [(positions,'3f','VEC3',24,{'min':[-1]*3,'max':[1]*3}),(normals,'3f','VEC3',24,{}),(uv,'2f','VEC2',24,{}),(indices,'I','SCALAR',36,{})]:
        offset=len(data)
        for value in values:data.extend(struct.pack('<'+fmt,*(value if isinstance(value,list) else [value])))
        views.append({'buffer':0,'byteOffset':offset,'byteLength':len(data)-offset});accessors.append({'bufferView':len(views)-1,'componentType':5125 if kind=='SCALAR' else 5126,'count':count,'type':kind,**extra})
    doc={'asset':{'version':'2.0','generator':'TÖRÜTGEN AI acceptance fixture'},'buffers':[{'uri':'data:application/octet-stream;base64,'+base64.b64encode(data).decode(),'byteLength':len(data)}],'bufferViews':views,'accessors':accessors,'images':[{'uri':'data:image/png;base64,'+base64.b64encode(png()).decode()}],'textures':[{'source':0}],'materials':[{'name':'Architectural tile','pbrMetallicRoughness':{'baseColorTexture':{'index':0},'metallicFactor':0.15,'roughnessFactor':0.65}}],'meshes':[{'primitives':[{'attributes':{'POSITION':0,'NORMAL':1,'TEXCOORD_0':2},'indices':3,'material':0}]}],'nodes':[{'mesh':0}],'scenes':[{'nodes':[0]}],'scene':0}
    path.write_text(json.dumps(doc),encoding='utf-8')
LICENSE={'identifier':'LicenseRef-TORUTGEN-Project-Asset','attribution':'Original project example content. No separate public license granted.','source_url':'local:examples/game-kit'}
SCRIPTS={
'collect.rhai':'''fn tick(ctx) {
    for c in ctx.contacts {
        if c.entered && c.tags.contains("player") {
            return #{actions:[#{op:"game",values:#{score:ctx.game.score+1}},#{op:"sound",asset:ctx.params.sound},#{op:"despawn"}]};
        }
    }
    return #{actions:[#{op:"rotate",degrees:[0.0,45.0*ctx.dt,0.0]}]};
}''',
'exit.rhai':'''fn tick(ctx) {
    for c in ctx.contacts {
        if !c.exited && c.tags.contains("player") && ctx.game.score>=ctx.params.required {
            return #{actions:[#{op:"game",values:#{phase:"won"}}]};
        }
    }
    return #{actions:[]};
}''',
'maze_manager.rhai':'''fn tick(ctx) {
    let actions=[#{op:"game",values:#{hud:"HARVEST RUN | Collect 5 avocados, then reach the green gate. WASD move · Space jump · R restart",title:"Harvest Run"}}];
    if ctx.game.time>=90.0 || ctx.game.health<=0 {actions.push(#{op:"game",values:#{phase:"lost"}});}
    return #{actions:actions};
}''',
'platform_manager.rhai':'''fn tick(ctx) {
    let actions=[#{op:"game",values:#{hud:"ISLAND RELAY | Cross the islands, collect the avocado and reach the beacon. WASD move · Space jump · R restart",title:"Island Relay"}}];
    for actor in ctx.actors {if actor.tags.contains("player") && actor.position[1]< -5.0 {actions.push(#{op:"game",values:#{phase:"lost"}});}}
    if ctx.game.time>=45.0 {actions.push(#{op:"game",values:#{phase:"lost"}});}
    return #{actions:actions};
}''',
'hazard.rhai':'''fn tick(ctx) {
    for c in ctx.contacts {if c.entered && c.tags.contains("player") {return #{actions:[#{op:"game",values:#{health:ctx.game.health-25}}]};}}
    return #{actions:[]};
}''',
}
def prepare_sources(directory):
    source=directory/'assets';source.mkdir(exist_ok=True)
    avocado=ROOT/'examples/source-assets/avocado'
    for name in ['Avocado.glb','UPSTREAM_README.md','provenance.json']:shutil.copy2(avocado/name,source/name)
    block(source/'Block.gltf')
    with wave.open(str(source/'collect.wav'),'wb')as wav:
        wav.setparams((1,2,22050,0,'NONE','not compressed'));samples=[int(9000*math.sin(i/22050*2*math.pi*(660+660*i/6000))*(1-i/6000))for i in range(6000)];wav.writeframes(struct.pack('<'+'h'*len(samples),*samples))
def create(exe,directory,kind,output):
    directory.mkdir(parents=True,exist_ok=True);output.mkdir(parents=True,exist_ok=True);prepare_sources(directory)
    project=directory/'game.scene.json';assert not project.exists(),f'Refusing to replace {project}'
    client=Bridge(exe,output,project,headless=True)
    try:
        scene=client.tool('scene_inspect');pid=scene['project_id'];revision=scene['revision'];guard={'project_id':pid}
        def apply(commands):
            nonlocal revision
            result=client.tool('scene_apply',{**guard,'base_revision':revision,'commands':commands});revision=result['scene']['revision'];return result
        apply([{'op':'delete','id':id}for id in scene['entities']])
        assets={}
        for filename,asset_kind in [('Avocado.glb','model'),('Block.gltf','model'),('collect.wav','audio')]:
            license={'identifier':'CC0-1.0','attribution':'Avocado © Microsoft 2017; Khronos glTF Sample Assets.','source_url':'https://github.com/KhronosGroup/glTF-Sample-Assets/tree/main/Models/Avocado'}if filename=='Avocado.glb'else LICENSE
            record=client.tool('asset_import',{**guard,'base_revision':revision,'source':'assets/'+filename,'name':filename,'kind':asset_kind,'license':license});revision=record['revision'];assets[filename]=record['asset']['id']
        for filename,text in SCRIPTS.items():
            record=client.tool('script_create',{**guard,'base_revision':revision,'filename':'assets/'+filename,'name':filename,'source':text,'license':LICENSE});revision=record['revision'];assets[filename]=record['asset']['id']
        commands=[]
        def entity(name,position,scale=(1,1,1),color=(1,1,1),model=None,components=None):
            id=uid(kind+'/'+name);commands.append({'op':'spawn_entity','id':id,'name':name,'kind':'cube'if model else'empty','color':list(color),'transform':{'position':list(position),'scale':list(scale)}})
            if model:commands.append({'op':'set_component','id':id,'component':{'type':'mesh_renderer','data':{'asset':assets[model],'color':list(color)}}})
            for typ,data in (components or {}).items():commands.append({'op':'set_component','id':id,'component':{'type':typ,'data':data}})
            return id
        def behavior(name,params={}):return {'script':assets[name],'enabled':True,'parameters':params}
        def solid(name,position,scale,color=(1,1,1)):return entity(name,position,scale,color,'Block.gltf',{'collider':{}})
        player=entity('Player',[-6,1,2]if kind=='harvest-run'else[-6,1,0],(.4,.4,.4),(.1,.65,1),'Block.gltf',{'rigid_body':{'mode':'kinematic','lock_rotation':True},'collider':{'shape':'capsule','half_height':1.1,'radius':.8},'character':{'speed':4.5,'jump_speed':7.,'step_height':.12},'user_data':{'tags':['player']}})
        if kind=='harvest-run':
            solid('Courtyard',[0,-.25,0],[8,.25,5],(.5,.75,.7))
            for name,p,s in [('North wall',[0,.8,-5],[8,.8,.2]),('South wall',[0,.8,5],[8,.8,.2]),('West wall',[-8,.8,0],[.2,.8,5]),('East wall',[8,.8,0],[.2,.8,5]),('Inner wall',[-1,.6,-1],[3,.6,.35])]:solid(name,p,s,(.28,.4,.55))
            positions=[[-4,.35,2],[-2,.35,2],[0,.35,2],[2,.35,2],[4,.35,2]]
            entity('Hazard',[1,.5,-3],[.5,.5,.5],(.9,.12,.08),'Block.gltf',{'collider':{'sensor':True},'behavior':behavior('hazard.rhai'),'user_data':{'tags':['hazard']}})
            manager='maze_manager.rhai';exit_position=[6,.6,2];required=5;target=[0,0,0];distance=24
        else:
            for i,x in enumerate([-6,-3,0,3,6]):solid(f'Island {i}',[x,-.3,0],[1.15,.3,1.6],(.5,.55+.08*i,.8))
            positions=[[5.7,.35,0]];manager='platform_manager.rhai';exit_position=[6.7,.65,0];required=1;target=[0,0,0];distance=23
        for i,p in enumerate(positions):entity(f'Avocado {i+1}',p,[22]*3,model='Avocado.glb',components={'collider':{'half_extents':[.025]*3,'offset':[0,.02,0],'sensor':True},'behavior':behavior('collect.rhai',{'sound':assets['collect.wav']}),'user_data':{'tags':['collectible']}})
        entity('Finish beacon',exit_position,[.5,.8,.7],(.1,1,.4),'Block.gltf',{'collider':{'sensor':True},'behavior':behavior('exit.rhai',{'required':required}),'user_data':{'tags':['exit']}})
        entity('Game rules',[0,0,0],components={'behavior':behavior(manager)})
        entity('Sun',[0,0,0],components={'directional_light':{'direction':[-.5,.85,.4],'intensity':1.1,'color':[1,.95,.85]}})
        commands.extend([{'op':'set_camera','camera':{'target':target,'yaw_degrees':0 if kind=='harvest-run'else 0,'pitch_degrees':62 if kind=='harvest-run'else 35,'distance':distance,'fov_degrees':45}},{'op':'set_background','color':[.025,.045,.08]}]);apply(commands)
        client.tool('scene_save',guard)
        (output/'creation-transcript.json').write_text(json.dumps(client.transcript,ensure_ascii=False,indent=2),encoding='utf-8')
        (directory/'game-info.json').write_text(json.dumps({'name':kind,'player':player,'project_id':pid,'created_via':'public MCP tools from empty scene','engine_version':client.tool('engine_status')['version']},indent=2),encoding='utf-8')
        return {'project':str(project),'player':player,'project_id':pid}
    finally:client.close()
def main():
    p=argparse.ArgumentParser();p.add_argument('--exe',type=Path,default=ROOT/'target/release/torutgen-studio.exe');p.add_argument('--directory',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
    result={}
    for kind in ['harvest-run','island-relay']:result[kind]=create(a.exe.resolve(),a.directory.resolve()/kind,kind,a.output.resolve()/kind)
    print(json.dumps(result))
if __name__=='__main__':main()
