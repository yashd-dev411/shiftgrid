use crate::domain::*;
use crate::export;
use crate::store::{self, NewRoster};
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub web_dir: String,
    pub demo_reset: bool,
}

struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, message: impl Into<String>) -> Self {
        ApiError {
            status,
            message: message.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(e: serde_json::Error) -> Self {
        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
    }
}

type ApiResult<T> = std::result::Result<T, ApiError>;

fn actor_id(headers: &HeaderMap) -> Option<i64> {
    headers
        .get("x-actor-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
}

async fn actor(state: &AppState, headers: &HeaderMap) -> (String, String) {
    let id = actor_id(headers);
    let name = store::actor_name(&state.pool, id)
        .await
        .unwrap_or_else(|_| "Aisha Verma".into());
    let role = store::actor_role(&state.pool, id)
        .await
        .unwrap_or_else(|_| "manager".into());
    (name, role)
}

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .route("/config", get(get_config))
        .route("/demo/reset", post(demo_reset))
        .route("/org", get(get_org))
        .route("/events", get(get_events))
        .route("/rosters", get(list_rosters))
        .route("/rosters/generate", post(generate))
        .route("/rosters/compare", get(compare))
        .route("/rosters/{id}", get(get_roster).delete(delete_roster))
        .route("/rosters/{id}/status", post(set_status))
        .route("/rosters/{id}/repair", post(repair))
        .route("/rosters/{id}/clone", post(clone))
        .route("/rosters/{id}/entries", patch(edit_entry))
        .route("/rosters/{id}/export", get(export_roster))
        .route("/insights", post(insights))
        .route("/employees", post(create_employee))
        .route("/employees/{id}", patch(update_employee))
        .route("/pods", post(create_pod))
        .route("/pods/{id}", patch(update_pod))
        .route("/brands", post(create_brand))
        .route("/brands/{id}", patch(update_brand).delete(delete_brand))
        .route("/processes", post(create_process))
        .route("/processes/{id}", patch(update_process).delete(delete_process))
        .route("/assignments", post(create_assignment))
        .route("/assignments/{id}", axum::routing::delete(delete_assignment))
        .route("/overrides", post(create_override))
        .route("/overrides/{id}", axum::routing::delete(delete_override))
        .route("/holidays", post(create_holiday))
        .route("/holidays/{id}", axum::routing::delete(delete_holiday))
        .route("/leaves", post(create_leave))
        .route("/leaves/{id}", patch(update_leave).delete(delete_leave));

    let index = format!("{}/index.html", state.web_dir);
    let spa = ServeDir::new(state.web_dir.clone()).fallback(ServeFile::new(index));

    Router::new()
        .nest("/api", api)
        .fallback_service(spa)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn health(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let agents = store::count_rows(&state.pool, "employees").await?;
    Ok(Json(json!({ "ok": true, "employees": agents })))
}

async fn get_config(State(state): State<AppState>) -> Json<Value> {
    Json(json!({ "demoReset": state.demo_reset }))
}

async fn demo_reset(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    if !state.demo_reset {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "demo reset is disabled; start the server with DEMO_RESET=1",
        ));
    }
    crate::seed::reseed(&state.pool).await?;
    let agents = store::count_rows(&state.pool, "employees").await?;
    Ok(Json(json!({ "ok": true, "employees": agents })))
}

async fn get_org(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let org = store::org_dto(&state.pool).await?;
    Ok(Json(serde_json::to_value(org)?))
}

async fn get_events(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let events = store::list_events(&state.pool, 60).await?;
    Ok(Json(serde_json::to_value(events)?))
}

#[derive(Deserialize)]
struct RosterQuery {
    month: String,
}

async fn list_rosters(
    State(state): State<AppState>,
    Query(q): Query<RosterQuery>,
) -> ApiResult<Json<Value>> {
    let month = store::parse_month(&q.month)?;
    let list = store::list_rosters(&state.pool, month).await?;
    Ok(Json(serde_json::to_value(list)?))
}

