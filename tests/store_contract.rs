mod support;

use chrono::NaiveDate;
use shiftgrid::domain::{RosterStatus, Shift, Strategy};
use shiftgrid::store::{self, NewRoster};
use support::*;

fn month() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
}

fn new_roster(name: &str) -> NewRoster<'_> {
    NewRoster {
        month: month(),
        strategy: Strategy::Balanced,
        name,
        status: RosterStatus::Draft,
        actor: "Test Manager",
        notes: "",
    }
}

#[tokio::test]
async fn generation_persists_entries_metrics_and_an_event() {
    let app = TestApp::new().await;
    let id = store::generate_roster(&app.pool, new_roster("December"))
        .await
        .expect("roster generates");

    let detail = store::roster_detail(&app.pool, id).await.unwrap();
    assert_eq!(detail.roster.status, RosterStatus::Draft);
    assert_eq!(detail.roster.month, month());
    assert_eq!(detail.entries.len(), 4 * 31, "one entry per agent per day");
    assert_eq!(detail.metrics.gap_count, 0);
    assert!(detail.metrics.coverage_pct >= 100.0);
    assert_eq!(detail.coverage.len(), 31 * 2, "coverage cell per process per day");

    let events = app
        .scalar_i64(&format!(
            "SELECT COUNT(*) FROM events WHERE roster_id = {id} AND kind = 'generate'"
        ))
        .await;
    assert_eq!(events, 1);

    app.cleanup().await;
}

#[tokio::test]
async fn status_changes_and_publish_time_are_persisted() {
    let app = TestApp::new().await;
    let id = store::generate_roster(&app.pool, new_roster("December"))
        .await
        .unwrap();

    for next in [
        RosterStatus::InReview,
        RosterStatus::Approved,
        RosterStatus::Published,
    ] {
        store::update_status(&app.pool, id, next, "Aisha Verma")
            .await
            .unwrap();
        let roster = store::get_roster(&app.pool, id).await.unwrap();
        assert_eq!(roster.status, next);
    }
    let roster = store::get_roster(&app.pool, id).await.unwrap();
    assert!(roster.published_at.is_some(), "publish stamps a timestamp");

    let events = app
        .scalar_i64(&format!("SELECT COUNT(*) FROM events WHERE roster_id = {id}"))
        .await;
    assert_eq!(events, 4, "generate + three transitions");

    app.cleanup().await;
}

#[tokio::test]
async fn clone_copies_entries_and_records_the_parent() {
    let app = TestApp::new().await;
    let id = store::generate_roster(&app.pool, new_roster("December"))
        .await
        .unwrap();
    let clone = store::clone_roster(&app.pool, id, "Aisha Verma", None)
        .await
        .unwrap();

    let original = store::roster_detail(&app.pool, id).await.unwrap();
    let copy = store::roster_detail(&app.pool, clone).await.unwrap();
    assert_eq!(copy.roster.status, RosterStatus::Draft);
    assert_eq!(copy.roster.parent_id, Some(id));
    assert_eq!(copy.entries.len(), original.entries.len());
    assert_eq!(copy.roster.month, original.roster.month);
    assert_ne!(copy.roster.version, original.roster.version);

    app.cleanup().await;
}

#[tokio::test]
async fn repair_turns_leave_into_leave_days_and_refills_the_gap() {
    let app = TestApp::new().await;
    let id = store::generate_roster(&app.pool, new_roster("December"))
        .await
        .unwrap();
    let before = store::roster_detail(&app.pool, id).await.unwrap();
    let working_before = before
        .entries
        .iter()
        .filter(|e| e.status == shiftgrid::domain::DayStatus::Working)
        .count();

    app.exec(&format!(
        "INSERT INTO leaves (employee_id, start_date, end_date, kind, status)
         VALUES ({ASHA}, '2026-12-14', '2026-12-15', 'planned_leave', 'approved')"
    ))
    .await;

    let repaired = store::repair_roster(&app.pool, id, "Aisha Verma")
        .await
        .unwrap();
    let leave_days = repaired
        .entries
        .iter()
        .filter(|e| e.employee_id == ASHA && e.date >= month() && e.status == shiftgrid::domain::DayStatus::Leave)
        .count();
    assert!(leave_days >= 1, "leave is written onto the plan");
    for day in [
        NaiveDate::from_ymd_opt(2026, 12, 14).unwrap(),
        NaiveDate::from_ymd_opt(2026, 12, 15).unwrap(),
    ] {
        assert!(
            repaired
                .entries
                .iter()
                .all(|e| !(e.employee_id == ASHA && e.date == day && e.status == shiftgrid::domain::DayStatus::Working)),
            "approved leave cannot stay a working shift on {day}"
        );
    }
    assert_eq!(repaired.metrics.gap_count, 0, "{:#?}", repaired.issues);
    let working_after = repaired
        .entries
        .iter()
        .filter(|e| e.status == shiftgrid::domain::DayStatus::Working)
        .count();
    assert_eq!(
        working_after, working_before,
        "coverage is refilled after the leave"
    );

    app.cleanup().await;
}

#[tokio::test]
async fn compare_returns_both_rosters_with_their_entries() {
    let app = TestApp::new().await;
    let a = store::generate_roster(&app.pool, new_roster("December"))
        .await
        .unwrap();
    let b = store::clone_roster(&app.pool, a, "Aisha Verma", Some("Copy".into()))
        .await
        .unwrap();

    let (left, right) = store::compare_rosters(&app.pool, a, b).await.unwrap();
    assert_eq!(left.roster.id, a);
    assert_eq!(right.roster.id, b);
    assert_eq!(left.entries.len(), right.entries.len());

    app.cleanup().await;
}

#[tokio::test]
async fn load_org_reads_process_shift_windows() {
    let app = TestApp::new().await;
    app.exec("UPDATE processes SET shift = 'morning' WHERE id = 1")
        .await;

    let org = store::load_org(&app.pool).await.unwrap();
    let morning = org.processes.iter().find(|p| p.id == 1).unwrap();
    assert_eq!(morning.shift, Some(Shift::Morning));
    let evening = org.processes.iter().find(|p| p.id == 2).unwrap();
    assert_eq!(evening.shift, None);

    app.cleanup().await;
}
