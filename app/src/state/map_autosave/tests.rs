use std::time::Duration;

use tokio::time::Instant;

use super::*;

fn secs(value: f64) -> Duration {
    Duration::from_secs_f64(value)
}

/// O autosave da versão 4 com a revisão 1 já vencida e a caminho.
fn saving_revision_one(start: Instant) -> (MapAutosave, SaveJob) {
    let mut autosave = MapAutosave::new(4, 0);
    autosave.edited(1, start);
    let job = autosave.due(start + SAVE_DELAY).expect("due after 2 s");
    (autosave, job)
}

/// A tentativa marcada de um `Failed`; outro estado, `None`.
fn scheduled_retry(status: SaveStatus) -> Option<(RetryPlan, FailReason)> {
    match status {
        SaveStatus::Failed {
            retry: Some(plan),
            reason,
        } => Some((plan, reason)),
        _ => None,
    }
}

#[test]
fn a_fresh_autosave_is_saved_and_clean_with_nothing_due() {
    let start = Instant::now();
    let mut autosave = MapAutosave::new(3, 7);
    assert_eq!(autosave.status(), SaveStatus::Saved);
    assert!(autosave.is_clean());
    assert_eq!(autosave.due(start + secs(60.0)), None);
}

#[test]
fn each_edit_pushes_the_deadline_two_seconds_after_it() {
    let start = Instant::now();
    let mut autosave = MapAutosave::new(3, 0);
    autosave.edited(1, start);
    autosave.edited(2, start + secs(1.0));
    assert_eq!(autosave.status(), SaveStatus::Pending);
    assert_eq!(autosave.due(start + secs(2.5)), None);
    let job = autosave.due(start + secs(3.0));
    assert_eq!(
        job,
        Some(SaveJob {
            revision: 2,
            doc_version: 3
        })
    );
    assert_eq!(autosave.status(), SaveStatus::Saving);
}

#[test]
fn nothing_else_is_due_while_a_save_is_on_its_way() {
    let start = Instant::now();
    let (mut autosave, _) = saving_revision_one(start);
    autosave.edited(2, start + secs(3.0));
    assert_eq!(autosave.due(start + secs(10.0)), None);
    assert_eq!(autosave.status(), SaveStatus::Saving);
}

#[test]
fn a_confirmed_save_keeps_the_new_doc_version_and_is_clean() {
    let start = Instant::now();
    let (mut autosave, job) = saving_revision_one(start);
    autosave.saved(job, 5, start + secs(3.0));
    assert_eq!(autosave.status(), SaveStatus::Saved);
    assert!(autosave.is_clean());
    assert_eq!(autosave.doc_version(), 5);
}

#[test]
fn an_edit_during_the_save_waits_its_own_deadline_with_the_new_version() {
    let start = Instant::now();
    let (mut autosave, job) = saving_revision_one(start);
    autosave.edited(3, start + secs(2.5));
    autosave.saved(job, 5, start + secs(3.0));
    assert_eq!(autosave.status(), SaveStatus::Pending);
    assert!(!autosave.is_clean());
    assert_eq!(autosave.due(start + secs(4.0)), None);
    let next = autosave
        .due(start + secs(4.5))
        .expect("due 2 s after the edit");
    assert_eq!(
        next,
        SaveJob {
            revision: 3,
            doc_version: 5
        }
    );
}

#[test]
fn offline_retries_after_five_fifteen_then_thirty_seconds_and_stays_at_thirty() {
    let start = Instant::now();
    let (mut autosave, mut job) = saving_revision_one(start);
    let mut now = start + SAVE_DELAY;
    for expected in [5.0, 15.0, 30.0, 30.0] {
        autosave.failed(job, &LibraryFailure::Offline, now);
        let (plan, reason) = scheduled_retry(autosave.status()).expect("a retry");
        assert_eq!(reason, FailReason::Offline);
        assert_eq!(
            (plan.at - now, plan.after),
            (secs(expected), secs(expected))
        );
        assert_eq!(autosave.due(plan.at - secs(0.1)), None);
        now = plan.at;
        job = autosave.due(now).expect("the retry is due");
    }
}

