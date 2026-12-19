pub mod mouse;
pub mod platform;

use bevy::prelude::*;

use crate::app::states::AppState;
use mouse::{CursorCaptureState, MouseFrameInput};
use platform::windows::collect_raw_mouse_input;

/// System set for input collection so camera/gameplay systems run after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct InputCollectionSet;

/// Plugin responsible for collecting normalized raw mouse input and cursor state.
pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MouseFrameInput>()
            .init_resource::<CursorCaptureState>()
            .add_systems(OnExit(AppState::Training), clear_mouse_frame_input)
            .add_systems(
                Update,
                collect_raw_mouse_input
                    .in_set(InputCollectionSet)
                    .run_if(in_state(AppState::Training)),
            );
    }
}

fn clear_mouse_frame_input(mut frame_input: ResMut<MouseFrameInput>) {
    let zero = MouseFrameInput::default();
    if *frame_input != zero {
        *frame_input = zero;
    }
}
