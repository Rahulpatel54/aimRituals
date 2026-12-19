use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, SQRT_2, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;

use crate::app::states::AppState;
use crate::camera::PlayerCamera;
use crate::core::performance::PerformanceSettings;
use crate::targets::events::ShotFiredEvent;
use crate::world::entity_fast::EntityFastMaterial;

/// Configurable first-person 3D silenced-pistol viewmodel settings (Phase 7 UI toggles).
#[derive(Resource, Debug, Clone, Copy)]
pub struct ViewmodelConfig {
    pub visible: bool,
    pub left_handed: bool,
}

impl Default for ViewmodelConfig {
    fn default() -> Self {
        Self {
            visible: true,
            left_handed: false,
        }
    }
}

/// Damped spring-free recoil state for smooth 3D kick & recovery without frame-rate dependence.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct ViewmodelRecoilState {
    pub kick: f32,
    pub slide_kick: f32,
    dirty_rest: bool,
}

impl ViewmodelRecoilState {
    #[inline]
    pub fn is_active(&self) -> bool {
        self.kick != 0.0 || self.slide_kick != 0.0 || self.dirty_rest
    }

    /// Applies a crisp single-shot recoil impulse.
    pub fn trigger_shot(&mut self) {
        self.kick = (self.kick * 0.35 + 1.0).clamp(0.0, 1.35);
        self.slide_kick = 1.0;
        self.dirty_rest = true;
    }

    /// Advances exponential recoil decay; returns `true` if transforms need updating this frame.
    pub fn step(&mut self, dt: f32) -> bool {
        if dt <= 0.0 {
            return false;
        }
        if self.kick == 0.0 && self.slide_kick == 0.0 && !self.dirty_rest {
            return false;
        }

        self.kick *= (-18.0 * dt).exp();
        self.slide_kick *= (-28.0 * dt).exp();

        if self.kick < 0.002 {
            self.kick = 0.0;
        }
        if self.slide_kick < 0.002 {
            self.slide_kick = 0.0;
        }
        if self.kick == 0.0 && self.slide_kick == 0.0 {
            self.dirty_rest = false;
        }
        true
    }
}

#[derive(Component)]
struct ViewmodelRig {
    rest: Transform,
}

#[derive(Component)]
struct ViewmodelSlide {
    rest: Transform,
}

/// Shared material handle for the first-person arm & silenced pistol rig.
#[derive(Resource, Debug, Clone)]
pub struct ViewmodelMaterial(pub Handle<EntityFastMaterial>);

#[derive(Resource)]
struct ViewmodelMeshSet {
    right_static: Handle<Mesh>,
    left_static: Handle<Mesh>,
    right_slide: Handle<Mesh>,
    left_slide: Handle<Mesh>,
}

/// Plugin rendering the 2-draw-call (~314 tris) low-poly 3D two-handed arm + silenced pistol.
pub struct ViewmodelPlugin;

impl Plugin for ViewmodelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ViewmodelConfig>()
            .init_resource::<ViewmodelRecoilState>()
            .add_systems(PostStartup, attach_viewmodel_to_camera)
            .add_systems(OnEnter(AppState::Training), sync_viewmodel_state)
            .add_systems(OnExit(AppState::Training), hide_viewmodel)
            .add_systems(
                Update,
                (
                    sync_viewmodel_state
                        .run_if(resource_changed::<ViewmodelConfig>)
                        .before(update_viewmodel_recoil),
                    update_viewmodel_recoil.after(crate::targets::hit_detection::handle_fire_input),
                )
                    .run_if(in_state(AppState::Training)),
            );
    }
}

fn rig_rest_transform(left_handed: bool) -> Transform {
    let sign = if left_handed { -1.0 } else { 1.0 };
    Transform::from_xyz(0.18 * sign, -0.18, -0.35).with_rotation(Quat::from_euler(
        EulerRot::YXZ,
        0.11 * sign,
        0.04,
        -0.03 * sign,
    ))
}