#[test]
fn a_save_after_failures_resets_the_backoff() {
    let start = Instant::now();
    let (mut autosave, job) = saving_revision_one(start);
    autosave.failed(job, &LibraryFailure::Unexpected, start);
    let second = autosave.due(start + secs(5.0)).unwrap();
    autosave.failed(second, &LibraryFailure::Unexpected, start);
    let retry = autosave.due(start + secs(15.0)).unwrap();
    autosave.saved(retry, 6, start + secs(15.0));
    autosave.edited(2, start + secs(20.0));
    let job = autosave.due(start + secs(22.0)).unwrap();
    autosave.failed(job, &LibraryFailure::Offline, start + secs(22.0));
    let (plan, _) = scheduled_retry(autosave.status()).expect("a retry");
    assert_eq!(plan.after, secs(5.0));
}

#[test]
fn an_unexpected_answer_is_a_server_failure_with_a_retry() {
    let start = Instant::now();
    let (mut autosave, job) = saving_revision_one(start);
    autosave.failed(job, &LibraryFailure::Unexpected, start);
    assert!(matches!(
        autosave.status(),
        SaveStatus::Failed {
            retry: Some(_),
            reason: FailReason::Server
        }
    ));
}

#[test]
fn an_edit_while_a_retry_is_scheduled_keeps_the_retry_time() {
    let start = Instant::now();
    let (mut autosave, job) = saving_revision_one(start);
    autosave.failed(job, &LibraryFailure::Offline, start);
    autosave.edited(2, start + secs(4.0));
    assert_eq!(
        autosave.due(start + secs(5.0)).map(|job| job.revision),
        Some(2)
    );
}

#[test]
fn retry_now_makes_the_save_due_at_once() {
    let start = Instant::now();
    let (mut autosave, job) = saving_revision_one(start);
    autosave.failed(job, &LibraryFailure::Offline, start);
    autosave.retry_now(start + secs(1.0));
    assert_eq!(
        autosave.due(start + secs(1.0)).map(|job| job.revision),
        Some(1)
    );
}

#[test]
fn a_conflict_stops_and_later_edits_change_nothing() {
    let start = Instant::now();
    let (mut autosave, job) = saving_revision_one(start);
    let after = autosave.failed(job, &LibraryFailure::VersionConflict, start);
    assert_eq!(after, AfterFailure::Continue);
    autosave.edited(2, start + secs(1.0));
    autosave.retry_now(start + secs(1.0));
    assert_eq!(autosave.status(), SaveStatus::Stopped(StopReason::Conflict));
    assert_eq!(autosave.due(start + secs(60.0)), None);
    assert_eq!(autosave.latest_revision(), 1);
}

#[test]
fn a_missing_map_stops_as_gone() {
    let start = Instant::now();
    let (mut autosave, job) = saving_revision_one(start);
    autosave.failed(job, &LibraryFailure::NotFound, start);
    assert_eq!(autosave.status(), SaveStatus::Stopped(StopReason::Gone));
}

#[test]
fn a_stop_with_unsaved_changes_is_not_clean() {
    let start = Instant::now();
    let (mut autosave, job) = saving_revision_one(start);
    autosave.failed(job, &LibraryFailure::VersionConflict, start);
    assert!(!autosave.is_clean());
}

#[test]
fn too_large_has_no_retry_until_the_next_edit() {
    let start = Instant::now();
    let (mut autosave, job) = saving_revision_one(start);
    autosave.failed(job, &LibraryFailure::DocumentTooLarge, start);
    assert_eq!(
        autosave.status(),
        SaveStatus::Failed {
            retry: None,
            reason: FailReason::TooLarge
        }
    );
    assert_eq!(autosave.due(start + secs(600.0)), None);
    autosave.edited(2, start + secs(10.0));
    assert_eq!(autosave.status(), SaveStatus::Pending);
    assert_eq!(
        autosave.due(start + secs(12.0)).map(|job| job.revision),
        Some(2)
    );
}

#[test]
fn a_refused_token_asks_to_end_the_session() {
    let start = Instant::now();
    let (mut autosave, job) = saving_revision_one(start);
    let after = autosave.failed(job, &LibraryFailure::Unauthenticated, start);
    assert_eq!(after, AfterFailure::SessionExpired);
    assert!(!autosave.is_clean());
}
