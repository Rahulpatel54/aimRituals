pub mod viewmodel;

use bevy::camera::{CameraMainTextureUsages, ImageRenderTarget, RenderTarget};
use bevy::core_pipeline::core_3d::CORE_3D_DEPTH_FORMAT;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::image::ImageSampler;
use bevy::light::cluster::{ClusterConfig, ClusterFarZMode, ClusterZConfig};
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::render_resource::{
    Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages,
};
use bevy::render::renderer::RenderDevice;
use bevy::render::texture::TextureCache;
use bevy::render::view::ExtractedView;
use bevy::render::{Extract, Render, RenderApp, RenderSystems};
use bevy::ui::IsDefaultUiCamera;
use bevy::ui::widget::NodeImageMode;
use bevy::window::{PrimaryWindow, WindowRef};

use crate::app::states::AppState;
use crate::calibration::sensitivity::CalibratedSensitivity;
use crate::core::performance::{PerformanceSettings, sanitize_render_scale};
use crate::input::InputCollectionSet;
use crate::input::mouse::MouseFrameInput;
use crate::world::arena::ArenaConfig;

/// Maximum vertical pitch angle in radians (89 degrees) to prevent gimbal flip.
pub const MAX_PITCH_RADIANS: f32 = 89.0_f32.to_radians();
/// Full double-precision vertical pitch clamp (`89°`).
pub const MAX_PITCH_RADIANS_F64: f64 = 89.0_f64.to_radians();

/// Marker component for the primary first-person player camera.
#[derive(Component)]
pub struct PlayerCamera;

/// Marker component for the 2D composite camera active when 3D render scale is below 100%.
#[derive(Component)]
pub struct ScaledCompositeCamera;

/// Marker component for the full-screen `ImageNode` displaying the scaled 3D render target.
#[derive(Component)]
pub struct ScaledCompositeRoot;

#[derive(Resource, Default)]
struct RenderScalePipelineState {
    image: Option<Handle<Image>>,
    target_size: UVec2,
    last_active: Option<bool>,
    last_scale: u16,
    last_win_size: UVec2,
}

/// Euler orientation state (yaw around Y, pitch around X) accumulated in `f64` radians.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct CameraRotation {
    pub yaw: f64,
    pub pitch: f64,
}

/// System set for camera rotation so same-frame hit detection sees updated transforms.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct CameraUpdateSet;

/// Plugin responsible for spawning and rotating the first-person camera.
pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RenderScalePipelineState>()
            .add_plugins(viewmodel::ViewmodelPlugin)
            .add_systems(Startup, spawn_fps_camera)
            .add_systems(
                Update,
                (
                    sync_camera_msaa.run_if(resource_changed::<PerformanceSettings>),
                    sync_camera_render_scale_and_activity,
                    apply_mouse_look
                        .in_set(CameraUpdateSet)
                        .after(InputCollectionSet)
                        .run_if(in_state(AppState::Training)),
                ),
            );
    }

    fn finish(&self, app: &mut App) {
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_resource::<PausedTextureKeepalive>()
            .add_systems(bevy::render::ExtractSchedule, extract_paused_keepalive)
            .add_systems(
                Render,
                maintain_paused_camera_textures.in_set(RenderSystems::PrepareResources),
            );
    }
}

/// Retains `PlayerCamera` offscreen `TextureCache` entries (color/MSAA/depth) across `AppState::Paused`
/// so resuming never triggers a multi-hundred-MB Vulkan allocation spike while still keeping 3D rendering off.
#[derive(Resource, Default)]
struct PausedTextureKeepalive {
    in_paused: bool,
    in_training: bool,
    expected_size: Option<UVec2>,
    expected_msaa: Option<u32>,
    captured_size: Option<UVec2>,
    captured_msaa: Option<u32>,
    descriptors: Vec<TextureDescriptor<'static>>,
}

