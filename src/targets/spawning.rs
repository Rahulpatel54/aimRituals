use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::camera::viewmodel::ViewmodelMaterial;
use crate::core::performance::{LightingQuality, PerformanceSettings, TargetMeshQuality};
use crate::targets::components::{
    ActiveTrainingClock, MovementPattern, MovementState, TargetActive, TargetAssets, TargetData,
    TargetEntityPool, TargetRng, TargetSpec,
};
use crate::targets::events::TargetSpawnedEvent;
use crate::targets::movement::orthonormal_basis_for;
use crate::world::arena::SpawnZone;
use crate::world::entity_fast::EntityFastMaterial;

fn clamp_origin_for_pattern(pos: Vec3, spec: &TargetSpec, zone: SpawnZone) -> Vec3 {
    let MovementPattern::Circular { normal, radius, .. } = spec.pattern else {
        return pos;
    };
    let (inset_min, inset_max) = zone.inset(spec.radius.clamp(0.08, 2.5));
    let (right, up) = orthonormal_basis_for(normal);
    let r = radius.max(0.0);
    let ext = Vec3::new(
        (right.x * right.x + up.x * up.x).sqrt() * r,
        (right.y * right.y + up.y * up.y).sqrt() * r,
        (right.z * right.z + up.z * up.z).sqrt() * r,
    );
    let clamp_axis = |v: f32, lo: f32, hi: f32, span: f32| {
        let lo_i = lo + span;
        let hi_i = hi - span;
        if lo_i <= hi_i {
            v.clamp(lo_i, hi_i)
        } else {
            (lo + hi) * 0.5
        }
    };
    Vec3::new(
        clamp_axis(pos.x, inset_min.x, inset_max.x, ext.x),
        clamp_axis(pos.y, inset_min.y, inset_max.y, ext.y),
        clamp_axis(pos.z, inset_min.z, inset_max.z, ext.z),
    )
}

/// Reusable ECS system parameter encapsulating target spawning/pooling dependencies.
#[derive(SystemParam)]
pub struct TargetSpawner<'w, 's> {
    pub commands: Commands<'w, 's>,
    pub clock: Res<'w, ActiveTrainingClock>,
    pub zone: Res<'w, SpawnZone>,
    pub assets: Res<'w, TargetAssets>,
    pub rng: ResMut<'w, TargetRng>,
    pub pool: Option<ResMut<'w, TargetEntityPool>>,
    pub spawn_events: MessageWriter<'w, TargetSpawnedEvent>,
}

impl TargetSpawner<'_, '_> {
    /// Spawns or reuses a pooled target using `spec`.
    pub fn spawn(&mut self, spec: TargetSpec) -> Entity {
        self.spawn_with(spec, ())
    }

    /// Spawns or reuses a pooled target with an extra mode-specific component bundle attached in one step.
    pub fn spawn_with<E: Bundle>(&mut self, mut spec: TargetSpec, extra: E) -> Entity {
        spec.position = clamp_origin_for_pattern(spec.position, &spec, *self.zone);
        spawn_target_with(
            &mut self.commands,
            self.pool.as_deref_mut(),
            &self.assets,
            &mut self.rng,
            &mut self.spawn_events,
            self.clock.elapsed_secs,
            spec,
            extra,
        )
    }
}

/// Releases a target into [`TargetEntityPool`] in-place (preserving ECS archetype and GPU/render state) or despawns when unpooled.
#[inline]
pub fn release_or_despawn_target(
    commands: &mut Commands,
    pool: Option<&mut TargetEntityPool>,
    entity: Entity,
) {
    if let Some(pool) = pool {
        if pool.release(entity) {
            commands
                .entity(entity)
                .insert((TargetActive::INACTIVE, Visibility::Hidden));
        }
    } else {
        commands.entity(entity).despawn();
    }
}

fn build_unit_sphere_mesh(quality: TargetMeshQuality) -> Mesh {
    let mut mesh = Sphere::new(1.0)
        .mesh()
        .ico(quality.ico_subdivisions())
        .unwrap_or_else(|_| Mesh::from(Sphere::new(1.0)));
    mesh.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
    mesh
}