async fn roster_or_404(pool: &sqlx::SqlitePool, id: i64) -> ApiResult<()> {
    let found: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM rosters WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await?;
    if found == 0 {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "roster not found"));
    }
    Ok(())
}

async fn get_roster(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    roster_or_404(&state.pool, id).await?;
    let detail = store::roster_detail(&state.pool, id).await?;
    Ok(Json(serde_json::to_value(detail)?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GenerateBody {
    month: String,
    strategy: Strategy,
    name: Option<String>,
}

fn strategy_label(s: Strategy) -> &'static str {
    match s {
        Strategy::Balanced => "Balanced",
        Strategy::CoverageFirst => "Coverage-first",
        Strategy::ProtectOffs => "Protect-offs",
    }
}

async fn generate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<GenerateBody>,
) -> ApiResult<Json<Value>> {
    let month = store::parse_month(&body.month)?;
    let org = store::load_org(&state.pool).await?;
    if org.employees.is_empty() {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "no employees to schedule"));
    }
    let (who, _) = actor(&state, &headers).await;
    let name = body
        .name
        .unwrap_or_else(|| format!("{} · {}", strategy_label(body.strategy), store::month_label(month)));
    let id = store::generate_roster(
        &state.pool,
        NewRoster {
            month,
            strategy: body.strategy,
            name: &name,
            status: RosterStatus::Draft,
            actor: &who,
            notes: "",
        },
    )
    .await?;
    let detail = store::roster_detail(&state.pool, id).await?;
    Ok(Json(json!({ "rosterId": id, "detail": detail })))
}

async fn delete_roster(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let roster = store::get_roster(&state.pool, id).await?;
    if roster.status == RosterStatus::Published {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "published rosters are kept for history; archive instead",
        ));
    }
    sqlx::query("DELETE FROM rosters WHERE id = ?")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "deleted": id })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StatusBody {
    action: String,
}

async fn set_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<StatusBody>,
) -> ApiResult<Json<Value>> {
    let (who, role) = actor(&state, &headers).await;
    let roster = store::get_roster(&state.pool, id).await?;
    let (next, allowed) = match body.action.as_str() {
        "submit" => (RosterStatus::InReview, matches!(roster.status, RosterStatus::Draft)),
        "approve" => (
            RosterStatus::Approved,
            roster.status == RosterStatus::InReview && role == "manager",
        ),
        "publish" => (
            RosterStatus::Published,
            roster.status == RosterStatus::Approved && role == "manager",
        ),
        "archive" => (
            RosterStatus::Archived,
            roster.status != RosterStatus::Archived,
        ),
        other => return Err(ApiError::new(StatusCode::BAD_REQUEST, format!("unknown action {other}"))),
    };
    if !allowed {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            format!(
                "cannot {} a {} roster as {}",
                body.action,
                roster.status.as_str(),
                role
            ),
        ));
    }
    store::update_status(&state.pool, id, next, &who).await?;
    let detail = store::roster_detail(&state.pool, id).await?;
    Ok(Json(serde_json::to_value(detail)?))
}

async fn repair(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let (who, _) = actor(&state, &headers).await;
    let detail = store::repair_roster(&state.pool, id, &who).await?;
    Ok(Json(serde_json::to_value(detail)?))
}

#[derive(Deserialize)]
struct CloneBody {
    name: Option<String>,
}

