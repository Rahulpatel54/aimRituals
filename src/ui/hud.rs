use std::f32::consts::FRAC_PI_4;
use std::fmt::Write as _;

use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::transform::TransformSystems;
use bevy::window::PrimaryWindow;
use serde::{Deserialize, Serialize};

use crate::app::states::AppState;
use crate::camera::PlayerCamera;
use crate::targets::components::{TargetActive, TargetData, TargetHp};
use crate::training::difficulty::{AdaptiveDifficultyState, DifficultyPreset};
use crate::training::routines::RoutineRunState;
use crate::training::session::{SessionData, SessionStatus, TrainingMode, mode_is};

/// Supported screen-space crosshair silhouettes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrosshairStyle {
    Dot,
    Cross,
    #[default]
    CrossPlusDot,
    TShape,
    Circle,
    CircleDot,
    CircleCross,
    Diamond,
    Chevron,
}

impl CrosshairStyle {
    pub const ALL: [Self; 9] = [
        Self::Dot,
        Self::Cross,
        Self::CrossPlusDot,
        Self::TShape,
        Self::Circle,
        Self::CircleDot,
        Self::CircleCross,
        Self::Diamond,
        Self::Chevron,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Dot => "dot",
            Self::Cross => "cross",
            Self::CrossPlusDot => "cross_dot",
            Self::TShape => "t_shape",
            Self::Circle => "circle",
            Self::CircleDot => "circle_dot",
            Self::CircleCross => "circle_cross",
            Self::Diamond => "diamond",
            Self::Chevron => "chevron",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Dot => "Dot",
            Self::Cross => "Cross",
            Self::CrossPlusDot => "Cross + Dot",
            Self::TShape => "T-Shape",
            Self::Circle => "Circle",
            Self::CircleDot => "Circle + Dot",
            Self::CircleCross => "Circle + Cross",
            Self::Diamond => "Diamond",
            Self::Chevron => "Chevron",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw {
            "dot" => Some(Self::Dot),
            "cross" => Some(Self::Cross),
            "cross_dot" => Some(Self::CrossPlusDot),
            "t_shape" => Some(Self::TShape),
            "circle" => Some(Self::Circle),
            "circle_dot" => Some(Self::CircleDot),
            "circle_cross" => Some(Self::CircleCross),
            "diamond" => Some(Self::Diamond),
            "chevron" => Some(Self::Chevron),
            _ => None,
        }
    }
}

/// Parses `#RRGGBB` cleanly into a [`Color`], falling back to bright white-ice on invalid text.
pub fn parse_hex_color(hex: &str) -> Color {
    let trimmed = hex.trim().trim_start_matches('#');
    if trimmed.len() != 6 {
        return Color::srgb(0.96, 0.98, 1.0);
    }
    let Ok(r) = u8::from_str_radix(&trimmed[0..2], 16) else {
        return Color::srgb(0.96, 0.98, 1.0);
    };
    let Ok(g) = u8::from_str_radix(&trimmed[2..4], 16) else {
        return Color::srgb(0.96, 0.98, 1.0);
    };
    let Ok(b) = u8::from_str_radix(&trimmed[4..6], 16) else {
        return Color::srgb(0.96, 0.98, 1.0);
    };
    Color::srgb_u8(r, g, b)
}

