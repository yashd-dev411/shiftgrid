mod support;

use axum::http::StatusCode;
use serde_json::json;
use support::*;

#[tokio::test]
async fn health_and_org_expose_the_configuration() {
    let app = TestApp::new().await;

    let health = app.get("/api/health").await;
    assert_eq!(health.status, StatusCode::OK);
    assert_eq!(health.json()["ok"], true);
    assert_eq!(health.json()["employees"], 5);

    let org = app.get("/api/org").await;
    assert_eq!(org.status, StatusCode::OK);
    let body = org.json();
    assert_eq!(body["processes"].as_array().unwrap().len(), 2);
    assert!(body["processes"][0]["shift"].is_null(), "seed leaves shift unset");
    assert_eq!(body["assignments"].as_array().unwrap().len(), 4);

    app.cleanup().await;
}

#[tokio::test]
async fn generated_plan_covers_every_open_shift() {
    let app = TestApp::new().await;
    let id = generate(&app).await;

    let res = app.get(&format!("/api/rosters/{id}")).await;
    assert_eq!(res.status, StatusCode::OK);
    let detail = res.json();
    assert_eq!(detail["roster"]["status"], "draft");
    assert_eq!(detail["roster"]["month"], "2026-12-01");
    assert_eq!(detail["metrics"]["gapCount"], 0, "{:#}", detail["issues"]);
    assert!(detail["metrics"]["coveragePct"].as_f64().unwrap() >= 100.0);

    let entries = detail["entries"].as_array().unwrap();
    assert_eq!(entries.len() % 31, 0, "one entry per agent per day");
    assert_eq!(entries.len() / 31, 4, "four rostered agents");

    app.cleanup().await;
}

#[tokio::test]
async fn approval_journey_enforces_roles_and_transitions() {
    let app = TestApp::new().await;
    let id = generate(&app).await;
    let uri = format!("/api/rosters/{id}/status");

    let submit = app.post_as(&uri, ASHA, json!({ "action": "submit" })).await;
    assert_eq!(submit.status, StatusCode::OK, "{}", submit.text());
    assert_eq!(submit.json()["roster"]["status"], "in_review");

    let agent_approve = app.post_as(&uri, ASHA, json!({ "action": "approve" })).await;
    assert_eq!(agent_approve.status, StatusCode::FORBIDDEN);

    let approve = app.post_as(&uri, MANAGER_ID, json!({ "action": "approve" })).await;
    assert_eq!(approve.status, StatusCode::OK, "{}", approve.text());
    assert_eq!(approve.json()["roster"]["status"], "approved");

    let publish = app.post_as(&uri, MANAGER_ID, json!({ "action": "publish" })).await;
    assert_eq!(publish.status, StatusCode::OK, "{}", publish.text());
    assert_eq!(publish.json()["roster"]["status"], "published");

    let archive = app.post_as(&uri, MANAGER_ID, json!({ "action": "archive" })).await;
    assert_eq!(archive.status, StatusCode::OK, "{}", archive.text());
    assert_eq!(archive.json()["roster"]["status"], "archived");

    let unknown = app.post_as(&uri, MANAGER_ID, json!({ "action": "teleport" })).await;
    assert_eq!(unknown.status, StatusCode::BAD_REQUEST);

    app.cleanup().await;
}

#[tokio::test]
async fn archived_rosters_reject_every_edit() {
    let app = TestApp::new().await;
    let id = generate(&app).await;
    let uri = format!("/api/rosters/{id}/status");
    app.post_as(&uri, MANAGER_ID, json!({ "action": "archive" }))
        .await;

    let edit = app
        .patch(
            &format!("/api/rosters/{id}/entries"),
            json!({
                "employeeId": ASHA, "date": "2026-12-09",
                "status": "working", "brandId": 1, "processId": 1
            }),
        )
        .await;
    assert_eq!(edit.status, StatusCode::CONFLICT);
    assert_eq!(edit.error(), "archived rosters are read-only");

    app.cleanup().await;
}