async fn clone(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<CloneBody>,
) -> ApiResult<Json<Value>> {
    let (who, _) = actor(&state, &headers).await;
    let new_id = store::clone_roster(&state.pool, id, &who, body.name).await?;
    let detail = store::roster_detail(&state.pool, new_id).await?;
    Ok(Json(json!({ "rosterId": new_id, "detail": detail })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EntryPatch {
    employee_id: Id,
    date: NaiveDate,
    status: DayStatus,
    brand_id: Option<Id>,
    process_id: Option<Id>,
    note: Option<String>,
}

async fn edit_entry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<EntryPatch>,
) -> ApiResult<Json<Value>> {
    let (who, _) = actor(&state, &headers).await;
    let roster = store::get_roster(&state.pool, id).await?;
    if roster.status == RosterStatus::Archived {
        return Err(ApiError::new(StatusCode::CONFLICT, "archived rosters are read-only"));
    }
    let employees = sqlx::query("SELECT id, name FROM employees WHERE id = ?")
        .bind(body.employee_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "employee not found"))?;
    let emp_name: String = sqlx::Row::get(&employees, "name");

    let mut brand_id = body.brand_id;
    let mut process_id = body.process_id;
    let mut note = body.note.unwrap_or_default();

    if body.status == DayStatus::Working {
        if brand_id.is_none() {
            let row = sqlx::query(
                "SELECT brand_id, process_id FROM assignments WHERE employee_id = ? ORDER BY is_primary DESC, id LIMIT 1",
            )
            .bind(body.employee_id)
            .fetch_optional(&state.pool)
            .await?;
            if let Some(r) = row {
                brand_id = Some(sqlx::Row::get(&r, "brand_id"));
                process_id = sqlx::Row::get(&r, "process_id");
            }
        }
        if brand_id.is_none() {
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                "employee has no brand assignment to work on",
            ));
        }
        if let Some(pid) = process_id {
            let ok = sqlx::query("SELECT brand_id FROM processes WHERE id = ?")
                .bind(pid)
                .fetch_optional(&state.pool)
                .await?
                .map(|r| sqlx::Row::get::<i64, _>(&r, "brand_id") == brand_id.unwrap())
                .unwrap_or(false);
            if !ok {
                return Err(ApiError::new(
                    StatusCode::BAD_REQUEST,
                    "process does not belong to the brand",
                ));
            }
        }
        let covered: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM assignments
             WHERE employee_id = ? AND brand_id = ?
               AND (? IS NULL OR process_id IS NULL OR process_id = ?)",
        )
        .bind(body.employee_id)
        .bind(brand_id.unwrap())
        .bind(process_id)
        .bind(process_id)
        .fetch_one(&state.pool)
        .await?;
        if covered == 0 {
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                "employee has no assignment to this brand or process",
            ));
        }
    } else {
        brand_id = None;
        process_id = None;
    }

    sqlx::query(
        "INSERT INTO entries (roster_id, employee_id, date, status, brand_id, process_id, moved_off, note)
         VALUES (?, ?, ?, ?, ?, ?, 0, ?)
         ON CONFLICT(roster_id, employee_id, date) DO UPDATE SET
           status = excluded.status, brand_id = excluded.brand_id,
           process_id = excluded.process_id, moved_off = 0, note = excluded.note",
    )
    .bind(id)
    .bind(body.employee_id)
    .bind(body.date.format("%Y-%m-%d").to_string())
    .bind(body.status.as_str())
    .bind(brand_id)
    .bind(process_id)
    .bind(&note)
    .execute(&state.pool)
    .await?;

    if roster.status == RosterStatus::Published {
        if note.is_empty() {
            note = format!("{} on {}", body.status.as_str().replace('_', " "), body.date.format("%d %b"));
        }
        let brand_txt = if let Some(bid) = brand_id {
            let org = store::load_org(&state.pool).await?;
            org.brands
                .iter()
                .find(|b| b.id == bid)
                .map(|b| b.name.clone())
                .unwrap_or_default()
        } else {
            String::new()
        };
        store::log_event(
            &state.pool,
            Some(id),
            "roster_change",
            &format!(
                "{}: {} · {} — {}",
                roster.name,
                emp_name,
                body.date.format("%a %d %b"),
                if brand_txt.is_empty() { note } else { format!("{note} ({brand_txt})") }
            ),
            &who,
            &[body.employee_id],
        )
        .await?;
    }

    let detail = store::roster_detail(&state.pool, id).await?;
    Ok(Json(serde_json::to_value(detail)?))
}

