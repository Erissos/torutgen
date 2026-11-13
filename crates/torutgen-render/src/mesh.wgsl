struct Camera {
    view_projection: mat4x4<f32>, eye: vec4<f32>, background: vec4<f32>,
    light_directions: array<vec4<f32>,8>, light_colors: array<vec4<f32>,8>,
    shadow_view_projection:mat4x4<f32>,shadow_parameters:vec4<f32>,
};
struct Material { base_color: vec4<f32>, pbr: vec4<f32>, emissive: vec4<f32> };
@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var shadow_map:texture_depth_2d;
@group(0) @binding(2) var shadow_sampler:sampler_comparison;
@group(1) @binding(0) var<uniform> material: Material;
@group(1) @binding(1) var base_texture: texture_2d<f32>;
@group(1) @binding(2) var normal_texture: texture_2d<f32>;
@group(1) @binding(3) var mr_texture: texture_2d<f32>;
@group(1) @binding(4) var emissive_texture: texture_2d<f32>;
@group(1) @binding(5) var material_sampler: sampler;
struct Out {
    @builtin(position) clip: vec4<f32>, @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>,
    @location(3) tint: vec4<f32>, @location(4) parameters: vec4<f32>,
    @location(5) shadow:vec4<f32>,
};
@vertex fn vs_main(
    @location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>,
    @location(3) m0: vec4<f32>, @location(4) m1: vec4<f32>, @location(5) m2: vec4<f32>, @location(6) m3: vec4<f32>,
    @location(7) n0: vec4<f32>, @location(8) n1: vec4<f32>, @location(9) n2: vec4<f32>,
    @location(10) tint: vec4<f32>, @location(11) parameters: vec4<f32>
) -> Out {
    var out: Out;
    out.world = (mat4x4<f32>(m0,m1,m2,m3)*vec4<f32>(position,1.0)).xyz;
    out.clip = camera.view_projection*vec4<f32>(out.world,1.0);
    out.shadow=camera.shadow_view_projection*vec4<f32>(out.world,1.0);
    out.normal = normalize(mat3x3<f32>(n0.xyz,n1.xyz,n2.xyz)*normal);
    out.uv=uv; out.tint=tint; out.parameters=parameters; return out;
}
@fragment fn fs_shadow(in:Out){let alpha=textureSample(base_texture,material_sampler,in.uv).a*material.base_color.a;if material.pbr.z>=0.0 && alpha<material.pbr.z{discard;}}
fn shadow_visibility(position:vec4<f32>,nl:f32)->f32{
    let p=position.xyz/position.w;let uv=p.xy*vec2<f32>(0.5,-0.5)+vec2<f32>(0.5);
    if any(uv<vec2<f32>(0.0))||any(uv>vec2<f32>(1.0))||p.z<0.0||p.z>1.0{return 1.0;}
    let bias=camera.shadow_parameters.y*(1.0+2.0*(1.0-nl));var visibility=0.0;
    for(var x=-1;x<=1;x=x+1){for(var y=-1;y<=1;y=y+1){visibility+=textureSampleCompareLevel(shadow_map,shadow_sampler,uv+vec2<f32>(f32(x),f32(y))*camera.shadow_parameters.x,p.z-bias);}}
    return visibility/9.0;
}
fn fresnel(cosine:f32,f0:vec3<f32>)->vec3<f32>{return f0+(vec3<f32>(1.0)-f0)*pow(1.0-cosine,5.0);}
fn aces(x:vec3<f32>)->vec3<f32>{return clamp((x*(2.51*x+vec3<f32>(0.03)))/(x*(2.43*x+vec3<f32>(0.59))+vec3<f32>(0.14)),vec3<f32>(0.0),vec3<f32>(1.0));}
@fragment fn fs_main(in:Out,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
    let base=textureSample(base_texture,material_sampler,in.uv)*material.base_color*in.tint;
    let mr=textureSample(mr_texture,material_sampler,in.uv);
    let normal_sample=textureSample(normal_texture,material_sampler,in.uv).xyz*2.0-vec3<f32>(1.0);
    let emissive=textureSample(emissive_texture,material_sampler,in.uv).rgb*material.emissive.rgb;
    let dp1=dpdx(in.world); let dp2=dpdy(in.world); let duv1=dpdx(in.uv); let duv2=dpdy(in.uv);
    if material.pbr.z>=0.0 && base.a<material.pbr.z {discard;}
    var n=normalize(in.normal)*select(-1.0,1.0,front);
    let tangent=dp1*duv2.y-dp2*duv1.y;
    let bitangent=-dp1*duv2.x+dp2*duv1.x;
    let determinant=duv1.x*duv2.y-duv1.y*duv2.x;
    if abs(determinant)>0.000001 && dot(tangent,tangent)>0.000001 {
        let t=normalize(tangent)*sign(determinant); let b=normalize(bitangent)*sign(determinant);
        n=normalize(mat3x3<f32>(t,b,n)*vec3<f32>(normal_sample.xy*material.pbr.w,normal_sample.z));
    }
    let metallic=clamp(select(material.pbr.x,in.parameters.x,in.parameters.x>=0.0)*mr.b,0.0,1.0);
    let roughness=clamp(select(material.pbr.y,in.parameters.y,in.parameters.y>=0.0)*mr.g,0.045,1.0);
    let f0=mix(vec3<f32>(0.04),base.rgb,metallic);
    let v=normalize(camera.eye.xyz-in.world); let nv=max(dot(n,v),0.0001);
    var radiance=vec3<f32>(0.0);
    for(var i=0u;i<8u;i=i+1u){
        let l=camera.light_directions[i].xyz; let nl=max(dot(n,l),0.0);
        if camera.light_colors[i].w>0.0 && nl>0.0 {
            let h=normalize(v+l); let nh=max(dot(n,h),0.0); let vh=max(dot(v,h),0.0);
            let a=roughness*roughness; let a2=a*a; let d=nh*nh*(a2-1.0)+1.0;
            let distribution=a2/max(3.14159265*d*d,0.0001);
            let k=(roughness+1.0)*(roughness+1.0)/8.0;
            let geometry=(nv/(nv*(1.0-k)+k))*(nl/(nl*(1.0-k)+k));
            let f=fresnel(vh,f0);
            let specular=distribution*geometry*f/max(4.0*nv*nl,0.0001);
            let diffuse=(vec3<f32>(1.0)-f)*(1.0-metallic)*base.rgb/3.14159265;
            let visibility=select(1.0,shadow_visibility(in.shadow,nl),i==0u);
            radiance+=(diffuse+specular)*camera.light_colors[i].rgb*camera.light_colors[i].w*nl*3.0*visibility;
        }
    }
    let ambient=base.rgb*(0.09+0.10*max(n.y,0.0))*(1.0-metallic)+f0*0.035;
    let rgb=aces(radiance+ambient+emissive);
    let fog=1.0-exp(-distance(camera.eye.xyz,in.world)*0.006);
    return vec4<f32>(mix(rgb,camera.background.rgb,fog),1.0);
}