/// Formats an sRGB color cleanly back into uppercase `#RRGGBB`.
pub fn color_to_hex(color: Color) -> String {
    let srgb = color.to_srgba();
    let r = (srgb.red.clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (srgb.green.clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (srgb.blue.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Configurable screen-space crosshair & session pill HUD parameters.
#[derive(Resource, Debug, Clone, Copy)]
pub struct CrosshairConfig {
    pub visible: bool,
    pub show_session_pill: bool,
    pub clean_mode: bool,
    pub style: CrosshairStyle,
    pub length_px: f32,
    pub thickness_px: f32,
    pub gap_px: f32,
    pub dot_size_px: f32,
    pub show_center_dot: bool,
    pub outline_enabled: bool,
    pub outline_thickness_px: f32,
    pub opacity: f32,
    pub color: Color,
}

impl Default for CrosshairConfig {
    fn default() -> Self {
        Self {
            visible: true,
            show_session_pill: true,
            clean_mode: false,
            style: CrosshairStyle::CrossPlusDot,
            length_px: 6.0,
            thickness_px: 2.0,
            gap_px: 4.0,
            dot_size_px: 3.0,
            show_center_dot: true,
            outline_enabled: true,
            outline_thickness_px: 1.0,
            opacity: 0.96,
            color: Color::srgb(0.96, 0.98, 1.0),
        }
    }
}

const MAX_HP_BAR_SLOTS: usize = 5;
const HP_BAR_WIDTH_PX: f32 = 64.0;
const HP_BAR_HEIGHT_PX: f32 = 8.0;

#[derive(Component)]
struct CrosshairRoot;

#[derive(Component)]
struct CrosshairAnchor;

#[derive(Component)]
struct SessionPillRoot;

#[derive(Component)]
struct SessionPillText;

#[derive(Component)]
struct ReadyGateRoot;

#[derive(Component)]
struct ReadyGateText;

#[derive(Component, Clone, Copy)]
struct HpBarSlot(usize);

#[derive(Component, Clone, Copy)]
struct HpBarFill(usize);

/// Plugin rendering the screen-space crosshair, pooled HP bars, Ready prompt, and session HUD pill.
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CrosshairConfig>()
            .init_resource::<ReadyGateCache>()
            .add_systems(
                Startup,
                (
                    spawn_crosshair_hud,
                    spawn_session_pill_hud,
                    spawn_ready_gate_hud,
                    spawn_hp_bars_hud,
                ),
            )
            .add_systems(OnEnter(AppState::Training), sync_hud_visibility)
            .add_systems(OnExit(AppState::Training), hide_hud_overlays)
            .add_systems(
                Update,
                (
                    rebuild_crosshair_on_change,
                    sync_training_hud_pill.run_if(in_state(AppState::Training)),
                    sync_ready_gate_hud.run_if(in_state(AppState::Training)),
                ),
            )
            .add_systems(
                PostUpdate,
                sync_hp_bars_hud
                    .after(TransformSystems::Propagate)
                    .run_if(in_state(AppState::Training))
                    .run_if(mode_is(TrainingMode::HpTracking)),
            );
    }
}

fn spawn_crosshair_children(anchor: &mut ChildSpawnerCommands, cfg: &CrosshairConfig) {
    let alpha = cfg.opacity.clamp(0.10, 1.0);
    let color = cfg.color.with_alpha(alpha);
    let outline = if cfg.outline_enabled {
        Outline::new(
            Val::Px(cfg.outline_thickness_px.clamp(1.0, 3.0)),
            Val::ZERO,
            Color::srgba(0.03, 0.02, 0.06, 0.90 * alpha),
        )
    } else {
        Outline::new(Val::ZERO, Val::ZERO, Color::NONE)
    };

    let len = cfg.length_px.clamp(2.0, 28.0);
    let thick = cfg.thickness_px.clamp(1.0, 8.0);
    let gap = cfg.gap_px.clamp(0.0, 24.0);
    let dot_size = cfg.dot_size_px.clamp(1.0, 10.0);
    let half_t = thick * 0.5;
    let half_dot = dot_size * 0.5;

    let render_dot = matches!(
        cfg.style,
        CrosshairStyle::Dot | CrosshairStyle::CrossPlusDot | CrosshairStyle::CircleDot
    ) || (cfg.show_center_dot && cfg.style != CrosshairStyle::Cross);

    if render_dot {
        anchor.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(-half_dot),
                top: Val::Px(-half_dot),
                width: Val::Px(dot_size),
                height: Val::Px(dot_size),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(color),
            outline,
        ));
    }

    if matches!(
        cfg.style,
        CrosshairStyle::Cross
            | CrosshairStyle::CrossPlusDot
            | CrosshairStyle::TShape
            | CrosshairStyle::CircleCross
    ) {
        let mut arms = Vec::with_capacity(4);
        // Bottom, Left, Right
        arms.push((Val::Px(-half_t), Val::Px(gap), thick, len));
        arms.push((Val::Px(-(gap + len)), Val::Px(-half_t), len, thick));
        arms.push((Val::Px(gap), Val::Px(-half_t), len, thick));
        if cfg.style != CrosshairStyle::TShape {
            // Top bar omitted in T-Shape
            arms.push((Val::Px(-half_t), Val::Px(-(gap + len)), thick, len));
        }
        for (left, top, width, height) in arms {
            anchor.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left,
                    top,
                    width: Val::Px(width),
                    height: Val::Px(height),
                    ..default()
                },
                BackgroundColor(color),
                outline,
            ));
        }
    }

    if matches!(
        cfg.style,
        CrosshairStyle::Circle | CrosshairStyle::CircleDot | CrosshairStyle::CircleCross
    ) {
        let diameter = (len * 2.0 + gap * 2.0).max(10.0);
        let radius_half = diameter * 0.5;
        anchor.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(-radius_half),
                top: Val::Px(-radius_half),
                width: Val::Px(diameter),
                height: Val::Px(diameter),
                border: UiRect::all(Val::Px(thick.min(5.0))),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(Color::NONE),
            BorderColor::all(color),
            outline,
        ));
    }

    if cfg.style == CrosshairStyle::Diamond {
        let side = (len * 1.45 + gap * 1.35).max(10.0);
        let half = side * 0.5;
        anchor.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(-half),
                top: Val::Px(-half),
                width: Val::Px(side),
                height: Val::Px(side),
                border: UiRect::all(Val::Px(thick.min(5.0))),
                ..default()
            },
            UiTransform::from_rotation(Rot2::radians(FRAC_PI_4)),
            BackgroundColor(Color::NONE),
            BorderColor::all(color),
            outline,
        ));
    }

    if cfg.style == CrosshairStyle::Chevron {
        let diag_proj = ((len * 0.5) - (thick * 0.25)).max(1.5) * std::f32::consts::FRAC_1_SQRT_2;
        let wings = [
            (-diag_proj, gap + diag_proj, -FRAC_PI_4),
            (diag_proj, gap + diag_proj, FRAC_PI_4),
        ];
        for (cx, cy, rot_rad) in wings {
            anchor.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(cx - len * 0.5),
                    top: Val::Px(cy - half_t),
                    width: Val::Px(len),
                    height: Val::Px(thick),
                    ..default()
                },
                UiTransform::from_rotation(Rot2::radians(rot_rad)),
                BackgroundColor(color),
                outline,
            ));
        }
    }
}