#[derive(Deserialize)]
struct CompareQuery {
    a: Option<i64>,
    b: Option<i64>,
    month: Option<String>,
}

async fn compare(
    State(state): State<AppState>,
    Query(q): Query<CompareQuery>,
) -> ApiResult<Json<Value>> {
    match (q.a, q.b) {
        (Some(a), Some(b)) => {
            let (a, b) = store::compare_rosters(&state.pool, a, b).await?;
            Ok(Json(json!({ "a": a, "b": b })))
        }
        (None, None) => {
            let month = q.month.as_deref().ok_or_else(|| {
                ApiError::new(
                    StatusCode::BAD_REQUEST,
                    "pass ?month=YYYY-MM or both ?a and ?b",
                )
            })?;
            let month = store::parse_month(month)?;
            let list = store::list_rosters(&state.pool, month).await?;
            Ok(Json(serde_json::to_value(list)?))
        }
        _ => Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "pass both ?a and ?b, or ?month=YYYY-MM",
        )),
    }
}

#[derive(Deserialize)]
struct ExportQuery {
    format: Option<String>,
}

async fn export_roster(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<ExportQuery>,
) -> ApiResult<Response> {
    let org = store::load_org(&state.pool).await?;
    roster_or_404(&state.pool, id).await?;
    let detail = store::roster_detail(&state.pool, id).await?;
    let roster = &detail.roster;
    if q.format.as_deref() == Some("xlsx") {
        let bytes = export::xlsx(&detail, &org)?;
        let body = Body::from(bytes);
        return Ok(Response::builder()
            .status(StatusCode::OK)
            .header(
                header::CONTENT_TYPE,
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            )
            .header(
                header::CONTENT_DISPOSITION,
                format!(
                    "attachment; filename=\"roster-{}.xlsx\"",
                    roster.month.format("%Y-%m")
                ),
            )
            .body(body)
            .unwrap());
    }
    let csv = export::csv(&detail, &org);
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/csv; charset=utf-8")
        .header(
            header::CONTENT_DISPOSITION,
            format!(
                "attachment; filename=\"roster-{}.csv\"",
                roster.month.format("%Y-%m")
            ),
        )
        .body(Body::from(csv))
        .unwrap())
}

// ---------------------------------------------------------------------------
// Keepers
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EmployeeBody {
    name: String,
    email: Option<String>,
    pod_id: Id,
    role: Role,
    weekly_off_days: Vec<u32>,
    preferred_off_day: Option<u32>,
    shift: Shift,
    active: Option<bool>,
    joined_on: NaiveDate,
    hue: Option<i32>,
}