fn extract_paused_keepalive(
    app_state: Extract<Option<Res<State<AppState>>>>,
    perf: Extract<Option<Res<PerformanceSettings>>>,
    scale_state: Extract<Option<Res<RenderScalePipelineState>>>,
    windows: Extract<Query<&Window, With<PrimaryWindow>>>,
    mut keepalive: ResMut<PausedTextureKeepalive>,
) {
    let state = app_state.as_ref().map(|s| *s.get());
    keepalive.in_paused = state == Some(AppState::Paused);
    keepalive.in_training = state == Some(AppState::Training);

    let msaa_samples = perf.as_ref().map(|p| p.msaa.to_bevy_msaa().samples());
    let scale = perf
        .as_ref()
        .map(|p| sanitize_render_scale(p.render_scale_percent))
        .unwrap_or(100);
    let win_size = windows.single().ok().map(|w| {
        UVec2::new(
            w.resolution.physical_width(),
            w.resolution.physical_height(),
        )
    });
    let expected_size = if scale < 100 {
        scale_state
            .as_ref()
            .and_then(|s| (s.target_size.x > 0 && s.target_size.y > 0).then_some(s.target_size))
    } else {
        win_size.filter(|s| s.x > 0 && s.y > 0)
    };

    keepalive.expected_size = expected_size;
    keepalive.expected_msaa = msaa_samples;

    if (!keepalive.in_paused && !keepalive.in_training)
        || keepalive.captured_size != expected_size
        || keepalive.captured_msaa != msaa_samples
    {
        keepalive.descriptors.clear();
        keepalive.captured_size = None;
        keepalive.captured_msaa = None;
    }
}

#[allow(clippy::type_complexity)]
fn maintain_paused_camera_textures(
    render_device: Res<RenderDevice>,
    mut texture_cache: ResMut<TextureCache>,
    mut keepalive: ResMut<PausedTextureKeepalive>,
    active_3d_views: Query<(
        &ExtractedCamera,
        &ExtractedView,
        &CameraMainTextureUsages,
        &Camera3d,
        &Msaa,
    )>,
    active_non_3d_views: Query<
        (
            &ExtractedCamera,
            &ExtractedView,
            &CameraMainTextureUsages,
            &Msaa,
        ),
        Without<Camera3d>,
    >,
) {
    if let Some((camera, view, texture_usage, camera_3d, msaa)) = active_3d_views.iter().next() {
        let Some(target_size) = camera.physical_target_size else {
            return;
        };
        if target_size.x == 0 || target_size.y == 0 {
            return;
        }
        let samples = msaa.samples();
        if keepalive.captured_size == Some(target_size)
            && keepalive.captured_msaa == Some(samples)
            && !keepalive.descriptors.is_empty()
        {
            return;
        }

        let view_formats: &'static [TextureFormat] = match view.target_format {
            TextureFormat::Bgra8Unorm => &[TextureFormat::Bgra8UnormSrgb],
            TextureFormat::Rgba8Unorm => &[TextureFormat::Rgba8UnormSrgb],
            _ => &[],
        };
        let extent = Extent3d {
            width: target_size.x,
            height: target_size.y,
            depth_or_array_layers: 1,
        };
        let mut descs = Vec::with_capacity(if samples > 1 { 4 } else { 3 });
        let base_color = TextureDescriptor {
            label: None,
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: view.target_format,
            usage: texture_usage.0,
            view_formats,
        };
        descs.push(TextureDescriptor {
            label: Some("main_texture_a"),
            ..base_color
        });
        descs.push(TextureDescriptor {
            label: Some("main_texture_b"),
            ..base_color
        });
        if samples > 1 {
            descs.push(TextureDescriptor {
                label: Some("main_texture_sampled"),
                size: extent,
                mip_level_count: 1,
                sample_count: samples,
                dimension: TextureDimension::D2,
                format: view.target_format,
                usage: TextureUsages::RENDER_ATTACHMENT,
                view_formats,
            });
        }
        let depth_usage: TextureUsages = camera_3d.depth_texture_usages.into();
        descs.push(TextureDescriptor {
            label: Some("view_depth_texture"),
            size: extent,
            mip_level_count: 1,
            sample_count: samples,
            dimension: TextureDimension::D2,
            format: CORE_3D_DEPTH_FORMAT,
            usage: depth_usage,
            view_formats: &[],
        });

        keepalive.captured_size = Some(target_size);
        keepalive.captured_msaa = Some(samples);
        keepalive.descriptors = descs;
        return;
    }

    if keepalive.in_paused
        && !keepalive.descriptors.is_empty()
        && keepalive.captured_size == keepalive.expected_size
        && keepalive.captured_msaa == keepalive.expected_msaa
    {
        for desc in &keepalive.descriptors {
            // Skip single-sample main_texture_a/b when an active 2D camera (e.g., PauseUiCamera)
            // already took those exact matching descriptors in prepare_view_targets this frame.
            let already_taken_by_2d = desc.sample_count == 1
                && matches!(desc.label, Some("main_texture_a" | "main_texture_b"))
                && active_non_3d_views.iter().any(|(cam, v, usage, msaa)| {
                    cam.physical_target_size == keepalive.captured_size
                        && v.target_format == desc.format
                        && usage.0 == desc.usage
                        && msaa.samples() == 1
                });
            if !already_taken_by_2d {
                let _ = texture_cache.get(&render_device, desc.clone());
            }
        }
    }
}