fn spawn_crosshair_hud(mut commands: Commands, cfg: Res<CrosshairConfig>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(60),
            Visibility::Hidden,
            CrosshairRoot,
        ))
        .with_children(|screen| {
            screen
                .spawn((
                    Node {
                        width: Val::Px(0.0),
                        height: Val::Px(0.0),
                        ..default()
                    },
                    CrosshairAnchor,
                ))
                .with_children(|anchor| {
                    spawn_crosshair_children(anchor, &cfg);
                });
        });
}

#[derive(Clone, Copy, PartialEq)]
struct CrosshairReticleGeom {
    style: CrosshairStyle,
    length_px: f32,
    thickness_px: f32,
    gap_px: f32,
    dot_size_px: f32,
    show_center_dot: bool,
    outline_enabled: bool,
    outline_thickness_px: f32,
    opacity: f32,
    color: Color,
}

impl From<&CrosshairConfig> for CrosshairReticleGeom {
    fn from(cfg: &CrosshairConfig) -> Self {
        Self {
            style: cfg.style,
            length_px: cfg.length_px,
            thickness_px: cfg.thickness_px,
            gap_px: cfg.gap_px,
            dot_size_px: cfg.dot_size_px,
            show_center_dot: cfg.show_center_dot,
            outline_enabled: cfg.outline_enabled,
            outline_thickness_px: cfg.outline_thickness_px,
            opacity: cfg.opacity,
            color: cfg.color,
        }
    }
}