async fn create_employee(
    State(state): State<AppState>,
    Json(body): Json<EmployeeBody>,
) -> ApiResult<Json<Value>> {
    if body.name.trim().is_empty() {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "name is required"));
    }
    let email = body.email.unwrap_or_else(|| {
        format!(
            "{}@shiftgrid.demo",
            body.name.to_lowercase().replace(' ', ".")
        )
    });
    let offs = body
        .weekly_off_days
        .iter()
        .map(|x| x.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let r = sqlx::query(
        "INSERT INTO employees (name, email, pod_id, role, weekly_off_days, preferred_off_day, shift, active, joined_on, hue)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&body.name)
    .bind(&email)
    .bind(body.pod_id)
    .bind(body.role.as_str())
    .bind(offs)
    .bind(body.preferred_off_day.map(|x| x as i64))
    .bind(body.shift.as_str())
    .bind(if body.active.unwrap_or(true) { 1 } else { 0 })
    .bind(body.joined_on.format("%Y-%m-%d").to_string())
    .bind(body.hue.unwrap_or(30) as i64)
    .execute(&state.pool)
    .await?;
    Ok(Json(json!({ "id": r.last_insert_rowid() })))
}

async fn update_employee(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<EmployeeBody>,
) -> ApiResult<Json<Value>> {
    let offs = body
        .weekly_off_days
        .iter()
        .map(|x| x.to_string())
        .collect::<Vec<_>>()
        .join(",");
    sqlx::query(
        "UPDATE employees SET name = ?, pod_id = ?, role = ?, weekly_off_days = ?, preferred_off_day = ?,
         shift = ?, active = ?, joined_on = ?, hue = ? WHERE id = ?",
    )
    .bind(&body.name)
    .bind(body.pod_id)
    .bind(body.role.as_str())
    .bind(offs)
    .bind(body.preferred_off_day.map(|x| x as i64))
    .bind(body.shift.as_str())
    .bind(if body.active.unwrap_or(true) { 1 } else { 0 })
    .bind(body.joined_on.format("%Y-%m-%d").to_string())
    .bind(body.hue.unwrap_or(30) as i64)
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(Json(json!({ "id": id })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PodBody {
    name: String,
    lead_id: Option<Id>,
    color: String,
}

async fn create_pod(
    State(state): State<AppState>,
    Json(body): Json<PodBody>,
) -> ApiResult<Json<Value>> {
    let r = sqlx::query("INSERT INTO pods (name, lead_id, color) VALUES (?, ?, ?)")
        .bind(&body.name)
        .bind(body.lead_id)
        .bind(&body.color)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "id": r.last_insert_rowid() })))
}

async fn update_pod(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<PodBody>,
) -> ApiResult<Json<Value>> {
    sqlx::query("UPDATE pods SET name = ?, lead_id = ?, color = ? WHERE id = ?")
        .bind(&body.name)
        .bind(body.lead_id)
        .bind(&body.color)
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "id": id })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrandBody {
    name: String,
    code: String,
    pod_id: Id,
    color: String,
    calendar: OperatingCalendar,
    notes: Option<String>,
}

async fn create_brand(
    State(state): State<AppState>,
    Json(body): Json<BrandBody>,
) -> ApiResult<Json<Value>> {
    let r = sqlx::query(
        "INSERT INTO brands (name, code, pod_id, color, calendar, notes) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&body.name)
    .bind(body.code.to_uppercase())
    .bind(body.pod_id)
    .bind(&body.color)
    .bind(body.calendar.as_str())
    .bind(body.notes.unwrap_or_default())
    .execute(&state.pool)
    .await?;
    Ok(Json(json!({ "id": r.last_insert_rowid() })))
}

async fn update_brand(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<BrandBody>,
) -> ApiResult<Json<Value>> {
    sqlx::query(
        "UPDATE brands SET name = ?, code = ?, pod_id = ?, color = ?, calendar = ?, notes = ? WHERE id = ?",
    )
    .bind(&body.name)
    .bind(body.code.to_uppercase())
    .bind(body.pod_id)
    .bind(&body.color)
    .bind(body.calendar.as_str())
    .bind(body.notes.unwrap_or_default())
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(Json(json!({ "id": id })))
}

async fn delete_brand(State(state): State<AppState>, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    sqlx::query("DELETE FROM brands WHERE id = ?")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "deleted": id })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProcessBody {
    brand_id: Id,
    name: String,
    code: String,
    calendar: Option<OperatingCalendar>,
    min_weekday: u32,
    min_weekend: u32,
    min_holiday: u32,
    #[serde(default)]
    shift: Option<Shift>,
}

