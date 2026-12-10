use crate::application::commands::{AllDoneUjianCommand, AllDoneUjianCommandHandler};
use chrono_tz::Tz;
use sqlx::MySqlPool;
use std::time::Duration;
use tokio::task::JoinHandle;
use unpak_cbt_common::application::messaging::dispatch_command;
use unpak_cbt_common::presentation::SignalRHub;

/// Background worker mirroring `UpdateStatusUjianBackgroundJob` (runs every 5 seconds).
/// Fixed C# fatal bug: catches and logs all errors cleanly instead of crashing the host process.
pub fn spawn_update_status_ujian_worker(
    pool: MySqlPool,
    signalr_hub: SignalRHub,
    timezone: Tz,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let handler = AllDoneUjianCommandHandler::new(pool, signalr_hub, timezone);
        let mut interval = tokio::time::interval(Duration::from_secs(5));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            interval.tick().await;
            match dispatch_command(&handler, AllDoneUjianCommand).await {
                Ok(affected) if affected > 0 => {
                    tracing::info!(
                        affected,
                        "UpdateStatusUjianBackgroundJob marked expired exams as done"
                    );
                }
                Ok(_) => {}
                Err(err) => {
                    tracing::error!(
                        error = %err,
                        "UpdateStatusUjianBackgroundJob tick failed (continuing safely)"
                    );
                }
            }
        }
    })
}