fn spawn_fps_camera(
    mut commands: Commands,
    arena: Res<ArenaConfig>,
    perf: Option<Res<PerformanceSettings>>,
) {
    let player_pos = Vec3::new(0.0, arena.eye_height, 6.0);
    let look_target = Vec3::new(0.0, arena.eye_height, -6.0);
    let initial_transform =
        Transform::from_translation(player_pos).looking_at(look_target, Vec3::Y);
    let (yaw, pitch, _) = initial_transform.rotation.to_euler(EulerRot::YXZ);
    let msaa = perf.map(|p| p.msaa.to_bevy_msaa()).unwrap_or(Msaa::Off);

    // Keep a minimal valid 1x1x2 cluster grid instead of ClusterConfig::None: Bevy 0.20's
    // GpuClusteringPlugin creates a `dimensions.next_multiple_of(32)` dummy texture for active
    // Camera3d views even under ClusterConfig::None (0 -> WGPU "Dimension X is zero" fatal error),
    // while z_slices = 2 with Constant far Z keeps cluster_factors finite (no 0/ln(1) NaN).
    commands.spawn((
        Camera3d::default(),
        ClusterConfig::XYZ {
            dimensions: UVec3::new(1, 1, 2),
            z_config: ClusterZConfig {
                first_slice_depth: 5.0,
                far_z_mode: ClusterFarZMode::Constant(100.0),
            },
            dynamic_resizing: false,
        },
        Tonemapping::None,
        DebandDither::Disabled,
        msaa,
        initial_transform,
        CameraRotation {
            yaw: f64::from(yaw),
            pitch: f64::from(pitch),
        },
        PlayerCamera,
    ));

    tracing::info!(?player_pos, "First-person camera spawned at eye height");
}

fn sync_camera_msaa(
    perf: Res<PerformanceSettings>,
    mut cam_q: Query<&mut Msaa, With<PlayerCamera>>,
) {
    let target = perf.msaa.to_bevy_msaa();
    for mut msaa in &mut cam_q {
        if *msaa != target {
            *msaa = target;
        }
    }
}

/// Computes clamped internal render-target dimensions for `scale_percent` (50%–100%).
#[inline]
pub fn compute_scaled_target_size(win_w: u32, win_h: u32, scale_percent: u16) -> UVec2 {
    let scale = sanitize_render_scale(scale_percent);
    let target_w =
        ((win_w as f32 * f32::from(scale) / 100.0).round() as u32).clamp(320, win_w.max(320));
    let target_h =
        ((win_h as f32 * f32::from(scale) / 100.0).round() as u32).clamp(180, win_h.max(180));
    UVec2::new(target_w, target_h)
}