#[tokio::test]
async fn entry_edits_validate_brand_process_and_assignment() {
    let app = TestApp::new().await;
    let id = generate(&app).await;
    let uri = format!("/api/rosters/{id}/entries");

    let cross_brand = app
        .patch(
            &uri,
            json!({
                "employeeId": ASHA, "date": "2026-12-09",
                "status": "working", "brandId": 1, "processId": 2
            }),
        )
        .await;
    assert_eq!(cross_brand.status, StatusCode::BAD_REQUEST);
    assert!(cross_brand.error().contains("process"));

    app.exec("INSERT INTO employees (id, name, email, pod_id, role, shift, joined_on) VALUES (99, 'Unaimed', 'e99@example.test', 1, 'agent', 'general', '2025-01-06')")
        .await;
    let unassigned = app
        .patch(
            &uri,
            json!({
                "employeeId": 99, "date": "2026-12-09",
                "status": "working", "brandId": 1, "processId": 1
            }),
        )
        .await;
    assert_eq!(unassigned.status, StatusCode::BAD_REQUEST);
    assert!(unassigned.error().contains("assignment"));

    let ok = app
        .patch(
            &uri,
            json!({
                "employeeId": ASHA, "date": "2026-12-09",
                "status": "working", "brandId": 1, "processId": 1, "note": "swapped"
            }),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.text());

    let detail = app.get(&format!("/api/rosters/{id}")).await.json();
    let entry = detail["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["employeeId"] == ASHA && e["date"] == "2026-12-09")
        .expect("edited entry present");
    assert_eq!(entry["status"], "working");
    assert_eq!(entry["brandId"], 1);

    app.cleanup().await;
}

#[tokio::test]
async fn a_third_brand_assignment_is_refused() {
    let app = TestApp::new().await;
    let asha_second = app
        .post(
            "/api/assignments",
            json!({ "employeeId": ASHA, "brandId": 2, "processId": 2, "isPrimary": false }),
        )
        .await;
    assert_eq!(asha_second.status, StatusCode::OK, "{}", asha_second.text());

    let brand3 = app
        .post(
            "/api/brands",
            json!({ "name": "Gamma", "code": "GAM", "podId": 1, "color": "#123456", "calendar": "weekdays" }),
        )
        .await;
    assert_eq!(brand3.status, StatusCode::OK, "{}", brand3.text());

    let third = app
        .post(
            "/api/assignments",
            json!({ "employeeId": ASHA, "brandId": 3, "processId": null, "isPrimary": false }),
        )
        .await;
    assert_eq!(third.status, StatusCode::CONFLICT);
    assert_eq!(third.error(), "an employee can be aligned to at most two brands");

    app.cleanup().await;
}

#[tokio::test]
async fn process_shift_window_round_trips_through_the_api() {
    let app = TestApp::new().await;
    let created = app
        .post(
            "/api/processes",
            json!({
                "brandId": 2, "name": "Night desk", "code": "NIT",
                "calendar": "all_days", "minWeekday": 1, "minWeekend": 0, "minHoliday": 0,
                "shift": "evening"
            }),
        )
        .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.text());
    let pid = created.json()["id"].as_i64().unwrap();

    let org = app.get("/api/org").await.json();
    let process = org["processes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == pid)
        .expect("created process is listed");
    assert_eq!(process["shift"], "evening");

    let cleared = app
        .patch(
            &format!("/api/processes/{pid}"),
            json!({
                "brandId": 2, "name": "Night desk", "code": "NIT",
                "calendar": "all_days", "minWeekday": 1, "minWeekend": 0, "minHoliday": 0,
                "shift": null
            }),
        )
        .await;
    assert_eq!(cleared.status, StatusCode::OK, "{}", cleared.text());
    let org = app.get("/api/org").await.json();
    let process = org["processes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == pid)
        .expect("process still listed");
    assert!(process["shift"].is_null());

    app.cleanup().await;
}

#[tokio::test]
async fn exports_return_real_csv_and_xlsx() {
    let app = TestApp::new().await;
    let id = generate(&app).await;

    let csv = app.get(&format!("/api/rosters/{id}/export?format=csv")).await;
    assert_eq!(csv.status, StatusCode::OK);
    assert!(csv.content_type.starts_with("text/csv"));
    let header = csv.text().lines().next().unwrap_or_default().to_string();
    assert!(header.contains("Employee"), "{header}");

    let xlsx = app.get(&format!("/api/rosters/{id}/export?format=xlsx")).await;
    assert_eq!(xlsx.status, StatusCode::OK);
    assert!(xlsx.content_type.contains("spreadsheetml"));
    assert!(xlsx.body.starts_with(b"PK"), "xlsx is a zip container");

    app.cleanup().await;
}

#[tokio::test]
async fn compare_supports_month_and_pair_forms() {
    let app = TestApp::new().await;
    let first = generate(&app).await;

    let month = app.get("/api/rosters/compare?month=2026-12").await;
    assert_eq!(month.status, StatusCode::OK, "{}", month.text());
    assert!(!month.json().as_array().unwrap().is_empty());

    let clone = app
        .post(
            &format!("/api/rosters/{first}/clone"),
            json!({ "name": "December copy" }),
        )
        .await;
    assert_eq!(clone.status, StatusCode::OK, "{}", clone.text());
    let second = clone.json()["rosterId"].as_i64().unwrap();

    let pair = app
        .get(&format!("/api/rosters/compare?a={first}&b={second}"))
        .await;
    assert_eq!(pair.status, StatusCode::OK, "{}", pair.text());
    assert_eq!(pair.json()["a"]["roster"]["id"], first);
    assert_eq!(pair.json()["b"]["roster"]["id"], second);

    let neither = app.get("/api/rosters/compare").await;
    assert_eq!(neither.status, StatusCode::BAD_REQUEST);

    app.cleanup().await;
}

#[tokio::test]
async fn repair_keeps_the_plan_and_covers_new_leave() {
    let app = TestApp::new().await;
    let id = generate(&app).await;

    let leave = app
        .post(
            "/api/leaves",
            json!({
                "employeeId": ASHA, "startDate": "2026-12-14", "endDate": "2026-12-15",
                "kind": "planned_leave", "status": "approved"
            }),
        )
        .await;
    assert_eq!(leave.status, StatusCode::OK, "{}", leave.text());

    let repaired = app
        .post(&format!("/api/rosters/{id}/repair"), json!({}))
        .await;
    assert_eq!(repaired.status, StatusCode::OK, "{}", repaired.text());

    let detail = app.get(&format!("/api/rosters/{id}")).await.json();
    let entries = detail["entries"].as_array().unwrap();
    let leave_entries = entries
        .iter()
        .filter(|e| e["employeeId"] == ASHA && e["status"] == "leave")
        .count();
    assert!(leave_entries >= 1, "leave is written onto the plan");
    for day in ["2026-12-14", "2026-12-15"] {
        assert!(
            entries
                .iter()
                .all(|e| !(e["employeeId"] == ASHA && e["date"] == day && e["status"] == "working")),
            "approved leave cannot stay a working shift on {day}"
        );
    }
    assert_eq!(detail["metrics"]["gapCount"], 0, "{:#}", detail["issues"]);

    app.cleanup().await;
}

#[tokio::test]
async fn unknown_rosters_are_404() {
    let app = TestApp::new().await;

    let missing = app.get("/api/rosters/9999").await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);

    let missing_export = app.get("/api/rosters/9999/export?format=csv").await;
    assert_eq!(missing_export.status, StatusCode::NOT_FOUND);

    app.cleanup().await;
}

#[tokio::test]
async fn demo_reset_is_guarded_and_restores_the_seeded_workspace() {
    let closed = TestApp::new().await;
    assert_eq!(closed.get("/api/config").await.json()["demoReset"], false);
    let refused = closed.post("/api/demo/reset", json!({})).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    closed.cleanup().await;

    let app = TestApp::new().await.with_demo_reset().await;
    assert_eq!(app.get("/api/config").await.json()["demoReset"], true);

    app.exec("DELETE FROM employees WHERE id = (SELECT MAX(id) FROM employees)")
        .await;
    assert_eq!(app.scalar_i64("SELECT COUNT(*) FROM employees").await, 4);

    let reset = app.post("/api/demo/reset", json!({})).await;
    assert_eq!(reset.status, StatusCode::OK, "{}", reset.text());
    assert_eq!(reset.json()["ok"], true);

    let employees = app.scalar_i64("SELECT COUNT(*) FROM employees").await;
    assert_eq!(employees, 43, "reset reseeds the full demo org");
    assert_eq!(app.scalar_i64("SELECT COUNT(*) FROM brands").await, 23);
    assert_eq!(app.scalar_i64("SELECT COUNT(*) FROM rosters").await, 4);

    let id = generate(&app).await;
    assert!(id > 4, "plan ids restart from the seed, not the deleted rows");

    app.cleanup().await;
}