/// Mirrors vertex X positions & normals while flipping triangle winding so backface culling stays valid.
pub fn mirror_mesh_x(mut mesh: Mesh) -> Mesh {
    if let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for pos in positions {
            pos[0] = -pos[0];
        }
    }
    if let Some(VertexAttributeValues::Float32x3(normals)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
    {
        for norm in normals {
            norm[0] = -norm[0];
        }
    }
    if let Some(indices) = mesh.indices_mut() {
        match indices {
            Indices::U32(vec) => {
                for tri in vec.as_chunks_mut::<3>().0 {
                    tri.swap(1, 2);
                }
            }
            Indices::U16(vec) => {
                for tri in vec.as_chunks_mut::<3>().0 {
                    tri.swap(1, 2);
                }
            }
        }
    }
    mesh
}

fn attach_viewmodel_to_camera(
    mut commands: Commands,
    cfg: Res<ViewmodelConfig>,
    perf: Option<Res<PerformanceSettings>>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<EntityFastMaterial>>>,
    cam_q: Query<Entity, With<PlayerCamera>>,
) {
    let (Some(meshes), Some(materials)) = (meshes.as_deref_mut(), materials.as_deref_mut()) else {
        return;
    };
    let Ok(cam_entity) = cam_q.single() else {
        return;
    };

    let rig_rest = rig_rest_transform(cfg.left_handed);
    let slide_rest = Transform::from_xyz(0.0, 0.083, -0.025);
    let lighting = perf
        .as_ref()
        .map(|p| p.lighting_quality)
        .unwrap_or_default();

    let material = materials.add(EntityFastMaterial::new(
        Color::WHITE,
        LinearRgba::BLACK,
        lighting.entity_lighting_params(),
    ));
    commands.insert_resource(ViewmodelMaterial(material.clone()));

    let mut right_static_mesh = build_static_gun_and_hands();
    let mut left_static_mesh = mirror_mesh_x(right_static_mesh.clone());
    let mut right_slide_mesh = build_reciprocating_slide();
    let mut left_slide_mesh = mirror_mesh_x(right_slide_mesh.clone());

    right_static_mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
    left_static_mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
    right_slide_mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
    left_slide_mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;

    let right_static = meshes.add(right_static_mesh);
    let left_static = meshes.add(left_static_mesh);
    let right_slide = meshes.add(right_slide_mesh);
    let left_slide = meshes.add(left_slide_mesh);

    let initial_static = if cfg.left_handed {
        left_static.clone()
    } else {
        right_static.clone()
    };
    let initial_slide = if cfg.left_handed {
        left_slide.clone()
    } else {
        right_slide.clone()
    };

    commands.insert_resource(ViewmodelMeshSet {
        right_static,
        left_static,
        right_slide,
        left_slide,
    });

    commands.entity(cam_entity).with_children(|cam| {
        cam.spawn((
            ViewmodelRig { rest: rig_rest },
            rig_rest,
            Mesh3d(initial_static),
            MeshMaterial3d(material.clone()),
            NotShadowCaster,
            Visibility::Hidden,
        ))
        .with_children(|rig| {
            rig.spawn((
                ViewmodelSlide { rest: slide_rest },
                slide_rest,
                Mesh3d(initial_slide),
                MeshMaterial3d(material),
                NotShadowCaster,
            ));
        });
    });

    tracing::info!("Attached 3D two-handed low-poly pistol viewmodel (2 draw calls)");
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_viewmodel_state(
    cfg: Res<ViewmodelConfig>,
    mesh_set: Option<Res<ViewmodelMeshSet>>,
    mut rig_q: Query<
        (
            &mut ViewmodelRig,
            &mut Transform,
            &mut Mesh3d,
            &mut Visibility,
        ),
        Without<ViewmodelSlide>,
    >,
    mut slide_q: Query<&mut Mesh3d, (With<ViewmodelSlide>, Without<ViewmodelRig>)>,
) {
    let target_vis = if cfg.visible {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    let next_rest = rig_rest_transform(cfg.left_handed);

    for (mut rig, mut tf, mut mesh, mut vis) in &mut rig_q {
        *vis = target_vis;
        rig.rest = next_rest;
        *tf = next_rest;
        if let Some(set) = &mesh_set {
            mesh.0 = if cfg.left_handed {
                set.left_static.clone()
            } else {
                set.right_static.clone()
            };
        }
    }
    if let Some(set) = &mesh_set {
        for mut mesh in &mut slide_q {
            mesh.0 = if cfg.left_handed {
                set.left_slide.clone()
            } else {
                set.right_slide.clone()
            };
        }
    }
}

type ViewmodelRigQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static ViewmodelRig,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    Without<ViewmodelSlide>,
>;

fn hide_viewmodel(
    mut rig_q: ViewmodelRigQuery,
    mut slide_tf_q: Query<(&ViewmodelSlide, &mut Transform), Without<ViewmodelRig>>,
    mut recoil: ResMut<ViewmodelRecoilState>,
) {
    for (rig, mut tf, mut vis) in &mut rig_q {
        if *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
        *tf = rig.rest;
    }
    for (slide, mut tf) in &mut slide_tf_q {
        *tf = slide.rest;
    }
    if recoil.is_active() {
        *recoil = ViewmodelRecoilState::default();
    }
}

fn update_viewmodel_recoil(
    time: Res<Time>,
    cfg: Res<ViewmodelConfig>,
    mut shot_events: MessageReader<ShotFiredEvent>,
    mut recoil: ResMut<ViewmodelRecoilState>,
    mut rig_q: Query<(&ViewmodelRig, &mut Transform), Without<ViewmodelSlide>>,
    mut slide_q: Query<(&ViewmodelSlide, &mut Transform), Without<ViewmodelRig>>,
) {
    if !cfg.visible {
        shot_events.clear();
        if recoil.is_active() {
            *recoil = ViewmodelRecoilState::default();
        }
        return;
    }

    let mut fired = false;
    for _ in shot_events.read() {
        fired = true;
    }
    if fired {
        recoil.trigger_shot();
    }

    if !recoil.is_active() || !recoil.step(time.delta_secs()) {
        return;
    }

    let kick = recoil.kick;
    let slide_kick = recoil.slide_kick;
    let hand = if cfg.left_handed { -1.0 } else { 1.0 };

    for (rig, mut tf) in &mut rig_q {
        tf.translation =
            rig.rest.translation + Vec3::new(0.004 * hand * kick, 0.011 * kick, 0.036 * kick);
        tf.rotation = rig.rest.rotation
            * Quat::from_rotation_x(0.085 * kick)
            * Quat::from_rotation_z(-0.025 * hand * kick);
    }

    for (slide, mut tf) in &mut slide_q {
        tf.translation = slide.rest.translation + Vec3::new(0.0, 0.0, 0.036 * slide_kick);
    }
}

struct LimbSpec {
    sides: u32,
    start: Vec3,
    end: Vec3,
    bot_r: Vec2,
    top_r: Vec2,
    caps: (bool, bool),
    color: Color,
}

#[inline]
fn aligned_z_rot() -> Quat {
    Quat::from_rotation_x(FRAC_PI_2)
}

fn colored_part(mesh: Mesh, transform: Transform, srgb_color: Color) -> Mesh {
    let vcount = mesh.count_vertices();
    let linear_rgba = srgb_color.to_linear().to_f32_array();
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![linear_rgba; vcount])
        .transformed_by(transform)
}

fn merge_colored_parts(parts: Vec<(Mesh, Transform, Color)>) -> Mesh {
    let mut iter = parts.into_iter();
    let Some((first_mesh, first_tf, first_color)) = iter.next() else {
        return Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
    };

    let mut combined = colored_part(first_mesh, first_tf, first_color);
    for (mesh, tf, color) in iter {
        let part = colored_part(mesh, tf, color);
        if let Err(err) = combined.merge(&part) {
            tracing::error!(?err, "Failed to merge viewmodel primitive");
        }
    }
    combined
}

/// Builds the merged static two-handed gloved grip, forearms, receiver, and 10-sided suppressor.
pub fn build_static_gun_and_hands() -> Mesh {
    let sleeve_dark = Color::srgb_u8(0x14, 0x12, 0x1D);
    let glove_dark = Color::srgb_u8(0x1B, 0x19, 0x26);
    let skin_warm = Color::srgb_u8(0xD6, 0xB7, 0xA4);
    let skin_shadow = Color::srgb_u8(0xC9, 0xA8, 0x94);
    let suppressor_dark = Color::srgb_u8(0x19, 0x16, 0x24);
    let collar_charcoal = Color::srgb_u8(0x2D, 0x28, 0x3E);
    let collar_violet = Color::srgb_u8(0x6D, 0x28, 0xD9);
    let receiver_obsidian = Color::srgb_u8(0x15, 0x12, 0x1F);
    let rail_slate = Color::srgb_u8(0x22, 0x1D, 0x32);
    let guard_dark = Color::srgb_u8(0x13, 0x10, 0x1C);
    let grip_matte = Color::srgb_u8(0x14, 0x12, 0x1E);

    let mut parts: Vec<(Mesh, Transform, Color)> = Vec::with_capacity(20);

    // 10-sided low-poly cylindrical suppressor + charcoal/violet collar ring along -Z.
    parts.push((
        Cylinder::new(0.0155, 0.135).mesh().resolution(10).into(),
        Transform::from_xyz(0.0, 0.083, -0.186).with_rotation(aligned_z_rot()),
        suppressor_dark,
    ));
    parts.push((
        Cylinder::new(0.0170, 0.014)
            .mesh()
            .resolution(10)
            .without_caps()
            .into(),
        Transform::from_xyz(0.0, 0.083, -0.118).with_rotation(aligned_z_rot()),
        collar_charcoal,
    ));
    parts.push((
        Cylinder::new(0.0174, 0.0040)
            .mesh()
            .resolution(10)
            .without_caps()
            .into(),
        Transform::from_xyz(0.0, 0.083, -0.117).with_rotation(aligned_z_rot()),
        collar_violet,
    ));

    // Matte obsidian lower receiver + Picatinny under-rail + trigger guard + curved trigger + grip.
    parts.push((
        tapered_box(
            Vec2::new(0.0122, 0.0080),
            Vec2::new(0.0122, 0.0080),
            0.160,
            (false, true),
        ),
        limb_transform(
            Vec3::new(0.0, 0.067, 0.051),
            Vec3::new(0.0, 0.067, -0.109),
            Vec3::Y,
        ),
        receiver_obsidian,
    ));
    parts.push((
        tapered_box(
            Vec2::new(0.0102, 0.0036),
            Vec2::new(0.0094, 0.0034),
            0.071,
            (false, true),
        ),
        limb_transform(
            Vec3::new(0.0, 0.0555, -0.036),
            Vec3::new(0.0, 0.0555, -0.107),
            Vec3::Y,
        ),
        rail_slate,
    ));
    parts.push((
        tapered_box(
            Vec2::new(0.0042, 0.0030),
            Vec2::new(0.0042, 0.0030),
            0.052,
            (false, true),
        ),
        limb_transform(
            Vec3::new(0.0, 0.037, 0.015),
            Vec3::new(0.0, 0.037, -0.037),
            Vec3::Y,
        ),
        guard_dark,
    ));
    parts.push((
        tapered_box(
            Vec2::new(0.0042, 0.0028),
            Vec2::new(0.0042, 0.0028),
            0.024,
            (false, false),
        ),
        limb_transform(
            Vec3::new(0.0, 0.037, -0.035),
            Vec3::new(0.0, 0.060, -0.040),
            Vec3::Z,
        ),
        guard_dark,
    ));
    parts.push((
        Tetrahedron {
            vertices: [
                Vec3::new(-0.0020, 0.060, -0.015),
                Vec3::new(0.0020, 0.060, -0.015),
                Vec3::new(0.0, 0.055, -0.005),
                Vec3::new(0.0, 0.043, -0.009),
            ],
        }
        .into(),
        Transform::IDENTITY,
        collar_charcoal,
    ));
    parts.push((
        tapered_box(
            Vec2::new(0.0140, 0.0200),
            Vec2::new(0.0125, 0.0180),
            0.082,
            (true, false),
        ),
        limb_transform(
            Vec3::new(0.0, -0.012, 0.055),
            Vec3::new(0.0, 0.066, 0.030),
            Vec3::Z,
        ),
        grip_matte,
    ));

    // Right firing forearm, wrist cutout, fingerless glove + Left support forearm & cupped glove.
    for spec in [
        LimbSpec {
            sides: 6,
            start: Vec3::new(0.092, -0.026, 0.205),
            end: Vec3::new(0.041, 0.019, 0.104),
            bot_r: Vec2::new(0.042, 0.034),
            top_r: Vec2::new(0.028, 0.023),
            caps: (false, false),
            color: sleeve_dark,
        },
        LimbSpec {
            sides: 6,
            start: Vec3::new(0.044, 0.017, 0.108),
            end: Vec3::new(0.028, 0.033, 0.075),
            bot_r: Vec2::new(0.024, 0.019),
            top_r: Vec2::new(0.023, 0.018),
            caps: (false, false),
            color: skin_warm,
        },
        LimbSpec {
            sides: 6,
            start: Vec3::new(0.030, 0.031, 0.080),
            end: Vec3::new(0.014, 0.049, 0.032),
            bot_r: Vec2::new(0.026, 0.020),
            top_r: Vec2::new(0.022, 0.021),
            caps: (true, false),
            color: glove_dark,
        },
        LimbSpec {
            sides: 6,
            start: Vec3::new(-0.140, -0.042, 0.185),
            end: Vec3::new(-0.047, 0.006, 0.082),
            bot_r: Vec2::new(0.040, 0.032),
            top_r: Vec2::new(0.027, 0.022),
            caps: (false, false),
            color: sleeve_dark,
        },
        LimbSpec {
            sides: 6,
            start: Vec3::new(-0.050, 0.004, 0.086),
            end: Vec3::new(-0.028, 0.021, 0.056),
            bot_r: Vec2::new(0.023, 0.018),
            top_r: Vec2::new(0.022, 0.018),
            caps: (false, false),
            color: skin_warm,
        },
        LimbSpec {
            sides: 6,
            start: Vec3::new(-0.031, 0.019, 0.060),
            end: Vec3::new(-0.014, 0.030, 0.022),
            bot_r: Vec2::new(0.025, 0.020),
            top_r: Vec2::new(0.017, 0.022),
            caps: (true, false),
            color: glove_dark,
        },
    ] {
        add_limb(&mut parts, &spec);
    }

    // Exposed right thumb, wrapped right knuckles, right index finger, left fingers & forward thumb.
    for (start, end, bot_half, top_half, color) in [
        (
            Vec3::new(0.008, 0.052, 0.056),
            Vec3::new(-0.014, 0.054, 0.026),
            Vec2::new(0.0072, 0.0082),
            Vec2::new(0.0054, 0.0062),
            skin_warm,
        ),
        (
            Vec3::new(0.016, 0.023, 0.027),
            Vec3::new(-0.010, 0.022, 0.021),
            Vec2::new(0.0090, 0.0145),
            Vec2::new(0.0075, 0.0130),
            skin_shadow,
        ),
        (
            Vec3::new(0.018, 0.055, 0.028),
            Vec3::new(0.004, 0.049, -0.010),
            Vec2::new(0.0062, 0.0068),
            Vec2::new(0.0048, 0.0052),
            skin_warm,
        ),
        (
            Vec3::new(-0.015, 0.020, 0.016),
            Vec3::new(0.014, 0.019, 0.011),
            Vec2::new(0.0085, 0.0140),
            Vec2::new(0.0072, 0.0125),
            skin_shadow,
        ),
        (
            Vec3::new(-0.021, 0.048, 0.022),
            Vec3::new(-0.019, 0.062, -0.046),
            Vec2::new(0.0070, 0.0078),
            Vec2::new(0.0052, 0.0060),
            skin_warm,
        ),
    ] {
        add_box_limb(&mut parts, start, end, bot_half, top_half, color);
    }

    merge_colored_parts(parts)
}

/// Builds the separate reciprocating pistol upper slide with chamfered top bevel & iron sights.
pub fn build_reciprocating_slide() -> Mesh {
    let slide_body = Color::srgb_u8(0x25, 0x21, 0x35);
    let slide_bevel = Color::srgb_u8(0x31, 0x2B, 0x45);
    let port_recess = Color::srgb_u8(0x10, 0x0E, 0x18);
    let sight_housing = Color::srgb_u8(0x17, 0x14, 0x22);
    let rear_dot = Color::srgb_u8(0xA8, 0x55, 0xF7);
    let front_dot = Color::srgb_u8(0xC4, 0xB5, 0xFD);

    let mut parts: Vec<(Mesh, Transform, Color)> = Vec::with_capacity(9);

    parts.push((
        Cuboid::new(0.026, 0.017, 0.170).into(),
        Transform::IDENTITY,
        slide_body,
    ));
    parts.push((
        tapered_box(
            Vec2::new(0.0130, 0.0850),
            Vec2::new(0.0088, 0.0820),
            0.0060,
            (false, true),
        ),
        Transform::from_xyz(0.0, 0.0115, 0.0),
        slide_bevel,
    ));
    parts.push((ejection_port_mesh(), Transform::IDENTITY, port_recess));

    let rear_post_mesh =
        sight_post_mesh(Vec2::new(0.0024, 0.0050), Vec2::new(0.0021, 0.0046), 0.0060);
    parts.push((
        rear_post_mesh.clone(),
        Transform::from_xyz(-0.0054, 0.0172, 0.075),
        sight_housing,
    ));
    parts.push((
        rear_post_mesh,
        Transform::from_xyz(0.0054, 0.0172, 0.075),
        sight_housing,
    ));
    parts.push((
        sight_post_mesh(Vec2::new(0.0019, 0.0048), Vec2::new(0.0016, 0.0042), 0.0065),
        Transform::from_xyz(0.0, 0.0174, -0.077),
        sight_housing,
    ));

    let dot_mesh = quad_z(0.0018, 0.0020);
    parts.push((
        dot_mesh.clone(),
        Transform::from_xyz(-0.0054, 0.0175, 0.0803),
        rear_dot,
    ));
    parts.push((
        dot_mesh.clone(),
        Transform::from_xyz(0.0054, 0.0175, 0.0803),
        rear_dot,
    ));
    parts.push((
        dot_mesh,
        Transform::from_xyz(0.0, 0.0178, -0.0720),
        front_dot,
    ));

    merge_colored_parts(parts)
}

fn add_limb(parts: &mut Vec<(Mesh, Transform, Color)>, spec: &LimbSpec) {
    let length = spec.start.distance(spec.end);
    parts.push((
        tapered_ngon_y(spec.sides, spec.bot_r, spec.top_r, length, 0.0, spec.caps),
        limb_transform(spec.start, spec.end, Vec3::Y),
        spec.color,
    ));
}

fn add_box_limb(
    parts: &mut Vec<(Mesh, Transform, Color)>,
    start: Vec3,
    end: Vec3,
    bot_half: Vec2,
    top_half: Vec2,
    color: Color,
) {
    let length = start.distance(end);
    parts.push((
        tapered_box(bot_half, top_half, length, (false, true)),
        limb_transform(start, end, Vec3::Y),
        color,
    ));
}

fn limb_transform(start: Vec3, end: Vec3, up_hint: Vec3) -> Transform {
    let mid = (start + end) * 0.5;
    let y_axis = (end - start).normalize_or(Vec3::Y);
    let x_axis = y_axis.cross(up_hint).normalize_or(Vec3::X);
    let z_axis = x_axis.cross(y_axis).normalize_or(Vec3::Z);
    let rot = Quat::from_mat3(&Mat3::from_cols(x_axis, y_axis, z_axis));
    Transform::from_translation(mid).with_rotation(rot)
}

#[derive(Default)]
struct MeshBuilderBuf {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl MeshBuilderBuf {
    fn push_tri(&mut self, a: Vec3, b: Vec3, c: Vec3) {
        let base = u32::try_from(self.positions.len()).unwrap_or(u32::MAX);
        let normal = (b - a).cross(c - a).normalize_or(Vec3::Y).to_array();
        self.positions
            .extend_from_slice(&[a.to_array(), b.to_array(), c.to_array()]);
        self.normals.extend_from_slice(&[normal; 3]);
        self.uvs
            .extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]]);
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    fn push_quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        self.push_tri(a, b, c);
        self.push_tri(a, c, d);
    }

    fn into_mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_indices(Indices::U32(self.indices))
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
    }
}

