use crate::domain::*;
use crate::engine::{self, Outcome, PlanInput};
use anyhow::{anyhow, Result};
use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, Utc};
use serde::Serialize;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use std::collections::HashMap;
use std::str::FromStr;

pub const DT_FMT: &str = "%Y-%m-%dT%H:%M:%S";

pub async fn init_db(path: &str) -> Result<SqlitePool> {
    if let Some(dir) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(dir).ok();
    }
    let opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", path))?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .foreign_keys(true)
        .busy_timeout(std::time::Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(opts)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

pub fn parse_date(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap_or_else(|_| NaiveDate::from_ymd_opt(2026, 1, 1).unwrap())
}

pub fn parse_dt(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, DT_FMT)
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f"))
        .unwrap_or_else(|_| Utc::now().naive_utc())
}

pub fn now() -> NaiveDateTime {
    Utc::now().naive_utc()
}

pub fn month_key(d: NaiveDate) -> String {
    d.format("%Y-%m").to_string()
}

pub fn parse_month(s: &str) -> Result<NaiveDate> {
    let d = NaiveDate::parse_from_str(&format!("{}-01", s), "%Y-%m-%d")
        .map_err(|_| anyhow!("month must be YYYY-MM"))?;
    Ok(d)
}

pub fn month_label(d: NaiveDate) -> String {
    d.format("%B %Y").to_string()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Persona {
    pub id: Id,
    pub name: String,
    pub role: String,
}

#[derive(Debug, Clone, Default)]
pub struct Org {
    pub pods: Vec<Pod>,
    pub employees: Vec<Employee>,
    pub brands: Vec<Brand>,
    pub processes: Vec<Process>,
    pub assignments: Vec<Assignment>,
    pub overrides: Vec<CoverageOverride>,
    pub holidays: Vec<Holiday>,
    pub leaves: Vec<Leave>,
    pub rules: Rules,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrgDto {
    pub pods: Vec<Pod>,
    pub employees: Vec<Employee>,
    pub brands: Vec<Brand>,
    pub processes: Vec<Process>,
    pub assignments: Vec<Assignment>,
    pub overrides: Vec<CoverageOverride>,
    pub holidays: Vec<Holiday>,
    pub leaves: Vec<Leave>,
    pub rules: Rules,
    pub personas: Vec<Persona>,
    pub months: Vec<String>,
    pub today: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterDetail {
    pub roster: Roster,
    pub entries: Vec<Entry>,
    pub coverage: Vec<CoverageCell>,
    pub issues: Vec<Issue>,
    pub metrics: Metrics,
    pub events: Vec<EventRow>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterSummary {
    pub roster: Roster,
    pub metrics: Metrics,
    pub critical: usize,
    pub warnings: usize,
    pub plan_rank: u32,
}

fn employee_row(r: &sqlx::sqlite::SqliteRow) -> Employee {
    let offs: String = r.get("weekly_off_days");
    Employee {
        id: r.get("id"),
        name: r.get("name"),
        email: r.get("email"),
        pod_id: r.get("pod_id"),
        role: Role::parse(r.get::<String, _>("role").as_str()),
        weekly_off_days: offs
            .split(',')
            .filter_map(|x| x.trim().parse::<u32>().ok())
            .collect(),
        preferred_off_day: r.get::<Option<i64>, _>("preferred_off_day").map(|v| v as u32),
        shift: Shift::parse(r.get::<String, _>("shift").as_str()),
        active: r.get::<i64, _>("active") != 0,
        joined_on: parse_date(&r.get::<String, _>("joined_on")),
        hue: r.get::<i64, _>("hue") as i32,
    }
}

fn brand_row(r: &sqlx::sqlite::SqliteRow) -> Brand {
    Brand {
        id: r.get("id"),
        name: r.get("name"),
        code: r.get("code"),
        pod_id: r.get("pod_id"),
        color: r.get("color"),
        calendar: OperatingCalendar::parse(r.get::<String, _>("calendar").as_str()),
        notes: r.get("notes"),
    }
}

fn process_row(r: &sqlx::sqlite::SqliteRow) -> Process {
    Process {
        id: r.get("id"),
        brand_id: r.get("brand_id"),
        name: r.get("name"),
        code: r.get("code"),
        calendar: r
            .get::<Option<String>, _>("calendar")
            .map(|s| OperatingCalendar::parse(&s)),
        min_weekday: r.get::<i64, _>("min_weekday") as u32,
        min_weekend: r.get::<i64, _>("min_weekend") as u32,
        min_holiday: r.get::<i64, _>("min_holiday") as u32,
        shift: r.get::<Option<String>, _>("shift").map(|s| Shift::parse(&s)),
    }
}

pub fn leave_from_row(r: &sqlx::sqlite::SqliteRow) -> Leave {
    Leave {
        id: r.get("id"),
        employee_id: r.get("employee_id"),
        start_date: parse_date(&r.get::<String, _>("start_date")),
        end_date: parse_date(&r.get::<String, _>("end_date")),
        kind: LeaveKind::parse(r.get::<String, _>("kind").as_str()),
        status: LeaveStatus::parse(r.get::<String, _>("status").as_str()),
        note: r.get("note"),
    }
}

fn roster_row(r: &sqlx::sqlite::SqliteRow) -> Roster {
    Roster {
        id: r.get("id"),
        month: parse_date(&r.get::<String, _>("month")),
        name: r.get("name"),
        strategy: Strategy::parse(r.get::<String, _>("strategy").as_str()),
        status: RosterStatus::parse(r.get::<String, _>("status").as_str()),
        version: r.get::<i64, _>("version"),
        parent_id: r.get("parent_id"),
        created_by: r.get("created_by"),
        created_at: parse_dt(&r.get::<String, _>("created_at")),
        published_at: r
            .get::<Option<String>, _>("published_at")
            .map(|s| parse_dt(&s)),
        notes: r.get("notes"),
    }
}

fn event_row(r: &sqlx::sqlite::SqliteRow) -> EventRow {
    let ids: String = r.get("employee_ids");
    EventRow {
        id: r.get("id"),
        roster_id: r.get("roster_id"),
        kind: r.get("kind"),
        message: r.get("message"),
        actor: r.get("actor"),
        created_at: parse_dt(&r.get::<String, _>("created_at")),
        employee_ids: serde_json::from_str(&ids).unwrap_or_default(),
    }
}

pub async fn load_org(pool: &SqlitePool) -> Result<Org> {
    let pods = sqlx::query("SELECT * FROM pods ORDER BY id")
        .fetch_all(pool)
        .await?
        .iter()
        .map(|r| Pod {
            id: r.get("id"),
            name: r.get("name"),
            lead_id: r.get("lead_id"),
            color: r.get("color"),
        })
        .collect();
    let employees = sqlx::query("SELECT * FROM employees ORDER BY name")
        .fetch_all(pool)
        .await?
        .iter()
        .map(employee_row)
        .collect();
    let brands = sqlx::query("SELECT * FROM brands ORDER BY name")
        .fetch_all(pool)
        .await?
        .iter()
        .map(brand_row)
        .collect();
    let processes = sqlx::query("SELECT * FROM processes ORDER BY brand_id, id")
        .fetch_all(pool)
        .await?
        .iter()
        .map(process_row)
        .collect();
    let assignments = sqlx::query("SELECT * FROM assignments ORDER BY id")
        .fetch_all(pool)
        .await?
        .iter()
        .map(|r| Assignment {
            id: r.get("id"),
            employee_id: r.get("employee_id"),
            brand_id: r.get("brand_id"),
            process_id: r.get("process_id"),
            is_primary: r.get::<i64, _>("is_primary") != 0,
        })
        .collect();
    let overrides = sqlx::query("SELECT * FROM coverage_overrides ORDER BY date")
        .fetch_all(pool)
        .await?
        .iter()
        .map(|r| CoverageOverride {
            id: r.get("id"),
            process_id: r.get("process_id"),
            date: parse_date(&r.get::<String, _>("date")),
            min_staff: r.get::<i64, _>("min_staff") as u32,
            reason: r.get("reason"),
        })
        .collect();
    let holidays = sqlx::query("SELECT * FROM holidays ORDER BY date")
        .fetch_all(pool)
        .await?
        .iter()
        .map(|r| Holiday {
            id: r.get("id"),
            date: parse_date(&r.get::<String, _>("date")),
            name: r.get("name"),
            scope: HolidayScope::parse(r.get::<String, _>("scope").as_str()),
            scope_id: r.get("scope_id"),
        })
        .collect();
    let leaves = sqlx::query("SELECT * FROM leaves ORDER BY start_date")
        .fetch_all(pool)
        .await?
        .iter()
        .map(leave_from_row)
        .collect();
    Ok(Org {
        pods,
        employees,
        brands,
        processes,
        assignments,
        overrides,
        holidays,
        leaves,
        rules: Rules::default(),
    })
}

pub async fn org_dto(pool: &SqlitePool) -> Result<OrgDto> {
    let org = load_org(pool).await?;
    let personas = org
        .employees
        .iter()
        .filter(|e| e.role != Role::Agent && e.active)
        .map(|e| Persona {
            id: e.id,
            name: e.name.clone(),
            role: e.role.as_str().into(),
        })
        .collect();
    let mut months: Vec<String> = sqlx::query("SELECT DISTINCT month FROM rosters")
        .fetch_all(pool)
        .await?
        .iter()
        .map(|r| month_key(parse_date(&r.get::<String, _>("month"))))
        .collect();
    let today = Utc::now()
        .with_timezone(&chrono::FixedOffset::east_opt(5 * 3600 + 1800).unwrap())
        .date_naive();
    for delta in [-1i32, 0, 1, 2] {
        let m = add_months(today, delta);
        let k = month_key(m);
        if !months.contains(&k) {
            months.push(k);
        }
    }
    months.sort();
    months.dedup();
    Ok(OrgDto {
        pods: org.pods,
        employees: org.employees,
        brands: org.brands,
        processes: org.processes,
        assignments: org.assignments,
        overrides: org.overrides,
        holidays: org.holidays,
        leaves: org.leaves,
        rules: org.rules,
        personas,
        months,
        today: today.format("%Y-%m-%d").to_string(),
    })
}

pub fn add_months(d: NaiveDate, delta: i32) -> NaiveDate {
    let mut year = d.year();
    let mut month = d.month() as i32 + delta;
    while month <= 0 {
        month += 12;
        year -= 1;
    }
    while month > 12 {
        month -= 12;
        year += 1;
    }
    NaiveDate::from_ymd_opt(year, month as u32, 1).unwrap_or(d)
}

use chrono::Datelike;

pub async fn history_for(pool: &SqlitePool, month: NaiveDate) -> Result<HashMap<Id, u32>> {
    let prev = add_months(month, -1);
    let row = sqlx::query(
        "SELECT id FROM rosters WHERE month = ? ORDER BY CASE status WHEN 'published' THEN 0 ELSE 1 END, id DESC LIMIT 1",
    )
    .bind(prev.format("%Y-%m-%d").to_string())
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Ok(HashMap::new());
    };
    let rid: Id = row.get("id");
    let rows = sqlx::query(
        "SELECT employee_id, COUNT(*) as n FROM entries WHERE roster_id = ? AND status = 'working' GROUP BY employee_id",
    )
    .bind(rid)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| (r.get::<Id, _>("employee_id"), r.get::<i64, _>("n") as u32))
        .collect())
}

pub fn plan_input(org: &Org, month: NaiveDate, strategy: Strategy, history: HashMap<Id, u32>) -> PlanInput {
    PlanInput {
        month,
        employees: org.employees.clone(),
        pods: org.pods.clone(),
        brands: org.brands.clone(),
        processes: org.processes.clone(),
        assignments: org.assignments.clone(),
        holidays: org.holidays.clone(),
        leaves: org.leaves.clone(),
        overrides: org.overrides.clone(),
        rules: org.rules.clone(),
        strategy,
        history,
    }
}

pub async fn load_entries(pool: &SqlitePool, roster_id: Id) -> Result<Vec<Entry>> {
    let rows = sqlx::query("SELECT * FROM entries WHERE roster_id = ? ORDER BY employee_id, date")
        .bind(roster_id)
        .fetch_all(pool)
        .await?;
    Ok(rows
        .iter()
        .map(|r| Entry {
            employee_id: r.get("employee_id"),
            date: parse_date(&r.get::<String, _>("date")),
            status: DayStatus::parse(r.get::<String, _>("status").as_str()),
            brand_id: r.get("brand_id"),
            process_id: r.get("process_id"),
            moved_off: r.get::<i64, _>("moved_off") != 0,
            note: r.get("note"),
        })
        .collect())
}

pub async fn events_for(pool: &SqlitePool, roster_id: Id) -> Result<Vec<EventRow>> {
    let rows = sqlx::query("SELECT * FROM events WHERE roster_id = ? ORDER BY id DESC LIMIT 30")
        .bind(roster_id)
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(event_row).collect())
}

