import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

struct EntityFastUniform {
    base_color: vec4<f32>,
    emissive: vec4<f32>,
    // x: lit (0/1), y: sun_strength, z: ambient_strength, w: rim_strength
    lighting: vec4<f32>,
    // xyz: normalized directional key light vector
    light_dir: vec4<f32>,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> entity_mat: EntityFastUniform;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var albedo = entity_mat.base_color.rgb;
@if(VERTEX_COLORS) {
    albedo *= in.color.rgb;
}

    if entity_mat.lighting.x < 0.5 {
        return vec4<f32>(max(albedo + entity_mat.emissive.rgb, vec3<f32>(0.0)), 1.0);
    }

    let n = normalize(in.world_normal);
    let l = normalize(entity_mat.light_dir.xyz);
    let v = normalize(view.world_position - in.world_position.xyz);

    let ndl = clamp(dot(n, l) * 0.5 + 0.5, 0.0, 1.0);
    let hemi = mix(0.78, 1.08, n.y * 0.5 + 0.5);
    let rim = pow(clamp(1.0 - max(dot(n, v), 0.0), 0.0, 1.0), 3.0) * entity_mat.lighting.w;

    let lit_rgb = albedo * (entity_mat.lighting.z + entity_mat.lighting.y * ndl * hemi)
        + albedo * rim
        + entity_mat.emissive.rgb;
    return vec4<f32>(max(lit_rgb, vec3<f32>(0.0)), 1.0);
}