/// Pauses 3D rendering completely behind opaque WebView menus and manages optional internal 3D render scaling.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_camera_render_scale_and_activity(
    mut commands: Commands,
    app_state: Res<State<AppState>>,
    perf: Res<PerformanceSettings>,
    primary_windows: Query<&Window, With<PrimaryWindow>>,
    mut images: Option<ResMut<Assets<Image>>>,
    mut scale_state: ResMut<RenderScalePipelineState>,
    mut player_cam_q: Query<(&mut Camera, &mut RenderTarget), With<PlayerCamera>>,
    mut comp_cam_q: Query<
        (Entity, &mut Camera),
        (With<ScaledCompositeCamera>, Without<PlayerCamera>),
    >,
    mut comp_root_q: Query<
        (Entity, &mut ImageNode, &mut Visibility),
        (With<ScaledCompositeRoot>, Without<PlayerCamera>),
    >,
    mut warmup_frames: Local<u8>,
) {
    let win_size = primary_windows.single().map_or(UVec2::ZERO, |w| {
        UVec2::new(
            w.resolution.physical_width(),
            w.resolution.physical_height(),
        )
    });
    let minimized = win_size.x == 0 || win_size.y == 0;
    let warming_up = !minimized && *warmup_frames < 2;
    if warming_up {
        *warmup_frames = warmup_frames.saturating_add(1);
    }
    let should_render_3d = (*app_state.get() == AppState::Training || warming_up) && !minimized;
    let scale = sanitize_render_scale(perf.render_scale_percent);

    // Bail before calling ResMut::deref_mut / Assets<Image>::deref_mut on steady-state frames.
    if !warming_up
        && scale_state.last_active == Some(should_render_3d)
        && scale_state.last_scale == scale
        && (scale >= 100 || scale_state.last_win_size == win_size)
    {
        return;
    }

    scale_state.last_active = Some(should_render_3d);
    scale_state.last_scale = scale;
    scale_state.last_win_size = win_size;

    if scale >= 100 || minimized {
        for (mut cam, mut target) in &mut player_cam_q {
            if cam.is_active != should_render_3d {
                cam.is_active = should_render_3d;
            }
            if scale >= 100 && !matches!(*target, RenderTarget::Window(WindowRef::Primary)) {
                *target = RenderTarget::Window(WindowRef::Primary);
            }
        }
        if scale >= 100 {
            for (entity, _) in &comp_cam_q {
                commands.entity(entity).despawn();
            }
            for (entity, _, _) in &comp_root_q {
                commands.entity(entity).despawn();
            }
            if scale_state.image.is_some() {
                scale_state.image = None;
                scale_state.target_size = UVec2::ZERO;
            }
        } else {
            for (_, mut cam) in &mut comp_cam_q {
                if cam.is_active {
                    cam.is_active = false;
                }
            }
        }
        return;
    }

    let desired_size = compute_scaled_target_size(win_size.x, win_size.y, scale);

    if scale_state.image.is_none() || scale_state.target_size != desired_size {
        let Some(images) = images.as_deref_mut() else {
            return;
        };
        let mut target_img = Image::new_target_texture(
            desired_size.x,
            desired_size.y,
            TextureFormat::Rgba8UnormSrgb,
            None,
        );
        target_img.sampler = ImageSampler::linear();

        if let Some(existing) = &scale_state.image
            && let Some(mut slot) = images.get_mut(existing)
        {
            *slot = target_img;
        } else {
            scale_state.image = Some(images.add(target_img));
        }
        scale_state.target_size = desired_size;
    }

    let Some(img_handle) = scale_state.image.clone() else {
        return;
    };

    for (mut cam, mut target) in &mut player_cam_q {
        if cam.is_active != should_render_3d {
            cam.is_active = should_render_3d;
        }
        let already_matches = matches!(
            &*target,
            RenderTarget::Image(cur) if cur.handle == img_handle && (cur.scale_factor - 1.0).abs() < 1e-6
        );
        if !already_matches {
            *target = RenderTarget::Image(ImageRenderTarget {
                handle: img_handle.clone(),
                scale_factor: 1.0,
            });
        }
    }

    if comp_cam_q.is_empty() {
        commands.spawn((
            Camera2d,
            Camera {
                order: 1,
                clear_color: ClearColorConfig::Default,
                is_active: should_render_3d,
                ..default()
            },
            IsDefaultUiCamera,
            Msaa::Off,
            Tonemapping::None,
            DebandDither::Disabled,
            ScaledCompositeCamera,
        ));
    } else {
        for (_, mut cam) in &mut comp_cam_q {
            if cam.is_active != should_render_3d {
                cam.is_active = should_render_3d;
            }
        }
    }

    let target_vis = if should_render_3d {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if comp_root_q.is_empty() {
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            ImageNode {
                image_mode: NodeImageMode::Stretch,
                ..ImageNode::new(img_handle)
            },
            GlobalZIndex(-100),
            target_vis,
            ScaledCompositeRoot,
        ));
    } else {
        for (_, mut node, mut vis) in &mut comp_root_q {
            if node.image != img_handle {
                node.image = img_handle.clone();
            }
            if *vis != target_vis {
                *vis = target_vis;
            }
        }
    }
}

