//! Native Bevy UI pause overlay for instant (<1 frame) Training <-> Paused transitions without waking WebView2.

use std::fmt::Write as _;

use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::ui::RelativeCursorPosition;
use bevy::window::RequestRedraw;

use crate::app::states::AppState;
use crate::audio::{UiSfxEvent, UiSfxKind};
use crate::profiles::manager::ProfileManager;
use crate::profiles::models::GameId;
use crate::training::routines::{RoutineManager, RoutineRunState};
use crate::training::session::{SessionConfig, SessionData, TrainingMode};

use super::commands::{
    open_profiles_screen, open_settings_screen, open_training_setup_screen,
    restart_training_session, return_to_main_menu,
};
use super::webview::UiBridge;

const COLOR_BG_OBSIDIAN: Color = Color::srgb_u8(11, 8, 18);
const COLOR_SURFACE: Color = Color::srgb_u8(19, 16, 29);
const COLOR_CONTAINER: Color = Color::srgb_u8(26, 20, 40);
const COLOR_CONTAINER_HOVER: Color = Color::srgb_u8(36, 28, 56);
const COLOR_CONTAINER_PRESS: Color = Color::srgb_u8(17, 13, 27);
const COLOR_OUTLINE: Color = Color::srgb_u8(48, 36, 66);
const COLOR_PRIMARY: Color = Color::srgb_u8(109, 40, 217);
const COLOR_PRIMARY_HOVER: Color = Color::srgb_u8(124, 58, 237);
const COLOR_PRIMARY_PRESS: Color = Color::srgb_u8(91, 33, 182);
const COLOR_PRIMARY_BORDER: Color = Color::srgb_u8(196, 181, 253);
const COLOR_VIOLET: Color = Color::srgb_u8(168, 85, 247);
const COLOR_LAVENDER: Color = Color::srgb_u8(196, 181, 253);
const COLOR_ON_SURFACE: Color = Color::srgb_u8(245, 243, 255);
const COLOR_SECONDARY: Color = Color::srgb_u8(167, 161, 184);
const COLOR_ERROR: Color = Color::srgb_u8(248, 113, 113);
const COLOR_ERROR_HOVER_BG: Color = Color::srgb_u8(44, 21, 34);
const COLOR_ERROR_HOVER_BORDER: Color = Color::srgb_u8(220, 92, 92);

/// Dedicated lightweight 2D camera used strictly when [`AppState::Paused`] is active.
/// Uses `order: -1` so `DefaultUiCamera` never steals HUD ownership from `PlayerCamera` (`order: 0`).
#[derive(Component)]
pub(super) struct PauseUiCamera;

#[derive(Component)]
pub(super) struct PauseOverlayRoot;

#[derive(Component)]
pub(super) struct PauseRoutineBanner;

#[derive(Component)]
pub(super) struct PauseRoutineBannerText;

#[derive(Component)]
pub(super) struct PauseProgressText;