fn tapered_box(bot_half: Vec2, top_half: Vec2, height: f32, caps: (bool, bool)) -> Mesh {
    tapered_ngon_y(
        4,
        bot_half * SQRT_2,
        top_half * SQRT_2,
        height,
        FRAC_PI_4,
        caps,
    )
}

fn tapered_ngon_y(
    sides: u32,
    bot_r: Vec2,
    top_r: Vec2,
    height: f32,
    angle_offset: f32,
    caps: (bool, bool),
) -> Mesh {
    let half_h = height * 0.5;
    let count = sides as usize;
    let mut bot_ring = Vec::with_capacity(count);
    let mut top_ring = Vec::with_capacity(count);

    for i in 0..count {
        let theta = angle_offset + (i as f32) * TAU / (sides as f32);
        let (sin, cos) = theta.sin_cos();
        bot_ring.push(Vec3::new(cos * bot_r.x, -half_h, sin * bot_r.y));
        top_ring.push(Vec3::new(cos * top_r.x, half_h, sin * top_r.y));
    }

    let mut buf = MeshBuilderBuf::default();
    for i in 0..count {
        let next = (i + 1) % count;
        buf.push_quad(bot_ring[i], top_ring[i], top_ring[next], bot_ring[next]);
    }

    if caps.0 {
        for i in 1..(count - 1) {
            buf.push_tri(bot_ring[0], bot_ring[i], bot_ring[i + 1]);
        }
    }
    if caps.1 {
        for i in 1..(count - 1) {
            buf.push_tri(top_ring[0], top_ring[i + 1], top_ring[i]);
        }
    }

    buf.into_mesh()
}