pub async fn list_events(pool: &SqlitePool, limit: i64) -> Result<Vec<EventRow>> {
    let rows = sqlx::query("SELECT * FROM events ORDER BY id DESC LIMIT ?")
        .bind(limit)
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(event_row).collect())
}

pub async fn get_roster(pool: &SqlitePool, id: Id) -> Result<Roster> {
    let row = sqlx::query("SELECT * FROM rosters WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| anyhow!("roster not found"))?;
    Ok(roster_row(&row))
}

pub async fn roster_detail_with_org(pool: &SqlitePool, id: Id, org: &Org) -> Result<RosterDetail> {
    let roster = get_roster(pool, id).await?;
    let entries = load_entries(pool, id).await?;
    let input = plan_input(org, roster.month, roster.strategy, HashMap::new());
    let issues = engine::validate(&entries, &input);
    let metrics = engine::compute_metrics(&entries, &input, &issues);
    let coverage = engine::coverage_cells(&entries, &input);
    let events = events_for(pool, id).await?;
    Ok(RosterDetail {
        roster,
        entries,
        coverage,
        issues,
        metrics,
        events,
    })
}

pub async fn roster_detail(pool: &SqlitePool, id: Id) -> Result<RosterDetail> {
    let org = load_org(pool).await?;
    roster_detail_with_org(pool, id, &org).await
}

pub async fn list_rosters(pool: &SqlitePool, month: NaiveDate) -> Result<Vec<RosterSummary>> {
    let org = load_org(pool).await?;
    let rows = sqlx::query("SELECT * FROM rosters WHERE month = ? ORDER BY id DESC")
        .bind(month.format("%Y-%m-%d").to_string())
        .fetch_all(pool)
        .await?;
    let rosters: Vec<Roster> = rows.iter().map(roster_row).collect();
    let mut out = Vec::new();
    for (idx, roster) in rosters.iter().enumerate() {
        let entries = load_entries(pool, roster.id).await?;
        let input = plan_input(&org, roster.month, roster.strategy, HashMap::new());
        let issues = engine::validate(&entries, &input);
        let metrics = engine::compute_metrics(&entries, &input, &issues);
        out.push(RosterSummary {
            roster: roster.clone(),
            critical: issues.iter().filter(|i| i.severity == Severity::Critical).count(),
            warnings: issues
                .iter()
                .filter(|i| i.severity == Severity::Warning)
                .count(),
            metrics,
            plan_rank: idx as u32 + 1,
        });
    }
    Ok(out)
}

pub async fn insert_entries(pool: &SqlitePool, roster_id: Id, entries: &[Entry]) -> Result<()> {
    let mut tx = pool.begin().await?;
    for e in entries {
        sqlx::query(
            "INSERT INTO entries (roster_id, employee_id, date, status, brand_id, process_id, moved_off, note)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(roster_id, employee_id, date) DO UPDATE SET
               status = excluded.status, brand_id = excluded.brand_id,
               process_id = excluded.process_id, moved_off = excluded.moved_off, note = excluded.note",
        )
        .bind(roster_id)
        .bind(e.employee_id)
        .bind(e.date.format("%Y-%m-%d").to_string())
        .bind(e.status.as_str())
        .bind(e.brand_id)
        .bind(e.process_id)
        .bind(if e.moved_off { 1 } else { 0 })
        .bind(&e.note)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn replace_entries(pool: &SqlitePool, roster_id: Id, entries: &[Entry]) -> Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM entries WHERE roster_id = ?")
        .bind(roster_id)
        .execute(&mut *tx)
        .await?;
    for e in entries {
        sqlx::query(
            "INSERT INTO entries (roster_id, employee_id, date, status, brand_id, process_id, moved_off, note)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(roster_id)
        .bind(e.employee_id)
        .bind(e.date.format("%Y-%m-%d").to_string())
        .bind(e.status.as_str())
        .bind(e.brand_id)
        .bind(e.process_id)
        .bind(if e.moved_off { 1 } else { 0 })
        .bind(&e.note)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn log_event(
    pool: &SqlitePool,
    roster_id: Option<Id>,
    kind: &str,
    message: &str,
    actor: &str,
    employee_ids: &[Id],
) -> Result<()> {
    sqlx::query(
        "INSERT INTO events (roster_id, kind, message, actor, created_at, employee_ids) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(roster_id)
    .bind(kind)
    .bind(message)
    .bind(actor)
    .bind(now().format(DT_FMT).to_string())
    .bind(serde_json::to_string(employee_ids)?)
    .execute(pool)
    .await?;
    Ok(())
}

pub struct NewRoster<'a> {
    pub month: NaiveDate,
    pub strategy: Strategy,
    pub name: &'a str,
    pub status: RosterStatus,
    pub actor: &'a str,
    pub notes: &'a str,
}

pub async fn generate_roster(pool: &SqlitePool, spec: NewRoster<'_>) -> Result<Id> {
    let org = load_org(pool).await?;
    let history = history_for(pool, spec.month).await?;
    let input = plan_input(&org, spec.month, spec.strategy, history);
    let outcome = engine::generate(input);
    let (created_at, published_at) = match spec.status {
        RosterStatus::Published => (now(), Some(now())),
        _ => (now(), None),
    };
    let row = sqlx::query(
        "INSERT INTO rosters (month, name, strategy, status, version, parent_id, created_by, created_at, published_at, notes)
         VALUES (?, ?, ?, ?, (SELECT COALESCE(MAX(version), 0) + 1 FROM rosters WHERE month = ?), NULL, ?, ?, ?, ?)",
    )
    .bind(spec.month.format("%Y-%m-%d").to_string())
    .bind(spec.name)
    .bind(spec.strategy.as_str())
    .bind(spec.status.as_str())
    .bind(spec.month.format("%Y-%m-%d").to_string())
    .bind(spec.actor)
    .bind(created_at.format(DT_FMT).to_string())
    .bind(published_at.map(|d| d.format(DT_FMT).to_string()))
    .bind(spec.notes)
    .execute(pool)
    .await?;
    let id = row.last_insert_rowid();
    insert_entries(pool, id, &outcome.entries).await?;
    let verb = if spec.status == RosterStatus::Published {
        "published"
    } else {
        "generated"
    };
    log_event(
        pool,
        Some(id),
        "generate",
        &format!("{} {} with the {} strategy", month_label(spec.month), verb, spec.strategy.as_str()),
        spec.actor,
        &[],
    )
    .await?;
    Ok(id)
}

pub async fn repair_roster(pool: &SqlitePool, id: Id, actor: &str) -> Result<RosterDetail> {
    let roster = get_roster(pool, id).await?;
    let org = load_org(pool).await?;
    let entries = load_entries(pool, id).await?;
    let input = plan_input(&org, roster.month, roster.strategy, HashMap::new());
    let before = entries.iter().filter(|e| e.status == DayStatus::Working).count();
    let outcome = engine::repair(input, &entries);
    replace_entries(pool, id, &outcome.entries).await?;
    let after = outcome
        .entries
        .iter()
        .filter(|e| e.status == DayStatus::Working)
        .count();
    log_event(
        pool,
        Some(id),
        "repair",
        &format!(
            "Repaired {} · {} shifts kept, {} now scheduled, {} gaps left",
            roster.name,
            before,
            after,
            outcome.metrics.gap_count
        ),
        actor,
        &[],
    )
    .await?;
    roster_detail(pool, id).await
}

pub async fn clone_roster(pool: &SqlitePool, id: Id, actor: &str, label: Option<String>) -> Result<Id> {
    let roster = get_roster(pool, id).await?;
    let entries = load_entries(pool, id).await?;
    let name = label.unwrap_or_else(|| format!("{} · copy", roster.name));
    let row = sqlx::query(
        "INSERT INTO rosters (month, name, strategy, status, version, parent_id, created_by, created_at, notes)
         VALUES (?, ?, ?, 'draft', (SELECT COALESCE(MAX(version), 0) + 1 FROM rosters WHERE month = ?), ?, ?, ?, ?)",
    )
    .bind(roster.month.format("%Y-%m-%d").to_string())
    .bind(&name)
    .bind(roster.strategy.as_str())
    .bind(roster.month.format("%Y-%m-%d").to_string())
    .bind(roster.id)
    .bind(actor)
    .bind(now().format(DT_FMT).to_string())
    .bind(&roster.notes)
    .execute(pool)
    .await?;
    let new_id = row.last_insert_rowid();
    insert_entries(pool, new_id, &entries).await?;
    log_event(
        pool,
        Some(new_id),
        "clone",
        &format!("Cloned {} into a new draft", roster.name),
        actor,
        &[],
    )
    .await?;
    Ok(new_id)
}

pub async fn update_status(
    pool: &SqlitePool,
    id: Id,
    next: RosterStatus,
    actor: &str,
) -> Result<()> {
    let roster = get_roster(pool, id).await?;
    let sql = if next == RosterStatus::Published {
        "UPDATE rosters SET status = ?, published_at = ? WHERE id = ?"
    } else {
        "UPDATE rosters SET status = ? WHERE id = ?"
    };
    if next == RosterStatus::Published {
        sqlx::query(sql)
            .bind(next.as_str())
            .bind(now().format(DT_FMT).to_string())
            .bind(id)
            .execute(pool)
            .await?;
    } else {
        sqlx::query(sql)
            .bind(next.as_str())
            .bind(id)
            .execute(pool)
            .await?;
    }
    log_event(
        pool,
        Some(id),
        "status",
        &format!("{} moved from {} to {}", roster.name, roster.status.as_str(), next.as_str()),
        actor,
        &[],
    )
    .await?;
    Ok(())
}

pub async fn compare_rosters(pool: &SqlitePool, a: Id, b: Id) -> Result<(RosterDetail, RosterDetail)> {
    Ok((roster_detail(pool, a).await?, roster_detail(pool, b).await?))
}

pub async fn actor_name(pool: &SqlitePool, actor_id: Option<i64>) -> Result<String> {
    if let Some(id) = actor_id {
        let row = sqlx::query("SELECT name, role FROM employees WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await?;
        if let Some(r) = row {
            return Ok(r.get::<String, _>("name"));
        }
    }
    Ok("Aisha Verma".into())
}

pub async fn actor_role(pool: &SqlitePool, actor_id: Option<i64>) -> Result<String> {
    if let Some(id) = actor_id {
        let row = sqlx::query("SELECT role FROM employees WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await?;
        if let Some(r) = row {
            return Ok(r.get::<String, _>("role"));
        }
    }
    Ok("manager".into())
}

pub async fn count_rows(pool: &SqlitePool, table: &str) -> Result<i64> {
    let sql = match table {
        "employees" => "SELECT COUNT(*) as n FROM employees",
        "rosters" => "SELECT COUNT(*) as n FROM rosters",
        "brands" => "SELECT COUNT(*) as n FROM brands",
        _ => "SELECT 0 as n",
    };
    let row = sqlx::query(sql).fetch_one(pool).await?;
    Ok(row.get::<i64, _>("n"))
}

#[allow(dead_code)]
pub fn fmt_dt(dt: DateTime<Utc>) -> String {
    dt.naive_utc().format(DT_FMT).to_string()
}

#[allow(dead_code)]
pub fn days(n: i64) -> Duration {
    Duration::days(n)
}

pub fn outcome_metrics(outcome: &Outcome) -> Metrics {
    outcome.metrics.clone()
}
