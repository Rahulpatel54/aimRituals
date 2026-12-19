pub mod history;
pub mod metrics;

use bevy::prelude::*;

use crate::app::states::AppState;
use crate::training::SessionRecordSet;
use crate::training::session::{SessionCompletedEvent, SessionData};
use history::{SavedSessionRecord, SessionHistory};
use metrics::{PersonalBestInfo, SessionComparison};

/// Latest completed session report (comparison + PB status) displayed on `AppState::Results`.
#[derive(Resource, Debug, Default, Clone)]
pub struct LatestSessionReport {
    pub record: Option<SavedSessionRecord>,
    pub comparison: Option<SessionComparison>,
    pub personal_best: Option<PersonalBestInfo>,
    pub save_error: Option<String>,
}

/// Phase 6 plugin subscribing to session completion events, computing analytics, and persisting history.
pub struct StatisticsPlugin;

impl Plugin for StatisticsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(SessionHistory::load_default())
            .init_resource::<LatestSessionReport>()
            .add_systems(
                Update,
                (
                    record_completed_session
                        .in_set(SessionRecordSet)
                        .run_if(on_message::<SessionCompletedEvent>),
                    poll_latest_session_save_error
                        .run_if(in_state(AppState::Results))
                        .run_if(|r: Res<LatestSessionReport>| {
                            r.save_error.is_none() && r.record.is_some()
                        }),
                ),
            );
    }
}

fn poll_latest_session_save_error(
    io_worker: Option<Res<crate::BackgroundIoWorker>>,
    mut report: ResMut<LatestSessionReport>,
) {
    let Some(worker) = io_worker.as_deref() else {
        return;
    };
    let Some(session_id) = report.record.as_ref().map(|r| r.session_id.as_str()) else {
        return;
    };
    let key = format!("session:{session_id}");
    if let Some(err) = worker.take_keyed_error(&key) {
        report.save_error = Some(err);
    }
}

fn record_completed_session(
    mut events: MessageReader<SessionCompletedEvent>,
    session: Res<SessionData>,
    io_worker: Option<Res<crate::BackgroundIoWorker>>,
    mut history: ResMut<SessionHistory>,
    mut report: ResMut<LatestSessionReport>,
) {
    let mut processed = false;
    for _ev in events.read() {
        processed = true;
    }
    if !processed {
        return;
    }

    let (record, comparison, personal_best, save_error) =
        history.record_session_with_worker(&session, io_worker.as_deref());
    *report = LatestSessionReport {
        record: Some(record),
        comparison,
        personal_best: Some(personal_best),
        save_error,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poll_latest_session_save_error_surfaces_background_session_failure() {
        let mut app = App::new();
        let worker = crate::BackgroundIoWorker::new();
        worker.enqueue_keyed("session:sess-test-42", || {
            Err("disk write denied".to_string())
        });
        worker.flush();

        let rec_session = SessionData {
            mode: crate::training::session::TrainingMode::Gridshot,
            ..Default::default()
        };
        let mut rec = SavedSessionRecord::from_session_data(&rec_session, 1_700_000_000, 42);
        rec.session_id = "sess-test-42".to_string();

        app.insert_resource(worker)
            .insert_resource(LatestSessionReport {
                record: Some(rec),
                comparison: None,
                personal_best: None,
                save_error: None,
            })
            .add_systems(Update, poll_latest_session_save_error);

        app.update();
        let report = app.world().resource::<LatestSessionReport>();
        assert_eq!(report.save_error.as_deref(), Some("disk write denied"));
    }
}
