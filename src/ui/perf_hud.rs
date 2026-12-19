//! Lightweight in-arena performance HUD and live telemetry push for History diagnostics.

use bevy::prelude::*;
use bevy::text::FontSize;

use crate::app::states::AppState;
use crate::core::performance::LivePerfStats;

use super::ipc::build_diagnostics_dto;
use super::webview::{UiBridge, WebViewState, eval_json_hook};
#[derive(Component)]
pub(super) struct ArenaPerfHudRoot;

#[derive(Component)]
pub(super) struct ArenaPerfHudText;

pub(super) fn spawn_arena_perf_hud(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(10.0),
                left: Val::Px(14.0),
                ..default()
            },
            GlobalZIndex(100),
            Visibility::Hidden,
            ArenaPerfHudRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new("FPS: --"),
                TextFont {
                    font_size: FontSize::Px(12.5),
                    ..default()
                },
                TextColor(Color::srgb_u8(226, 220, 245)),
                TextShadow {
                    offset: Vec2::new(1.0, 1.0),
                    color: Color::srgba_u8(0, 0, 0, 220),
                },
                ArenaPerfHudText,
            ));
        });
}

pub(super) fn push_perf_to_webview(
    web_state: NonSend<WebViewState>,
    app_state: Res<State<AppState>>,
    bridge: Res<UiBridge>,
    stats: Res<LivePerfStats>,
    mut json_bytes: Local<Vec<u8>>,
    mut script_buf: Local<String>,
) {
    if !bridge.page_ready || (*app_state.get() != AppState::Settings) {
        return;
    }
    if !stats.is_changed() && !app_state.is_changed() {
        return;
    }
    let Some(host) = &web_state.host else {
        return;
    };

    let diag = build_diagnostics_dto(&stats);
    eval_json_hook(
        &host.webview,
        "window.__aimritualsDiag && window.__aimritualsDiag(",
        &diag,
        &mut json_bytes,
        &mut script_buf,
        "UI diagnostics",
    );
}

pub(super) fn hide_arena_perf_hud(mut root_q: Query<&mut Visibility, With<ArenaPerfHudRoot>>) {
    for mut vis in &mut root_q {
        if *vis.as_ref() != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
    }
}

pub(super) fn sync_arena_perf_hud(
    app_state: Res<State<AppState>>,
    stats: Res<LivePerfStats>,
    mut label_buf: Local<String>,
    mut root_q: Query<&mut Visibility, With<ArenaPerfHudRoot>>,
    mut text_q: Query<&mut Text, With<ArenaPerfHudText>>,
) {
    if !stats.is_changed() && !app_state.is_changed() {
        return;
    }

    let visible = stats.format_overlay_into(&mut label_buf);
    let target_vis = if visible {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut vis in &mut root_q {
        if *vis.as_ref() != target_vis {
            *vis = target_vis;
        }
    }

    if !visible {
        return;
    }

    for mut text in &mut text_q {
        text.0.clear();
        text.0.push_str(&label_buf);
    }
}