async fn create_process(
    State(state): State<AppState>,
    Json(body): Json<ProcessBody>,
) -> ApiResult<Json<Value>> {
    let r = sqlx::query(
        "INSERT INTO processes (brand_id, name, code, calendar, min_weekday, min_weekend, min_holiday, shift)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(body.brand_id)
    .bind(&body.name)
    .bind(body.code.to_uppercase())
    .bind(body.calendar.map(|c| c.as_str()))
    .bind(body.min_weekday)
    .bind(body.min_weekend)
    .bind(body.min_holiday)
    .bind(body.shift.map(|s| s.as_str()))
    .execute(&state.pool)
    .await?;
    Ok(Json(json!({ "id": r.last_insert_rowid() })))
}

async fn update_process(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<ProcessBody>,
) -> ApiResult<Json<Value>> {
    sqlx::query(
        "UPDATE processes SET brand_id = ?, name = ?, code = ?, calendar = ?, min_weekday = ?,
         min_weekend = ?, min_holiday = ?, shift = ? WHERE id = ?",
    )
    .bind(body.brand_id)
    .bind(&body.name)
    .bind(body.code.to_uppercase())
    .bind(body.calendar.map(|c| c.as_str()))
    .bind(body.min_weekday)
    .bind(body.min_weekend)
    .bind(body.min_holiday)
    .bind(body.shift.map(|s| s.as_str()))
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(Json(json!({ "id": id })))
}

async fn delete_process(State(state): State<AppState>, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    sqlx::query("DELETE FROM processes WHERE id = ?")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "deleted": id })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssignmentBody {
    employee_id: Id,
    brand_id: Id,
    process_id: Option<Id>,
    #[serde(default)]
    is_primary: bool,
}

async fn create_assignment(
    State(state): State<AppState>,
    Json(body): Json<AssignmentBody>,
) -> ApiResult<Json<Value>> {
    let other_brands: i64 = sqlx::query_scalar(
        "SELECT COUNT(DISTINCT brand_id) FROM assignments WHERE employee_id = ? AND brand_id <> ?",
    )
    .bind(body.employee_id)
    .bind(body.brand_id)
    .fetch_one(&state.pool)
    .await?;
    if other_brands >= 2 {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "an employee can be aligned to at most two brands",
        ));
    }
    let r = sqlx::query(
        "INSERT INTO assignments (employee_id, brand_id, process_id, is_primary) VALUES (?, ?, ?, ?)",
    )
    .bind(body.employee_id)
    .bind(body.brand_id)
    .bind(body.process_id)
    .bind(if body.is_primary { 1 } else { 0 })
    .execute(&state.pool)
    .await?;
    Ok(Json(json!({ "id": r.last_insert_rowid() })))
}

async fn delete_assignment(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    sqlx::query("DELETE FROM assignments WHERE id = ?")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "deleted": id })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OverrideBody {
    process_id: Id,
    date: NaiveDate,
    min_staff: u32,
    reason: Option<String>,
}

async fn create_override(
    State(state): State<AppState>,
    Json(body): Json<OverrideBody>,
) -> ApiResult<Json<Value>> {
    let r = sqlx::query(
        "INSERT INTO coverage_overrides (process_id, date, min_staff, reason) VALUES (?, ?, ?, ?)",
    )
    .bind(body.process_id)
    .bind(body.date.format("%Y-%m-%d").to_string())
    .bind(body.min_staff)
    .bind(body.reason.unwrap_or_default())
    .execute(&state.pool)
    .await?;
    Ok(Json(json!({ "id": r.last_insert_rowid() })))
}

async fn delete_override(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    sqlx::query("DELETE FROM coverage_overrides WHERE id = ?")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "deleted": id })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HolidayBody {
    date: NaiveDate,
    name: String,
    scope: HolidayScope,
    scope_id: Option<Id>,
}

async fn create_holiday(
    State(state): State<AppState>,
    Json(body): Json<HolidayBody>,
) -> ApiResult<Json<Value>> {
    let r = sqlx::query("INSERT INTO holidays (date, name, scope, scope_id) VALUES (?, ?, ?, ?)")
        .bind(body.date.format("%Y-%m-%d").to_string())
        .bind(&body.name)
        .bind(body.scope.as_str())
        .bind(body.scope_id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "id": r.last_insert_rowid() })))
}