#[derive(Component)]
pub(super) struct PauseTelemetryText;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PauseButtonKind {
    Primary,
    Secondary,
    Destructive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PauseBtnState {
    Idle,
    Hovered,
    Pressed,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PauseAction {
    Resume,
    Restart,
    Setup,
    Profiles,
    Settings,
    MainMenu,
}

#[derive(Component)]
pub(super) struct PauseButtonVisual {
    kind: PauseButtonKind,
    state: PauseBtnState,
    was_pressed: bool,
}

impl PauseButtonVisual {
    fn new(kind: PauseButtonKind) -> Self {
        Self {
            kind,
            state: PauseBtnState::Idle,
            was_pressed: false,
        }
    }

    fn colors(&self, state: PauseBtnState) -> (Color, Color) {
        match (self.kind, state) {
            (PauseButtonKind::Primary, PauseBtnState::Pressed) => {
                (COLOR_PRIMARY_PRESS, COLOR_PRIMARY_BORDER)
            }
            (PauseButtonKind::Primary, PauseBtnState::Hovered) => {
                (COLOR_PRIMARY_HOVER, COLOR_LAVENDER)
            }
            (PauseButtonKind::Primary, PauseBtnState::Idle) => (COLOR_PRIMARY, COLOR_VIOLET),

            (PauseButtonKind::Secondary, PauseBtnState::Pressed) => {
                (COLOR_CONTAINER_PRESS, COLOR_LAVENDER)
            }
            (PauseButtonKind::Secondary, PauseBtnState::Hovered) => {
                (COLOR_CONTAINER_HOVER, COLOR_VIOLET)
            }
            (PauseButtonKind::Secondary, PauseBtnState::Idle) => (COLOR_CONTAINER, COLOR_OUTLINE),

            (PauseButtonKind::Destructive, PauseBtnState::Pressed) => {
                (COLOR_BG_OBSIDIAN, COLOR_ERROR)
            }
            (PauseButtonKind::Destructive, PauseBtnState::Hovered) => {
                (COLOR_ERROR_HOVER_BG, COLOR_ERROR_HOVER_BORDER)
            }
            (PauseButtonKind::Destructive, PauseBtnState::Idle) => {
                (COLOR_BG_OBSIDIAN, COLOR_OUTLINE)
            }
        }
    }
}

pub(super) fn spawn_pause_overlay(mut commands: Commands) {
    let pause_cam = commands
        .spawn((
            Camera2d,
            Camera {
                order: -1,
                clear_color: ClearColorConfig::Custom(COLOR_BG_OBSIDIAN),
                is_active: false,
                ..default()
            },
            Msaa::Off,
            Tonemapping::None,
            DebandDither::Disabled,
            PauseUiCamera,
        ))
        .id();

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
            UiTargetCamera(pause_cam),
            BackgroundColor(COLOR_BG_OBSIDIAN),
            GlobalZIndex(90),
            Visibility::Hidden,
            PauseOverlayRoot,
        ))
        .with_children(|backdrop| {
            backdrop
                .spawn((
                    Node {
                        width: Val::Px(420.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Stretch,
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(7.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(COLOR_SURFACE),
                    BorderColor::all(COLOR_OUTLINE),
                ))
                .with_children(|card| {
                    // 2px violet accent bar along the top edge of the card.
                    card.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(2.0),
                            ..default()
                        },
                        BackgroundColor(COLOR_VIOLET),
                    ));

                    card.spawn(Node {
                        width: Val::Percent(100.0),
                        padding: UiRect {
                            left: Val::Px(28.0),
                            right: Val::Px(28.0),
                            top: Val::Px(26.0),
                            bottom: Val::Px(26.0),
                        },
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|inner| {
                        inner.spawn((
                            Text::new("TRAINING PAUSED"),
                            TextFont {
                                font_size: FontSize::Px(11.0),
                                ..default()
                            },
                            TextColor(COLOR_LAVENDER),
                        ));

                        inner.spawn((
                            Node {
                                margin: UiRect::top(Val::Px(4.0)),
                                ..default()
                            },
                            Text::new("PAUSED"),
                            TextFont {
                                font_size: FontSize::Px(34.0),
                                ..default()
                            },
                            TextColor(COLOR_ON_SURFACE),
                        ));

                        inner
                            .spawn((
                                Node {
                                    margin: UiRect::top(Val::Px(10.0)),
                                    padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                    ..default()
                                },
                                BackgroundColor(COLOR_CONTAINER),
                                BorderColor::all(COLOR_VIOLET),
                                Visibility::Hidden,
                                PauseRoutineBanner,
                            ))
                            .with_children(|pill| {
                                pill.spawn((
                                    Text::new(""),
                                    TextFont {
                                        font_size: FontSize::Px(11.5),
                                        ..default()
                                    },
                                    TextColor(COLOR_LAVENDER),
                                    PauseRoutineBannerText,
                                ));
                            });

                        inner
                            .spawn((
                                Node {
                                    margin: UiRect::top(Val::Px(10.0)),
                                    padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                    ..default()
                                },
                                BackgroundColor(COLOR_BG_OBSIDIAN),
                                BorderColor::all(COLOR_OUTLINE),
                            ))
                            .with_children(|pill| {
                                pill.spawn((
                                    Text::new("00:00 remaining  |  0 Hits  |  100.0% Acc"),
                                    TextFont {
                                        font_size: FontSize::Px(12.0),
                                        ..default()
                                    },
                                    TextColor(COLOR_ON_SURFACE),
                                    PauseProgressText,
                                ));
                            });

                        inner
                            .spawn((
                                Node {
                                    margin: UiRect::top(Val::Px(8.0)),
                                    padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                    ..default()
                                },
                                BackgroundColor(COLOR_BG_OBSIDIAN),
                                BorderColor::all(COLOR_OUTLINE),
                            ))
                            .with_children(|pill| {
                                pill.spawn((
                                    Text::new("Valorant Default  |  Sens 0.35"),
                                    TextFont {
                                        font_size: FontSize::Px(12.0),
                                        ..default()
                                    },
                                    TextColor(COLOR_SECONDARY),
                                    PauseTelemetryText,
                                ));
                            });

                        inner.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(1.0),
                                margin: UiRect::vertical(Val::Px(18.0)),
                                ..default()
                            },
                            BackgroundColor(COLOR_OUTLINE),
                        ));

                        inner
                            .spawn(Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(9.0),
                                ..default()
                            })
                            .with_children(|actions| {
                                spawn_pause_btn(
                                    actions,
                                    "RESUME (ESC)",
                                    PauseAction::Resume,
                                    PauseButtonKind::Primary,
                                    COLOR_ON_SURFACE,
                                );
                                spawn_pause_btn(
                                    actions,
                                    "RESTART SESSION",
                                    PauseAction::Restart,
                                    PauseButtonKind::Secondary,
                                    COLOR_ON_SURFACE,
                                );
                                spawn_pause_btn(
                                    actions,
                                    "CHANGE TRAINING MODE",
                                    PauseAction::Setup,
                                    PauseButtonKind::Secondary,
                                    COLOR_ON_SURFACE,
                                );
                                spawn_pause_btn(
                                    actions,
                                    "LOADOUT & SENSITIVITY",
                                    PauseAction::Profiles,
                                    PauseButtonKind::Secondary,
                                    COLOR_ON_SURFACE,
                                );
                                spawn_pause_btn(
                                    actions,
                                    "SETTINGS",
                                    PauseAction::Settings,
                                    PauseButtonKind::Secondary,
                                    COLOR_ON_SURFACE,
                                );
                                spawn_pause_btn(
                                    actions,
                                    "MAIN MENU",
                                    PauseAction::MainMenu,
                                    PauseButtonKind::Destructive,
                                    COLOR_ERROR,
                                );
                            });
                    });
                });
        });
}

