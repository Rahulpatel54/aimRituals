import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

struct SkyBackdropUniform {
    zenith_color: vec4<f32>,
    horizon_color: vec4<f32>,
    // rgb: subtle horizon band glow, a: glow strength
    accent_color: vec4<f32>,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> sky: SkyBackdropUniform;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.world_position.xyz - view.world_position);
    let grad = smoothstep(-0.08, 0.56, dir.y);
    var rgb = mix(sky.horizon_color.rgb, sky.zenith_color.rgb, grad);
    let horizon_band = exp(-abs(dir.y) * 9.0) * sky.accent_color.a;
    rgb += sky.accent_color.rgb * horizon_band;
    return vec4<f32>(max(rgb, vec3<f32>(0.0)), 1.0);
}