async fn delete_holiday(State(state): State<AppState>, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    sqlx::query("DELETE FROM holidays WHERE id = ?")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "deleted": id })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LeaveBody {
    employee_id: Id,
    start_date: NaiveDate,
    end_date: NaiveDate,
    kind: LeaveKind,
    note: Option<String>,
    status: Option<LeaveStatus>,
}

async fn create_leave(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<LeaveBody>,
) -> ApiResult<Json<Value>> {
    if body.end_date < body.start_date {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "end date is before start date"));
    }
    let (who, _) = actor(&state, &headers).await;
    let status = body.status.unwrap_or(LeaveStatus::Pending);
    let r = sqlx::query(
        "INSERT INTO leaves (employee_id, start_date, end_date, kind, status, note) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(body.employee_id)
    .bind(body.start_date.format("%Y-%m-%d").to_string())
    .bind(body.end_date.format("%Y-%m-%d").to_string())
    .bind(body.kind.as_str())
    .bind(status.as_str())
    .bind(body.note.unwrap_or_default())
    .execute(&state.pool)
    .await?;
    let id = r.last_insert_rowid();
    let name = sqlx::query("SELECT name FROM employees WHERE id = ?")
        .bind(body.employee_id)
        .fetch_optional(&state.pool)
        .await?
        .map(|r| sqlx::Row::get::<String, _>(&r, "name"))
        .unwrap_or_default();
    let kind_label = match body.kind {
        LeaveKind::CompOff => "comp off",
        LeaveKind::SickLeave => "sick leave",
        LeaveKind::Unavailable => "unavailability",
        LeaveKind::PlannedLeave => "leave",
    };
    store::log_event(
        &state.pool,
        None,
        "leave",
        &format!(
            "{} requested {} ({} to {}), status {}",
            name,
            kind_label,
            body.start_date.format("%d %b"),
            body.end_date.format("%d %b"),
            status.as_str()
        ),
        &who,
        &[body.employee_id],
    )
    .await?;
    Ok(Json(json!({ "id": id })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LeavePatch {
    status: Option<LeaveStatus>,
    kind: Option<LeaveKind>,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
    note: Option<String>,
}

async fn update_leave(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<LeavePatch>,
) -> ApiResult<Json<Value>> {
    let (who, _) = actor(&state, &headers).await;
    let row = sqlx::query("SELECT * FROM leaves WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "leave not found"))?;
    let mut leave = crate::store::leave_from_row(&row);
    if let Some(s) = body.status {
        leave.status = s;
    }
    if let Some(k) = body.kind {
        leave.kind = k;
    }
    if let Some(d) = body.start_date {
        leave.start_date = d;
    }
    if let Some(d) = body.end_date {
        leave.end_date = d;
    }
    if let Some(n) = body.note {
        leave.note = n;
    }
    if leave.end_date < leave.start_date {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "end date is before start date"));
    }
    sqlx::query(
        "UPDATE leaves SET start_date = ?, end_date = ?, kind = ?, status = ?, note = ? WHERE id = ?",
    )
    .bind(leave.start_date.format("%Y-%m-%d").to_string())
    .bind(leave.end_date.format("%Y-%m-%d").to_string())
    .bind(leave.kind.as_str())
    .bind(leave.status.as_str())
    .bind(&leave.note)
    .bind(id)
    .execute(&state.pool)
    .await?;
    store::log_event(
        &state.pool,
        None,
        "leave",
        &format!(
            "Leave #{} updated to {} ({} to {})",
            id,
            leave.status.as_str(),
            leave.start_date.format("%d %b"),
            leave.end_date.format("%d %b")
        ),
        &who,
        &[leave.employee_id],
    )
    .await?;
    Ok(Json(json!({ "id": id })))
}

async fn delete_leave(State(state): State<AppState>, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    sqlx::query("DELETE FROM leaves WHERE id = ?")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "deleted": id })))
}