#[inline]
fn set_vis_if_changed(vis: &mut Mut<Visibility>, next: Visibility) {
    if *vis.as_ref() != next {
        **vis = next;
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild_crosshair_on_change(
    mut commands: Commands,
    cfg: Res<CrosshairConfig>,
    app_state: Res<State<AppState>>,
    mut last_geom: Local<Option<CrosshairReticleGeom>>,
    mut dirty_in_menus: Local<bool>,
    anchor_q: Query<Entity, With<CrosshairAnchor>>,
    mut crosshair_q: Query<&mut Visibility, (With<CrosshairRoot>, Without<SessionPillRoot>)>,
    mut pill_q: Query<&mut Visibility, (With<SessionPillRoot>, Without<CrosshairRoot>)>,
) {
    let in_training = *app_state.get() == AppState::Training;
    if cfg.is_changed() {
        *dirty_in_menus = true;
    }

    if !in_training {
        for mut vis in &mut crosshair_q {
            set_vis_if_changed(&mut vis, Visibility::Hidden);
        }
        for mut vis in &mut pill_q {
            set_vis_if_changed(&mut vis, Visibility::Hidden);
        }
        return;
    }

    if !*dirty_in_menus && !cfg.is_changed() && !app_state.is_changed() {
        return;
    }
    *dirty_in_menus = false;

    let geom = CrosshairReticleGeom::from(&*cfg);
    if *last_geom != Some(geom) {
        *last_geom = Some(geom);
        for anchor_entity in &anchor_q {
            commands
                .entity(anchor_entity)
                .despawn_related::<Children>()
                .with_children(|anchor| {
                    spawn_crosshair_children(anchor, &cfg);
                });
        }
    }

    sync_hud_visibility(cfg, crosshair_q, pill_q);
}

fn spawn_session_pill_hud(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(14.0),
                width: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(55),
            Visibility::Hidden,
            SessionPillRoot,
        ))
        .with_children(|row| {
            row.spawn((
                Node {
                    padding: UiRect::axes(Val::Px(18.0), Val::Px(8.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(5.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba_u8(19, 16, 29, 224)),
                BorderColor::all(Color::srgb_u8(48, 36, 66)),
            ))
            .with_children(|pill| {
                pill.spawn((
                    Text::new("01:00  |  Hits: 0  |  Acc: 100.0%  |  Score: 0"),
                    TextFont {
                        font_size: FontSize::Px(13.5),
                        ..default()
                    },
                    TextColor(Color::srgb_u8(245, 243, 255)),
                    SessionPillText,
                ));
            });
        });
}

fn sync_hud_visibility(
    cfg: Res<CrosshairConfig>,
    mut crosshair_q: Query<&mut Visibility, (With<CrosshairRoot>, Without<SessionPillRoot>)>,
    mut pill_q: Query<&mut Visibility, (With<SessionPillRoot>, Without<CrosshairRoot>)>,
) {
    let cross_vis = if cfg.visible {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    let pill_vis = if cfg.show_session_pill && !cfg.clean_mode {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut vis in &mut crosshair_q {
        set_vis_if_changed(&mut vis, cross_vis);
    }
    for mut vis in &mut pill_q {
        set_vis_if_changed(&mut vis, pill_vis);
    }
}

type HudOverlayVisFilter = Or<(
    With<CrosshairRoot>,
    With<SessionPillRoot>,
    With<ReadyGateRoot>,
    With<HpBarSlot>,
)>;

fn hide_hud_overlays(
    mut overlays_q: Query<&mut Visibility, HudOverlayVisFilter>,
    mut ready_cache: ResMut<ReadyGateCache>,
) {
    for mut vis in &mut overlays_q {
        set_vis_if_changed(&mut vis, Visibility::Hidden);
    }
    // Reset so Pause -> Resume during WaitingForLmb restores the prompt immediately.
    *ready_cache = ReadyGateCache::default();
}

fn spawn_ready_gate_hud(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Percent(58.0),
                width: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(62),
            Visibility::Hidden,
            ReadyGateRoot,
        ))
        .with_children(|row| {
            row.spawn((
                Text::new("PRESS LMB TO START"),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                ReadyGateText,
            ));
        });
}

#[derive(Resource, Default)]
struct ReadyGateCache {
    initialized: bool,
    status: SessionStatus,
    digit: u32,
    routine_step: usize,
    routine_active: bool,
    routine_mode: TrainingMode,
}

fn sync_ready_gate_hud(
    session: Res<SessionData>,
    routine_run: Option<Res<RoutineRunState>>,
    mut cache: ResMut<ReadyGateCache>,
    mut root_q: Query<(&mut Visibility, &mut Node), With<ReadyGateRoot>>,
    mut text_q: Query<(&mut Text, &mut TextFont), With<ReadyGateText>>,
) {
    let digit = match session.status {
        SessionStatus::Countdown => (session.countdown_remaining_secs.ceil() as u32).clamp(1, 3),
        _ => 0,
    };
    let (routine_active, routine_step, routine_banner) = match routine_run.as_deref() {
        Some(run) if run.active => (true, run.current_step_index, run.active_step_banner()),
        _ => (false, 0, None),
    };

    if cache.initialized
        && cache.status == session.status
        && cache.digit == digit
        && cache.routine_active == routine_active
        && cache.routine_step == routine_step
        && cache.routine_mode == session.mode
    {
        return;
    }
    cache.initialized = true;
    cache.status = session.status;
    cache.digit = digit;
    cache.routine_active = routine_active;
    cache.routine_step = routine_step;
    cache.routine_mode = session.mode;

    match session.status {
        SessionStatus::WaitingForLmb => {
            for (mut vis, mut node) in &mut root_q {
                set_vis_if_changed(&mut vis, Visibility::Visible);
                if node.as_ref().top != Val::Percent(58.0) {
                    node.top = Val::Percent(58.0);
                }
            }
            for (mut text, mut font) in &mut text_q {
                text.0.clear();
                if let Some(ref banner) = routine_banner {
                    let _ = write!(&mut text.0, "{banner}  |  PRESS LMB TO START");
                } else {
                    text.0.push_str("PRESS LMB TO START");
                }
                if font.as_ref().font_size != FontSize::Px(16.0) {
                    font.font_size = FontSize::Px(16.0);
                }
            }
        }
        SessionStatus::Countdown => {
            for (mut vis, mut node) in &mut root_q {
                set_vis_if_changed(&mut vis, Visibility::Visible);
                if node.as_ref().top != Val::Percent(35.0) {
                    node.top = Val::Percent(35.0);
                }
            }
            for (mut text, mut font) in &mut text_q {
                text.0.clear();
                if let Some(ref banner) = routine_banner {
                    let _ = write!(&mut text.0, "{banner}  |  {digit}");
                } else {
                    let _ = write!(&mut text.0, "{digit}");
                }
                if font.as_ref().font_size != FontSize::Px(36.0) {
                    font.font_size = FontSize::Px(36.0);
                }
            }
        }
        _ => {
            for (mut vis, _) in &mut root_q {
                set_vis_if_changed(&mut vis, Visibility::Hidden);
            }
        }
    }
}

fn spawn_hp_bars_hud(mut commands: Commands) {
    for idx in 0..MAX_HP_BAR_SLOTS {
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(HP_BAR_WIDTH_PX),
                    height: Val::Px(HP_BAR_HEIGHT_PX),
                    padding: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                UiTransform::default(),
                BackgroundColor(Color::srgba(0.04, 0.05, 0.09, 0.88)),
                Outline::new(
                    Val::Px(1.0),
                    Val::ZERO,
                    Color::srgba(0.02, 0.02, 0.05, 0.92),
                ),
                GlobalZIndex(58),
                Visibility::Hidden,
                HpBarSlot(idx),
            ))
            .with_children(|track| {
                track.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.16, 0.90, 0.45)),
                    HpBarFill(idx),
                ));
            });
    }
}