fn sight_post_mesh(bot_half: Vec2, top_half: Vec2, height: f32) -> Mesh {
    let hh = height * 0.5;
    let b_fl = Vec3::new(-bot_half.x, -hh, -bot_half.y);
    let b_fr = Vec3::new(bot_half.x, -hh, -bot_half.y);
    let b_br = Vec3::new(bot_half.x, -hh, bot_half.y);
    let b_bl = Vec3::new(-bot_half.x, -hh, bot_half.y);

    let t_fl = Vec3::new(-top_half.x, hh, -top_half.y);
    let t_fr = Vec3::new(top_half.x, hh, -top_half.y);
    let t_br = Vec3::new(top_half.x, hh, top_half.y);
    let t_bl = Vec3::new(-top_half.x, hh, top_half.y);

    let mut buf = MeshBuilderBuf::default();
    buf.push_quad(t_bl, t_br, t_fr, t_fl);
    buf.push_quad(b_bl, b_br, t_br, t_bl);
    buf.push_quad(b_fl, b_bl, t_bl, t_fl);
    buf.push_quad(b_br, b_fr, t_fr, t_br);
    buf.into_mesh()
}

fn ejection_port_mesh() -> Mesh {
    let mut buf = MeshBuilderBuf::default();
    buf.push_quad(
        Vec3::new(-0.0010, 0.0149, 0.004),
        Vec3::new(0.0091, 0.0149, 0.004),
        Vec3::new(0.0091, 0.0149, -0.028),
        Vec3::new(-0.0010, 0.0149, -0.028),
    );
    buf.push_quad(
        Vec3::new(0.0134, 0.0084, 0.004),
        Vec3::new(0.0134, 0.0084, -0.028),
        Vec3::new(0.0091, 0.0149, -0.028),
        Vec3::new(0.0091, 0.0149, 0.004),
    );
    buf.into_mesh()
}