// ---------------------------------------------------------------------------
// Explanation engine: turns a conflict into a plain-language analysis with
// named causes, downstream risk and next-best actions.
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InsightBody {
    roster_id: Id,
    issue_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Insight {
    headline: String,
    paragraphs: Vec<String>,
    actions: Vec<String>,
    confidence: String,
}

async fn insights(
    State(state): State<AppState>,
    Json(body): Json<InsightBody>,
) -> ApiResult<Json<Value>> {
    let org = store::load_org(&state.pool).await?;
    let detail = store::roster_detail(&state.pool, body.roster_id).await?;
    let issue = detail
        .issues
        .iter()
        .find(|i| i.id == body.issue_id)
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "issue not found in this plan"))?
        .clone();
    let mut paragraphs: Vec<String> = vec![issue.detail.clone()];
    let mut actions = issue.suggestions.clone();

    if issue.code == "coverage_gap" {
        if let (Some(pid), Some(date)) = (issue.process_id, issue.date) {
            let p = org.processes.iter().find(|p| p.id == pid);
            if let Some(p) = p {
                let owners: Vec<&Employee> = org
                    .employees
                    .iter()
                    .filter(|e| e.role == Role::Agent && e.active)
                    .filter(|e| {
                        org.assignments.iter().any(|a| {
                            a.employee_id == e.id
                                && a.brand_id == p.brand_id
                                && (a.process_id.is_none() || a.process_id == Some(pid))
                        })
                    })
                    .collect();
                let owner_names: Vec<String> = owners.iter().map(|e| e.name.clone()).collect();
                paragraphs.push(format!(
                    "This process has {} trained owner(s): {}. Only people already assigned to the brand may be scheduled here, so the fix is either a weekly-off trade inside that group or a deliberate cross-training assignment.",
                    owners.len(),
                    if owner_names.is_empty() {
                        "none".to_string()
                    } else {
                        owner_names.join(", ")
                    }
                ));
            }
            let assigned_that_day = detail
                .entries
                .iter()
                .filter(|e| e.date == date && e.status == DayStatus::Working)
                .count();
            paragraphs.push(format!(
                "{} shifts are already scheduled company-wide on {}. Moving cover from another brand is possible but it creates a knock-on gap unless the receiving brand has a bench agent.",
                assigned_that_day,
                date.format("%a %d %b")
            ));
            let backups: Vec<&Employee> = org
                .employees
                .iter()
                .filter(|e| e.role == Role::Agent && e.active)
                .filter(|e| issue.suggested_employee_ids.contains(&e.id))
                .collect();
            if !backups.is_empty() {
                paragraphs.push(format!(
                    "Nearest ready backup(s): {}. Check with the pod lead before moving their weekly off.",
                    backups
                        .iter()
                        .map(|e| e.name.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            actions.push("Regenerate with the coverage-first strategy to see the cheapest set of trades.".into());
        }
    } else if issue.code == "leave_conflict" {
        paragraphs.push(
            "An approved leave always wins over a planned shift. The roster entry must move, and the vacated process needs cover or an explicit accepted gap."
                .into(),
        );
        actions.push("Run repair on this plan to keep the rest of the matrix stable.".into());
    } else if issue.code == "consecutive_days" {
        paragraphs.push(
            "The 6-day ceiling protects quality and attrition. The cheapest fix is to hand one adjacent shift to a bench agent with the same brand training."
                .into(),
        );
    } else if issue.code == "holiday_work" {
        paragraphs.push(
            "Working a company holiday earns one comp-off credit. Track it: unused credits become a fairness problem next month."
                .into(),
        );
    }
    actions.dedup();
    let insight = Insight {
        headline: issue.title.clone(),
        paragraphs,
        actions,
        confidence: if issue.severity == Severity::Critical {
            "high".into()
        } else {
            "medium".into()
        },
    };
    Ok(Json(serde_json::to_value(insight)?))
}