/// Initializes shared unit-sphere mesh and colorblind-safe materials once at startup.
pub fn init_target_assets(
    mut commands: Commands,
    perf: Option<Res<PerformanceSettings>>,
    arena: Option<Res<crate::world::arena::ArenaCustomization>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<EntityFastMaterial>>,
) {
    let quality = perf
        .as_ref()
        .map(|p| p.target_mesh_quality)
        .unwrap_or_default();
    let lighting = perf
        .as_ref()
        .map(|p| p.lighting_quality)
        .unwrap_or_default();
    let arena_cfg = arena.as_deref().copied().unwrap_or_default();
    let (primary_col, secondary_col) = arena_cfg.target_color.resolve_colors(arena_cfg.theme);
    let (primary_em, secondary_em) = arena_cfg
        .target_color
        .resolve_emissives(arena_cfg.theme, lighting);
    let entity_lighting = lighting.entity_lighting_params();
    let unit_sphere_mesh = meshes.add(build_unit_sphere_mesh(quality));

    let primary_material = materials.add(EntityFastMaterial::new(
        primary_col,
        primary_em,
        entity_lighting,
    ));

    let secondary_material = materials.add(EntityFastMaterial::new(
        secondary_col,
        secondary_em,
        entity_lighting,
    ));

    commands.insert_resource(TargetAssets {
        unit_sphere_mesh,
        primary_material,
        secondary_material,
    });
}

/// Live-updates shared target mesh detail, target colors, and analytical lighting tier when settings change.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn sync_performance_render_settings(
    perf: Res<PerformanceSettings>,
    arena: Option<Res<crate::world::arena::ArenaCustomization>>,
    assets: Option<Res<TargetAssets>>,
    vm_mat: Option<Res<ViewmodelMaterial>>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<EntityFastMaterial>>>,
    mut applied: Local<
        Option<(
            TargetMeshQuality,
            LightingQuality,
            crate::world::arena::TargetColorPreset,
            crate::world::arena::ArenaThemePreset,
        )>,
    >,
) {
    let arena_cfg = arena.as_deref().copied().unwrap_or_default();
    let next = (
        perf.target_mesh_quality,
        perf.lighting_quality,
        arena_cfg.target_color,
        arena_cfg.theme,
    );
    let prev = *applied;
    if prev == Some(next) {
        return;
    }
    *applied = Some(next);

    let mesh_changed = prev.is_some_and(|(q, _, _, _)| q != next.0);
    if mesh_changed
        && let (Some(assets), Some(meshes)) = (assets.as_ref(), meshes.as_deref_mut())
        && let Some(mut slot) = meshes.get_mut(&assets.unit_sphere_mesh)
    {
        *slot = build_unit_sphere_mesh(next.0);
    }

    let appearance_changed =
        prev.is_none_or(|(_, l, tc, th)| l != next.1 || tc != next.2 || th != next.3);
    if appearance_changed {
        let lighting = next.1;
        let entity_lighting = lighting.entity_lighting_params();
        let (primary_col, secondary_col) = next.2.resolve_colors(next.3);
        let (primary_em, secondary_em) = next.2.resolve_emissives(next.3, lighting);
        let p_lin = primary_col.to_linear().to_vec4();
        let s_lin = secondary_col.to_linear().to_vec4();
        if let Some(materials) = materials.as_deref_mut() {
            if let Some(assets) = assets.as_ref() {
                if let Some(mut m) = materials.get_mut(&assets.primary_material) {
                    let e = primary_em.to_vec4();
                    m.uniform.base_color = Vec4::new(p_lin.x, p_lin.y, p_lin.z, 1.0);
                    m.uniform.emissive = Vec4::new(e.x, e.y, e.z, 0.0);
                    m.uniform.lighting = entity_lighting;
                }
                if let Some(mut m) = materials.get_mut(&assets.secondary_material) {
                    let e = secondary_em.to_vec4();
                    m.uniform.base_color = Vec4::new(s_lin.x, s_lin.y, s_lin.z, 1.0);
                    m.uniform.emissive = Vec4::new(e.x, e.y, e.z, 0.0);
                    m.uniform.lighting = entity_lighting;
                }
            }
            if let Some(vm) = vm_mat.as_ref()
                && let Some(mut m) = materials.get_mut(&vm.0)
            {
                m.uniform.lighting = entity_lighting;
            }
        }
    }
}

/// Builds a valid random position inside `zone` inset by `radius`, avoiding `existing` centers.
pub fn random_point_in_zone(
    zone: SpawnZone,
    radius: f32,
    existing: &[Vec3],
    min_separation: f32,
    rng: &mut TargetRng,
) -> Vec3 {
    let (inset_min, inset_max) = zone.inset(radius);

    let min_sep_sq = min_separation * min_separation;
    let mut best_candidate = zone.center();
    let mut best_clearance_sq = -1.0_f32;

    for _ in 0..16 {
        let candidate = Vec3::new(
            rng.range_f32(inset_min.x, inset_max.x),
            rng.range_f32(inset_min.y, inset_max.y),
            rng.range_f32(inset_min.z, inset_max.z),
        );

        let nearest_sq = existing
            .iter()
            .map(|p| p.distance_squared(candidate))
            .fold(f32::MAX, f32::min);

        if existing.is_empty() || nearest_sq >= min_sep_sq {
            return candidate;
        }
        if nearest_sq > best_clearance_sq {
            best_clearance_sq = nearest_sq;
            best_candidate = candidate;
        }
    }

    best_candidate
}