/// Applies calibrated raw mouse counts directly to camera yaw/pitch (frame-rate independent).
fn apply_mouse_look(
    input: Res<MouseFrameInput>,
    sensitivity: Res<CalibratedSensitivity>,
    mut query: Query<(&mut CameraRotation, &mut Transform), With<PlayerCamera>>,
) {
    if input.delta_x == 0.0 && input.delta_y == 0.0 {
        return;
    }

    for (mut rotation, mut transform) in &mut query {
        rotate_camera(
            &mut rotation,
            input.delta_x,
            input.delta_y,
            sensitivity.radians_per_count_f64,
        );
        transform.rotation = Quat::from_euler(
            EulerRot::YXZ,
            rotation.yaw as f32,
            rotation.pitch as f32,
            0.0,
        );
    }
}

/// Pure rotation step separated for deterministic unit testing (`f64` accumulation prevents ULP drift).
pub fn rotate_camera(
    rotation: &mut CameraRotation,
    delta_x: f64,
    delta_y: f64,
    radians_per_count: f64,
) {
    if !delta_x.is_finite() || !delta_y.is_finite() || !radians_per_count.is_finite() {
        return;
    }
    const YAW_WRAP_LIMIT: f64 = 64.0 * std::f64::consts::TAU;
    rotation.yaw -= delta_x * radians_per_count;
    if rotation.yaw.abs() > YAW_WRAP_LIMIT {
        rotation.yaw = rotation.yaw.rem_euclid(std::f64::consts::TAU);
    }
    rotation.pitch = (rotation.pitch - delta_y * radians_per_count)
        .clamp(-MAX_PITCH_RADIANS_F64, MAX_PITCH_RADIANS_F64);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_is_frame_rate_independent() {
        let sens = 0.0022;
        let mut single_step = CameraRotation::default();
        rotate_camera(&mut single_step, 100.0, -50.0, sens);

        let mut ten_steps = CameraRotation::default();
        for _ in 0..10 {
            rotate_camera(&mut ten_steps, 10.0, -5.0, sens);
        }

        assert!((single_step.yaw - ten_steps.yaw).abs() < 1e-12);
        assert!((single_step.pitch - ten_steps.pitch).abs() < 1e-12);
    }

    #[test]
    fn pitch_is_clamped_within_89_degrees() {
        let mut rot = CameraRotation::default();
        rotate_camera(&mut rot, 0.0, -100_000.0, 0.01);
        assert!((rot.pitch - MAX_PITCH_RADIANS_F64).abs() < 1e-12);

        rotate_camera(&mut rot, 0.0, 200_000.0, 0.01);
        assert!((rot.pitch + MAX_PITCH_RADIANS_F64).abs() < 1e-12);
    }

    #[test]
    fn scaled_render_dimensions_clamp_safely() {
        assert_eq!(
            compute_scaled_target_size(1280, 720, 75),
            UVec2::new(960, 540)
        );
        assert_eq!(
            compute_scaled_target_size(1920, 1080, 50),
            UVec2::new(960, 540)
        );
        assert_eq!(
            compute_scaled_target_size(400, 200, 50),
            UVec2::new(320, 180)
        );
    }

    #[test]
    fn player_camera_spawns_with_valid_non_zero_cluster_config() {
        let mut app = App::new();
        app.insert_resource(ArenaConfig::default());
        app.add_systems(Startup, spawn_fps_camera);
        app.update();

        let mut q = app
            .world_mut()
            .query_filtered::<&ClusterConfig, With<PlayerCamera>>();
        let cluster_config = q.single(app.world()).expect("PlayerCamera spawned");
        match *cluster_config {
            ClusterConfig::XYZ {
                dimensions,
                z_config,
                ..
            } => {
                assert!(dimensions.x > 0 && dimensions.y > 0);
                assert!(
                    dimensions.z >= 2,
                    "need >= 2 Z slices so cluster_factors avoids 0/ln(1) NaN"
                );
                assert!(matches!(
                    z_config.far_z_mode,
                    ClusterFarZMode::Constant(far) if far > z_config.first_slice_depth
                ));
            }
            ClusterConfig::None => {
                panic!(
                    "ClusterConfig::None triggers zero-sized GPU clustering dummy texture crash in Bevy 0.20"
                );
            }
            _ => {}
        }
    }
}