fn spawn_pause_btn(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: PauseAction,
    kind: PauseButtonKind,
    text_color: Color,
) {
    let visual = PauseButtonVisual::new(kind);
    let (bg, border) = visual.colors(PauseBtnState::Idle);
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(42.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(5.0)),
                ..default()
            },
            RelativeCursorPosition::default(),
            BackgroundColor(bg),
            BorderColor::all(border),
            action,
            visual,
        ))
        .with_children(|btn| {
            btn.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(text_color),
            ));
        });
}

pub(super) fn on_enter_paused_ui(
    mut cam_q: Query<&mut Camera, With<PauseUiCamera>>,
    mut root_q: Query<&mut Visibility, With<PauseOverlayRoot>>,
    mut btn_q: Query<(
        &mut PauseButtonVisual,
        &mut RelativeCursorPosition,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    for mut cam in &mut cam_q {
        if !cam.is_active {
            cam.is_active = true;
        }
    }
    for mut vis in &mut root_q {
        if *vis != Visibility::Visible {
            *vis = Visibility::Visible;
        }
    }
    for (mut visual, mut rel, mut bg, mut border) in &mut btn_q {
        visual.state = PauseBtnState::Idle;
        visual.was_pressed = false;
        rel.cursor_over = false;
        let (idle_bg, idle_border) = visual.colors(PauseBtnState::Idle);
        bg.0 = idle_bg;
        *border = BorderColor::all(idle_border);
    }
    redraw.write(RequestRedraw);
}

pub(super) fn on_exit_paused_ui(
    mut cam_q: Query<&mut Camera, With<PauseUiCamera>>,
    mut root_q: Query<&mut Visibility, With<PauseOverlayRoot>>,
) {
    for mut vis in &mut root_q {
        if *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
    }
    for mut cam in &mut cam_q {
        if cam.is_active {
            cam.is_active = false;
        }
    }
}

fn format_remaining_clock(remaining_secs: f32) -> (u64, u64) {
    let total = remaining_secs.max(0.0).ceil() as u64;
    (total / 60, total % 60)
}

type PauseBannerTextFilter = (
    With<PauseRoutineBannerText>,
    Without<PauseProgressText>,
    Without<PauseTelemetryText>,
);
type PauseProgressTextFilter = (
    With<PauseProgressText>,
    Without<PauseRoutineBannerText>,
    Without<PauseTelemetryText>,
);
type PauseTelemetryTextFilter = (
    With<PauseTelemetryText>,
    Without<PauseRoutineBannerText>,
    Without<PauseProgressText>,
);

#[allow(clippy::too_many_arguments)]
pub(super) fn sync_pause_overlay_texts(
    app_state: Res<State<AppState>>,
    session: Res<SessionData>,
    profiles: Res<ProfileManager>,
    routine_run: Res<RoutineRunState>,
    mut banner_q: Query<&mut Visibility, With<PauseRoutineBanner>>,
    mut banner_text_q: Query<&mut Text, PauseBannerTextFilter>,
    mut progress_q: Query<&mut Text, PauseProgressTextFilter>,
    mut telemetry_q: Query<&mut Text, PauseTelemetryTextFilter>,
    mut initialized: Local<bool>,
    mut buf: Local<String>,
) {
    if !app_state.is_changed()
        && !session.is_changed()
        && !profiles.is_changed()
        && !routine_run.is_changed()
        && *initialized
    {
        return;
    }
    *initialized = true;

    let banner = routine_run.active_step_banner();
    let banner_vis = if banner.is_some() {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut vis in &mut banner_q {
        if *vis != banner_vis {
            *vis = banner_vis;
        }
    }
    if let Some(ref banner_str) = banner {
        for mut text in &mut banner_text_q {
            if text.0 != *banner_str {
                text.0.clear();
                text.0.push_str(banner_str);
            }
        }
    }

    let remaining = (session.duration_secs - session.elapsed_secs).max(0.0);
    let (mins, secs) = format_remaining_clock(remaining);
    let acc = session.primary_accuracy_percent();
    buf.clear();
    match session.mode {
        TrainingMode::Tracking => {
            let _ = write!(
                &mut buf,
                "{mins:02}:{secs:02} remaining  |  {acc:.1}% On Target  |  {} pts",
                session.score
            );
        }
        TrainingMode::HpTracking => {
            let _ = write!(
                &mut buf,
                "{mins:02}:{secs:02} remaining  |  {} Kills  |  {acc:.1}% On Target",
                session.hits
            );
        }
        _ => {
            let _ = write!(
                &mut buf,
                "{mins:02}:{secs:02} remaining  |  {} Hits  |  {acc:.1}% Acc",
                session.hits
            );
        }
    }
    for mut text in &mut progress_q {
        if text.0 != *buf {
            text.0.clear();
            text.0.push_str(&buf);
        }
    }

    buf.clear();
    if let Some(active) = profiles.active_profile() {
        if active.use_direct_cm360 || active.game_id == GameId::GenericCm360 {
            let _ = write!(&mut buf, "{}  |  {:.2} cm/360", active.name, active.cm_360);
        } else {
            let _ = write!(
                &mut buf,
                "{}  |  Sens {:.4} ({:.1} cm)",
                active.name, active.game_sensitivity, active.cm_360
            );
        }
    } else {
        buf.push_str("Default Profile");
    }
    for mut text in &mut telemetry_q {
        if text.0 != *buf {
            text.0.clear();
            text.0.push_str(&buf);
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn handle_pause_buttons(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut btns_q: Query<(
        &RelativeCursorPosition,
        &PauseAction,
        &mut PauseButtonVisual,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut bridge: ResMut<UiBridge>,
    profiles: Res<ProfileManager>,
    routines: Res<RoutineManager>,
    mut training_cfg: ResMut<SessionConfig>,
    mut routine_run: ResMut<RoutineRunState>,
    mut session_data: ResMut<SessionData>,
    mut next_state: ResMut<NextState<AppState>>,
    mut redraw: MessageWriter<RequestRedraw>,
    mut ui_sfx: MessageWriter<UiSfxEvent>,
) {
    let left_just_pressed = mouse_buttons.just_pressed(MouseButton::Left);
    let left_pressed = mouse_buttons.pressed(MouseButton::Left);
    let left_just_released = mouse_buttons.just_released(MouseButton::Left);
    let mut triggered: Option<PauseAction> = None;

    for (rel, action, mut visual, mut bg, mut border) in &mut btns_q {
        let hovered = rel.cursor_over;
        if left_just_pressed && hovered {
            visual.was_pressed = true;
        } else if left_just_released {
            if visual.was_pressed && hovered && triggered.is_none() {
                triggered = Some(*action);
            }
            visual.was_pressed = false;
        } else if !left_pressed {
            visual.was_pressed = false;
        }

        let next_state_vis = if hovered && visual.was_pressed && left_pressed {
            PauseBtnState::Pressed
        } else if hovered {
            PauseBtnState::Hovered
        } else {
            PauseBtnState::Idle
        };

        if visual.state != next_state_vis {
            visual.state = next_state_vis;
            let (next_bg, next_border) = visual.colors(next_state_vis);
            bg.0 = next_bg;
            *border = BorderColor::all(next_border);
        }
    }

    let Some(action) = triggered else {
        return;
    };

    match action {
        PauseAction::Resume => {
            bridge.profiles_from_pause = false;
            bridge.setup_from_pause = false;
            bridge.settings_from_pause = false;
            ui_sfx.write(UiSfxEvent(UiSfxKind::Launch));
            next_state.set(AppState::Training);
            redraw.write(RequestRedraw);
        }
        PauseAction::Restart => {
            restart_training_session(
                AppState::Paused,
                &mut bridge,
                profiles.as_ref(),
                routines.as_ref(),
                &mut training_cfg,
                &mut routine_run,
                &mut session_data,
                &mut next_state,
                &mut redraw,
                &mut ui_sfx,
            );
        }
        PauseAction::Setup => {
            ui_sfx.write(UiSfxEvent(UiSfxKind::Click));
            open_training_setup_screen(AppState::Paused, &mut bridge, &mut next_state, &mut redraw);
        }
        PauseAction::Profiles => {
            ui_sfx.write(UiSfxEvent(UiSfxKind::Click));
            open_profiles_screen(
                AppState::Paused,
                &mut bridge,
                profiles.as_ref(),
                &mut next_state,
                &mut redraw,
            );
        }
        PauseAction::Settings => {
            ui_sfx.write(UiSfxEvent(UiSfxKind::Click));
            open_settings_screen(AppState::Paused, &mut bridge, &mut next_state, &mut redraw);
        }
        PauseAction::MainMenu => {
            ui_sfx.write(UiSfxEvent(UiSfxKind::Click));
            return_to_main_menu(
                &mut bridge,
                &mut training_cfg,
                &mut routine_run,
                &mut session_data,
                &mut next_state,
                &mut redraw,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce as _;

    #[test]
    fn pause_overlay_starts_hidden_and_toggles_cleanly() {
        let mut app = App::new();
        app.add_message::<RequestRedraw>();
        app.add_systems(Startup, spawn_pause_overlay);
        app.update();

        let (cam, cam_entity) = {
            let mut q = app
                .world_mut()
                .query_filtered::<(&Camera, Entity), With<PauseUiCamera>>();
            let (c, e) = q.single(app.world()).expect("PauseUiCamera exists");
            (c.clone(), e)
        };
        assert_eq!(cam.order, -1);
        assert!(!cam.is_active);

        let (root_vis, target_cam) = {
            let mut q = app
                .world_mut()
                .query_filtered::<(&Visibility, &UiTargetCamera), With<PauseOverlayRoot>>();
            let (v, t) = q.single(app.world()).expect("PauseOverlayRoot exists");
            (*v, t.0)
        };
        assert_eq!(root_vis, Visibility::Hidden);
        assert_eq!(target_cam, cam_entity);

        let mut actions_q = app.world_mut().query::<&PauseAction>();
        assert_eq!(actions_q.iter(app.world()).count(), 6);

        let _ = app.world_mut().run_system_once(on_enter_paused_ui);
        let cam_active = app
            .world_mut()
            .query_filtered::<&Camera, With<PauseUiCamera>>()
            .single(app.world())
            .expect("camera")
            .is_active;
        let root_vis = *app
            .world_mut()
            .query_filtered::<&Visibility, With<PauseOverlayRoot>>()
            .single(app.world())
            .expect("root");
        assert!(cam_active);
        assert_eq!(root_vis, Visibility::Visible);

        let _ = app.world_mut().run_system_once(on_exit_paused_ui);
        let cam_active = app
            .world_mut()
            .query_filtered::<&Camera, With<PauseUiCamera>>()
            .single(app.world())
            .expect("camera")
            .is_active;
        let root_vis = *app
            .world_mut()
            .query_filtered::<&Visibility, With<PauseOverlayRoot>>()
            .single(app.world())
            .expect("root");
        assert!(!cam_active);
        assert_eq!(root_vis, Visibility::Hidden);
    }
}