/// Spawns one active target entity using shared GPU assets and emits [`TargetSpawnedEvent`].
pub fn spawn_target(
    commands: &mut Commands,
    assets: &TargetAssets,
    rng: &mut TargetRng,
    spawn_events: &mut MessageWriter<TargetSpawnedEvent>,
    now_secs: f64,
    spec: TargetSpec,
) -> Entity {
    spawn_target_with(
        commands,
        None,
        assets,
        rng,
        spawn_events,
        now_secs,
        spec,
        (),
    )
}

/// Spawns or reuses a pooled target with an extra mode-specific bundle attached cleanly on spawn.
#[allow(clippy::too_many_arguments)]
pub fn spawn_target_with<E: Bundle>(
    commands: &mut Commands,
    pool: Option<&mut TargetEntityPool>,
    assets: &TargetAssets,
    rng: &mut TargetRng,
    spawn_events: &mut MessageWriter<TargetSpawnedEvent>,
    now_secs: f64,
    spec: TargetSpec,
    extra: E,
) -> Entity {
    let radius = spec.radius.clamp(0.08, 2.5);
    let seed = rng.next_u64();
    let needs_random_dir = matches!(
        spec.pattern,
        MovementPattern::RandomDirection { .. } | MovementPattern::SmoothRandom { .. }
    );
    let initial_dir = if needs_random_dir {
        rng.random_unit_vec3()
    } else {
        Vec3::X
    };
    let target_dir = if matches!(spec.pattern, MovementPattern::SmoothRandom { .. }) {
        rng.random_unit_vec3()
    } else {
        initial_dir
    };
    let velocity = match spec.pattern {
        MovementPattern::Linear { velocity } => velocity,
        MovementPattern::RandomDirection { speed, .. }
        | MovementPattern::SmoothRandom { speed, .. } => initial_dir * speed,
        MovementPattern::ReactiveStrafe {
            speed,
            vertical_bob,
            ..
        } => {
            let sign_x = if (seed & 1) == 0 { 1.0 } else { -1.0 };
            let sign_y = if (seed & 2) == 0 { 1.0 } else { -1.0 };
            Vec3::new(sign_x * speed, sign_y * vertical_bob * speed * 0.45, 0.0)
        }
        _ => Vec3::ZERO,
    };

    let (basis_right, basis_up) = match spec.pattern {
        MovementPattern::SineWave { axis, .. } => (axis.normalize_or(Vec3::X), Vec3::Y),
        MovementPattern::Circular { normal, .. } => orthonormal_basis_for(normal),
        _ => (Vec3::X, Vec3::Y),
    };

    let movement_state = MovementState {
        elapsed: 0.0,
        velocity,
        current_dir: initial_dir,
        target_dir,
        basis_right,
        basis_up,
        dir_timer: 0.0,
        rng_state: if seed == 0 {
            0xCAFE_BABE_1234_5678
        } else {
            seed
        },
    };

    let material = if spec.alternate_color {
        assets.secondary_material.clone()
    } else {
        assets.primary_material.clone()
    };
    let data = TargetData {
        radius,
        spawn_origin: spec.position,
        lifetime: spec.lifetime,
        pattern: spec.pattern,
        despawn_on_hit: spec.despawn_on_hit,
        spawned_at_secs: now_secs,
    };
    let transform = Transform::from_translation(spec.position).with_scale(Vec3::splat(radius));

    let entity = if let Some(pooled) = pool.and_then(|p| p.pop()) {
        commands.entity(pooled).insert((
            MeshMaterial3d(material),
            transform,
            Visibility::Inherited,
            data,
            TargetActive::ACTIVE,
            movement_state,
            extra,
        ));
        pooled
    } else {
        commands
            .spawn((
                Mesh3d(assets.unit_sphere_mesh.clone()),
                MeshMaterial3d(material),
                transform,
                Visibility::Inherited,
                data,
                TargetActive::ACTIVE,
                movement_state,
                extra,
            ))
            .id()
    };

    spawn_events.write(TargetSpawnedEvent {
        entity,
        position: spec.position,
        radius,
        pattern: spec.pattern,
    });

    entity
}
