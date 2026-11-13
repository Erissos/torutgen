struct Camera {
    view_projection: mat4x4<f32>,
    eye: vec4<f32>,
    background: vec4<f32>,
    light_directions: array<vec4<f32>,8>,
    light_colors: array<vec4<f32>,8>,
    shadow_view_projection:mat4x4<f32>,shadow_parameters:vec4<f32>,
};
@group(0) @binding(0) var<uniform> camera: Camera;
struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
};
@vertex fn vs_main(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) color: vec4<f32>) -> VertexOut {
    var out: VertexOut;
    out.clip = camera.view_projection * vec4<f32>(position, 1.0);
    out.world = position;
    out.normal = normal;
    out.color = color;
    return out;
}
@fragment fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    var rgb = in.color.rgb;
    var diffuse = vec3<f32>(0.0);
    for (var index=0u; index<8u; index=index+1u) {
        if camera.light_colors[index].w>0.0 {
            diffuse += max(dot(normalize(in.normal),camera.light_directions[index].xyz),0.0)*camera.light_colors[index].rgb*camera.light_colors[index].w;
        }
    }
    if in.color.a < 0.5 {
        let coordinate = in.world.xz;
        let grid = abs(fract(coordinate - 0.5) - 0.5) / max(fwidth(coordinate), vec2<f32>(0.0001));
        let line = 1.0 - min(min(grid.x, grid.y), 1.0);
        rgb = mix(vec3<f32>(0.022, 0.032, 0.048), vec3<f32>(0.075, 0.12, 0.16), line * 0.65);
        if abs(in.world.x) < 0.015 { rgb = vec3<f32>(0.09, 0.24, 0.30); }
        if abs(in.world.z) < 0.015 { rgb = vec3<f32>(0.30, 0.09, 0.07); }
    } else {
        rgb *= vec3<f32>(0.30) + diffuse * 0.70;
        let view = normalize(camera.eye.xyz - in.world);
        let rim = pow(1.0 - max(dot(normalize(in.normal), view), 0.0), 3.0);
        rgb += vec3<f32>(0.08, 0.12, 0.16) * rim;
    }
    let fog = 1.0 - exp(-distance(camera.eye.xyz, in.world) * 0.014);
    return vec4<f32>(mix(rgb, camera.background.rgb, fog), 1.0);
}