fn hp_bar_color(ratio: f32) -> Color {
    if ratio > 0.55 {
        Color::srgb(0.16, 0.90, 0.46)
    } else if ratio > 0.25 {
        Color::srgb(0.95, 0.72, 0.16)
    } else {
        Color::srgb(0.95, 0.24, 0.30)
    }
}

#[allow(clippy::type_complexity)]
fn sync_hp_bars_hud(
    windows: Query<&Window, With<PrimaryWindow>>,
    cam_q: Query<(&Camera, &GlobalTransform), With<PlayerCamera>>,
    targets_q: Query<(&Transform, &TargetData, &TargetHp, &TargetActive)>,
    mut slots_q: Query<(&HpBarSlot, &mut UiTransform, &mut Visibility), Without<HpBarFill>>,
    mut fills_q: Query<(&HpBarFill, &mut Node, &mut BackgroundColor), Without<HpBarSlot>>,
) {
    let Ok((cam, cam_gtf)) = cam_q.single() else {
        for (_, _, mut vis) in &mut slots_q {
            set_vis_if_changed(&mut vis, Visibility::Hidden);
        }
        return;
    };

    let vp_scale = match (
        windows
            .single()
            .ok()
            .map(|w| Vec2::new(w.width(), w.height())),
        cam.logical_viewport_size(),
    ) {
        (Some(win_sz), Some(cam_sz)) if cam_sz.x > 0.0 && cam_sz.y > 0.0 => win_sz / cam_sz,
        _ => Vec2::ONE,
    };

    // Pack projected (viewport_pos, hp_ratio) into a fixed 5-slot array (zero heap allocation).
    let mut active_bars: [Option<(Vec2, f32)>; MAX_HP_BAR_SLOTS] = [None; MAX_HP_BAR_SLOTS];
    let mut slot_idx = 0usize;
    for (tf, data, hp, active) in &targets_q {
        if !active.0 {
            continue;
        }
        if slot_idx >= MAX_HP_BAR_SLOTS {
            break;
        }
        let world_pos = tf.translation + Vec3::Y * (data.radius + 0.26);
        if let Ok(vp) = cam.world_to_viewport(cam_gtf, world_pos) {
            active_bars[slot_idx] = Some((vp * vp_scale, hp.ratio()));
            slot_idx += 1;
        }
    }

    for (slot, mut ui_tf, mut vis) in &mut slots_q {
        if let Some((vp, _)) = active_bars.get(slot.0).copied().flatten() {
            let next_left = (vp.x - HP_BAR_WIDTH_PX * 0.5).round();
            let next_top = (vp.y - HP_BAR_HEIGHT_PX - 4.0).round();
            let pos_changed = match (ui_tf.as_ref().translation.x, ui_tf.as_ref().translation.y) {
                (Val::Px(cur_x), Val::Px(cur_y)) => {
                    (cur_x - next_left).abs() > 0.25 || (cur_y - next_top).abs() > 0.25
                }
                _ => true,
            };
            if pos_changed {
                ui_tf.translation = Val2::px(next_left, next_top);
            }
            set_vis_if_changed(&mut vis, Visibility::Visible);
        } else {
            set_vis_if_changed(&mut vis, Visibility::Hidden);
        }
    }

    for (fill, mut node, mut bg) in &mut fills_q {
        if let Some((_, ratio)) = active_bars.get(fill.0).copied().flatten() {
            let next_pct = (ratio * 100.0).clamp(0.0, 100.0);
            if !matches!(node.as_ref().width, Val::Percent(cur) if (cur - next_pct).abs() <= 0.1) {
                node.width = Val::Percent(next_pct);
            }
            let next_color = hp_bar_color(ratio);
            if bg.as_ref().0 != next_color {
                bg.0 = next_color;
            }
        }
    }
}