fn quad_z(width: f32, height: f32) -> Mesh {
    let hw = width * 0.5;
    let hh = height * 0.5;
    let mut buf = MeshBuilderBuf::default();
    buf.push_quad(
        Vec3::new(-hw, -hh, 0.0),
        Vec3::new(hw, -hh, 0.0),
        Vec3::new(hw, hh, 0.0),
        Vec3::new(-hw, hh, 0.0),
    );
    buf.into_mesh()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merged_viewmodel_meshes_stay_within_low_poly_budget() {
        let body = build_static_gun_and_hands();
        let slide = build_reciprocating_slide();

        let body_tris = body
            .indices()
            .map_or_else(|| body.count_vertices() / 3, |i| i.len() / 3);
        let slide_tris = slide
            .indices()
            .map_or_else(|| slide.count_vertices() / 3, |i| i.len() / 3);
        let total_tris = body_tris + slide_tris;

        assert!(body.count_vertices() > 0 && slide.count_vertices() > 0);
        assert!(body.contains_attribute(Mesh::ATTRIBUTE_COLOR));
        assert!(slide.contains_attribute(Mesh::ATTRIBUTE_COLOR));
        assert_eq!(total_tris, 314);
    }

    #[test]
    fn recoil_triggers_and_recovers_cleanly_to_rest() {
        let mut state = ViewmodelRecoilState::default();
        assert!(!state.step(0.016));

        state.trigger_shot();
        assert!((state.kick - 1.0).abs() < 1e-6);
        assert!((state.slide_kick - 1.0).abs() < 1e-6);

        for _ in 0..80 {
            state.step(0.016);
        }

        assert_eq!(state.kick, 0.0);
        assert_eq!(state.slide_kick, 0.0);
        assert!(
            !state.step(0.016),
            "settled viewmodel should skip transform writes in steady state"
        );
    }

    #[test]
    fn mirrored_left_handed_mesh_preserves_triangles_and_negates_x() {
        let right = build_static_gun_and_hands();
        let left = mirror_mesh_x(right.clone());
        assert_eq!(right.count_vertices(), left.count_vertices());
        assert_eq!(
            right.indices().map(|i| i.len()),
            left.indices().map(|i| i.len())
        );

        let right_pos = match right.attribute(Mesh::ATTRIBUTE_POSITION).unwrap() {
            VertexAttributeValues::Float32x3(v) => v,
            _ => panic!("expected f32x3 positions"),
        };
        let left_pos = match left.attribute(Mesh::ATTRIBUTE_POSITION).unwrap() {
            VertexAttributeValues::Float32x3(v) => v,
            _ => panic!("expected f32x3 positions"),
        };
        assert!((right_pos[0][0] + left_pos[0][0]).abs() < 1e-6);
    }
}
