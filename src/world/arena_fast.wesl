import bevy_pbr::render::forward_io::VertexOutput;

struct ArenaFastUniform {
    // x: pattern_id, y: surface_role (0=Floor, 1=Wall, 2=Ceiling)
    // z: grid_scale (cells/m), w: line_width (fraction of cell)
    params: vec4<f32>,
    // x: half_width, y: half_depth, z: wall_height, w: ao_strength
    bounds_ao: vec4<f32>,
    base_color: vec4<f32>,
    secondary_color: vec4<f32>,
    accent_color: vec4<f32>,
    // x: full_bright (0/1), y: noise_intensity, z: sun_strength, w: ambient_strength
    lighting: vec4<f32>,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> arena: ArenaFastUniform;

@group(constants::MATERIAL_BIND_GROUP) @binding(1)
var arena_noise_tex: texture_2d<f32>;

@group(constants::MATERIAL_BIND_GROUP) @binding(2)
var arena_noise_sampler: sampler;

fn aa_grid(coord: vec2<f32>, fw: vec2<f32>, half_line: f32) -> f32 {
    let dist_to_edge = abs(fract(coord - 0.5) - 0.5);
    let edge_lo = max(vec2<f32>(half_line) - fw, vec2<f32>(0.0));
    let edge_hi = vec2<f32>(half_line) + fw;
    let edge_aa = vec2<f32>(1.0) - smoothstep(edge_lo, edge_hi, dist_to_edge);
    let raw = max(edge_aa.x, edge_aa.y);
    return raw * clamp(1.0 - max(fw.x, fw.y) * 1.4, 0.0, 1.0);
}

fn aa_checker(coord: vec2<f32>, fw: vec2<f32>) -> f32 {
    let w = max(fw, vec2<f32>(0.001)) + 2.0 * fw;
    let i = 2.0 * (abs(fract((coord - 0.5 * w) * 0.5) - 0.5) - abs(fract((coord + 0.5 * w) * 0.5) - 0.5)) / w;
    return clamp(0.5 - 0.5 * i.x * i.y, 0.0, 1.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let wp = in.world_position.xyz;
    let n = normalize(in.world_normal);
    let n_abs = abs(n);

    let use_xz = f32(n_abs.y >= n_abs.x && n_abs.y >= n_abs.z);
    let use_zy = f32(n_abs.x > n_abs.y && n_abs.x >= n_abs.z);
    let use_xy = max(0.0, 1.0 - use_xz - use_zy);
    let world_uv = wp.xz * use_xz + vec2<f32>(wp.z, wp.y) * use_zy + wp.xy * use_xy;

    let base_rgb = arena.base_color.rgb;
    let secondary_rgb = arena.secondary_color.rgb;
    let accent_rgb = arena.accent_color.rgb;
    let half_line = clamp(arena.params.w * 0.5, 0.005, 0.25);

    var albedo = base_rgb;

@if(PATTERN_GRID) {
    let grid_coord = world_uv * arena.params.z;
    let grid_fw = max(fwidth(grid_coord), vec2<f32>(1e-4, 1e-4));
    let major_coord = grid_coord * 0.25;
    let major_fw = max(grid_fw * 0.25, vec2<f32>(1e-4, 1e-4));
    let minor = aa_grid(grid_coord, grid_fw, half_line);
    let major = aa_grid(major_coord, major_fw, half_line * 0.55);
    albedo = mix(base_rgb, secondary_rgb, minor * 0.85);
    albedo = mix(albedo, accent_rgb, major * 0.36);
}

@if(PATTERN_CHECKER) {
    let grid_coord = world_uv * arena.params.z;
    let grid_fw = max(fwidth(grid_coord), vec2<f32>(1e-4, 1e-4));
    let chk = aa_checker(grid_coord, grid_fw);
    let tile_b = mix(base_rgb, secondary_rgb, 0.62);
    albedo = mix(base_rgb, tile_b, chk);
}

@if(PATTERN_CONCRETE) {
    let slab_coord = world_uv * (arena.params.z * 0.5);
    let slab_fw = max(fwidth(slab_coord), vec2<f32>(1e-4, 1e-4));
    let noise = textureSample(arena_noise_tex, arena_noise_sampler, world_uv * 0.28).r;
    let seam = aa_grid(slab_coord, slab_fw, half_line * 1.15);
    let tile_id = floor(slab_coord);
    let tile_hash = fract(sin(dot(tile_id, vec2<f32>(12.9898, 78.233))) * 43758.5453);
    let concrete = base_rgb * (1.0 + (tile_hash - 0.5) * 0.05 + (noise - 0.5) * 0.11 * arena.lighting.y);
    let mortar = mix(secondary_rgb, base_rgb * 0.68, 0.45);
    albedo = mix(concrete, mortar, seam * 0.80);
}

    // Analytical seam & corner contact AO (zero SSAO / shadow-map cost).
    let role = i32(arena.params.y + 0.5);
    let d_x = max(arena.bounds_ao.x - abs(wp.x), 0.0);
    let d_z = max(arena.bounds_ao.y - abs(wp.z), 0.0);
    var contact_ao = 1.0;
    if role == 0 {
        contact_ao = mix(0.68, 1.0, smoothstep(0.0, 1.15, min(d_x, d_z)));
    } else if role == 1 {
        let d_floor = max(wp.y, 0.0);
        let d_ceil = max(arena.bounds_ao.z - wp.y, 0.0);
        contact_ao = mix(0.64, 1.0, smoothstep(0.0, 0.95, d_floor))
            * mix(0.76, 1.0, smoothstep(0.0, 0.8, d_ceil))
            * mix(0.74, 1.0, smoothstep(0.0, 0.9, max(d_x, d_z)));
    } else {
        contact_ao = mix(0.72, 1.0, smoothstep(0.0, 1.1, min(d_x, d_z)));
    }
    var rgb = albedo * mix(1.0, contact_ao, clamp(arena.bounds_ao.w, 0.0, 1.0));

    // Lightweight half-Lambert directional + hemisphere lighting (~6 ALU ops).
    if arena.lighting.x < 0.5 {
        let sun_dir = normalize(vec3<f32>(0.42, 0.82, 0.39));
        let ndl = clamp(dot(n, sun_dir) * 0.5 + 0.5, 0.0, 1.0);
        let hemi = mix(0.76, 1.06, n.y * 0.5 + 0.5);
        rgb *= arena.lighting.w + arena.lighting.z * ndl * hemi;
    }

    return vec4<f32>(max(rgb, vec3<f32>(0.0)), 1.0);
}