#[derive(Default)]
struct PillRenderCache {
    rem_secs: u32,
    hits: u32,
    acc_tenths: u32,
    score: i64,
    mode: TrainingMode,
    difficulty: DifficultyPreset,
    pace_hundredths: u32,
    routine_step: usize,
    routine_total: usize,
    initialized: bool,
}

fn sync_training_hud_pill(
    session: Res<SessionData>,
    cfg: Res<CrosshairConfig>,
    adaptive: Option<Res<AdaptiveDifficultyState>>,
    routine_run: Option<Res<RoutineRunState>>,
    mut cache: Local<PillRenderCache>,
    mut text_q: Query<&mut Text, With<SessionPillText>>,
) {
    if !cfg.show_session_pill || cfg.clean_mode {
        return;
    }

    let rem_secs = session.remaining_secs().ceil() as u32;
    let acc_pct = session.primary_accuracy_percent();
    let acc_tenths = (acc_pct * 10.0).round() as u32;
    let is_adaptive = session.difficulty == DifficultyPreset::Custom;
    let pace = adaptive.as_ref().map_or(1.0, |a| a.pace_factor);
    let pace_hundredths = if is_adaptive {
        (pace * 100.0).round() as u32
    } else {
        100
    };
    let (routine_step, routine_total) = match routine_run.as_deref() {
        Some(run) if run.active && !run.steps.is_empty() => {
            (run.current_step_index + 1, run.steps.len())
        }
        _ => (0, 0),
    };

    let changed = !cache.initialized
        || cache.rem_secs != rem_secs
        || cache.hits != session.hits
        || cache.acc_tenths != acc_tenths
        || cache.score != session.score
        || cache.mode != session.mode
        || cache.difficulty != session.difficulty
        || cache.pace_hundredths != pace_hundredths
        || cache.routine_step != routine_step
        || cache.routine_total != routine_total;

    if !changed {
        return;
    }

    cache.rem_secs = rem_secs;
    cache.hits = session.hits;
    cache.acc_tenths = acc_tenths;
    cache.score = session.score;
    cache.mode = session.mode;
    cache.difficulty = session.difficulty;
    cache.pace_hundredths = pace_hundredths;
    cache.routine_step = routine_step;
    cache.routine_total = routine_total;
    cache.initialized = true;

    let mins = rem_secs / 60;
    let secs = rem_secs % 60;
    for mut text in &mut text_q {
        text.0.clear();
        if routine_total > 0 {
            let _ = write!(&mut text.0, "[Step {routine_step}/{routine_total}]  ");
        }
        let _ = match session.mode {
            TrainingMode::Tracking => write!(
                &mut text.0,
                "{mins:02}:{secs:02}  |  On Target: {acc_pct:.1}%  |  Score: {}",
                session.score
            ),
            TrainingMode::HpTracking => write!(
                &mut text.0,
                "{mins:02}:{secs:02}  |  Kills: {}  |  On Target: {acc_pct:.1}%  |  Score: {}",
                session.hits, session.score
            ),
            _ => write!(
                &mut text.0,
                "{mins:02}:{secs:02}  |  Hits: {}  |  Acc: {acc_pct:.1}%  |  Score: {}",
                session.hits, session.score
            ),
        };
        if is_adaptive {
            let _ = write!(&mut text.0, "  |  Pace: {pace:.2}x");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_crosshair_uses_visible_cross_plus_dot() {
        let cfg = CrosshairConfig::default();
        assert!(cfg.visible);
        assert!(cfg.show_session_pill);
        assert!(!cfg.clean_mode);
        assert_eq!(cfg.style, CrosshairStyle::CrossPlusDot);
        assert!(cfg.length_px > 0.0 && cfg.thickness_px > 0.0);
        let parsed = parse_hex_color("#D946EF");
        assert_eq!(color_to_hex(parsed), "#D946EF");
    }
}
