use chrono::{Datelike, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};

pub type Id = i64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperatingCalendar {
    AllDays,
    ExceptHolidays,
    Weekdays,
    BusinessDays,
}

impl OperatingCalendar {
    pub fn is_open(self, date: NaiveDate, holiday: bool) -> bool {
        match self {
            OperatingCalendar::AllDays => true,
            OperatingCalendar::ExceptHolidays => !holiday,
            OperatingCalendar::Weekdays => {
                !holiday && !matches!(date.weekday(), Weekday::Sun)
            }
            OperatingCalendar::BusinessDays => !holiday
                && !matches!(date.weekday(), Weekday::Sat | Weekday::Sun),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            OperatingCalendar::AllDays => "all_days",
            OperatingCalendar::ExceptHolidays => "except_holidays",
            OperatingCalendar::Weekdays => "weekdays",
            OperatingCalendar::BusinessDays => "business_days",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "all_days" => OperatingCalendar::AllDays,
            "business_days" => OperatingCalendar::BusinessDays,
            "weekdays" => OperatingCalendar::Weekdays,
            _ => OperatingCalendar::ExceptHolidays,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            OperatingCalendar::AllDays => "365 days",
            OperatingCalendar::ExceptHolidays => "All days except holidays",
            OperatingCalendar::Weekdays => "Mon to Sat, holidays off",
            OperatingCalendar::BusinessDays => "Mon to Fri, holidays off",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Manager,
    PodLead,
    Agent,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Manager => "manager",
            Role::PodLead => "pod_lead",
            Role::Agent => "agent",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "manager" => Role::Manager,
            "pod_lead" => Role::PodLead,
            _ => Role::Agent,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shift {
    Morning,
    General,
    Evening,
}

impl Shift {
    pub fn as_str(self) -> &'static str {
        match self {
            Shift::Morning => "morning",
            Shift::General => "general",
            Shift::Evening => "evening",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "morning" => Shift::Morning,
            "evening" => Shift::Evening,
            _ => Shift::General,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Shift::Morning => "Morning 8-17",
            Shift::General => "General 10-19",
            Shift::Evening => "Evening 13-22",
        }
    }
    /// Working window as (start hour, end hour) on a 24h clock.
    pub fn window(self) -> (u8, u8) {
        match self {
            Shift::Morning => (8, 17),
            Shift::General => (10, 19),
            Shift::Evening => (13, 22),
        }
    }
    pub fn window_label(self) -> String {
        let (start, end) = self.window();
        format!("{start:02}:00-{end:02}:00")
    }
    /// True when the two windows share at least one hour, so one person cannot work both in a day.
    pub fn overlaps(self, other: Shift) -> bool {
        let (a_start, a_end) = self.window();
        let (b_start, b_end) = other.window();
        a_start < b_end && b_start < a_end
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HolidayScope {
    Company,
    Brand,
    Pod,
}

impl HolidayScope {
    pub fn parse(s: &str) -> Self {
        match s {
            "brand" => HolidayScope::Brand,
            "pod" => HolidayScope::Pod,
            _ => HolidayScope::Company,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            HolidayScope::Company => "company",
            HolidayScope::Brand => "brand",
            HolidayScope::Pod => "pod",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaveKind {
    PlannedLeave,
    CompOff,
    SickLeave,
    Unavailable,
}

impl LeaveKind {
    pub fn parse(s: &str) -> Self {
        match s {
            "comp_off" => LeaveKind::CompOff,
            "sick_leave" => LeaveKind::SickLeave,
            "unavailable" => LeaveKind::Unavailable,
            _ => LeaveKind::PlannedLeave,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            LeaveKind::PlannedLeave => "planned_leave",
            LeaveKind::CompOff => "comp_off",
            LeaveKind::SickLeave => "sick_leave",
            LeaveKind::Unavailable => "unavailable",
        }
    }
    pub fn day_status(self) -> DayStatus {
        match self {
            LeaveKind::CompOff => DayStatus::CompOff,
            LeaveKind::Unavailable => DayStatus::Unavailable,
            _ => DayStatus::Leave,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaveStatus {
    Pending,
    Approved,
    Rejected,
}

impl LeaveStatus {
    pub fn parse(s: &str) -> Self {
        match s {
            "approved" => LeaveStatus::Approved,
            "rejected" => LeaveStatus::Rejected,
            _ => LeaveStatus::Pending,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            LeaveStatus::Pending => "pending",
            LeaveStatus::Approved => "approved",
            LeaveStatus::Rejected => "rejected",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DayStatus {
    Working,
    WeeklyOff,
    Holiday,
    Leave,
    CompOff,
    Unavailable,
    Bench,
}

impl DayStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            DayStatus::Working => "working",
            DayStatus::WeeklyOff => "weekly_off",
            DayStatus::Holiday => "holiday",
            DayStatus::Leave => "leave",
            DayStatus::CompOff => "comp_off",
            DayStatus::Unavailable => "unavailable",
            DayStatus::Bench => "bench",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "working" => DayStatus::Working,
            "weekly_off" => DayStatus::WeeklyOff,
            "holiday" => DayStatus::Holiday,
            "leave" => DayStatus::Leave,
            "comp_off" => DayStatus::CompOff,
            "unavailable" => DayStatus::Unavailable,
            _ => DayStatus::Bench,
        }
    }
    pub fn is_rest(self) -> bool {
        !matches!(self, DayStatus::Working | DayStatus::Bench)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RosterStatus {
    Draft,
    InReview,
    Approved,
    Published,
    Archived,
}

impl RosterStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            RosterStatus::Draft => "draft",
            RosterStatus::InReview => "in_review",
            RosterStatus::Approved => "approved",
            RosterStatus::Published => "published",
            RosterStatus::Archived => "archived",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "in_review" => RosterStatus::InReview,
            "approved" => RosterStatus::Approved,
            "published" => RosterStatus::Published,
            "archived" => RosterStatus::Archived,
            _ => RosterStatus::Draft,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strategy {
    Balanced,
    ProtectOffs,
    CoverageFirst,
}

impl Strategy {
    pub fn parse(s: &str) -> Self {
        match s {
            "protect_offs" => Strategy::ProtectOffs,
            "coverage_first" => Strategy::CoverageFirst,
            _ => Strategy::Balanced,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Strategy::Balanced => "balanced",
            Strategy::ProtectOffs => "protect_offs",
            Strategy::CoverageFirst => "coverage_first",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pod {
    pub id: Id,
    pub name: String,
    pub lead_id: Option<Id>,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Employee {
    pub id: Id,
    pub name: String,
    pub email: String,
    pub pod_id: Id,
    pub role: Role,
    pub weekly_off_days: Vec<u32>,
    pub preferred_off_day: Option<u32>,
    pub shift: Shift,
    pub active: bool,
    pub joined_on: NaiveDate,
    pub hue: i32,
}

impl Employee {
    pub fn is_schedulable(&self) -> bool {
        self.active && self.role != Role::Manager
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Brand {
    pub id: Id,
    pub name: String,
    pub code: String,
    pub pod_id: Id,
    pub color: String,
    pub calendar: OperatingCalendar,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Process {
    pub id: Id,
    pub brand_id: Id,
    pub name: String,
    pub code: String,
    pub calendar: Option<OperatingCalendar>,
    pub min_weekday: u32,
    pub min_weekend: u32,
    pub min_holiday: u32,
    /// Shift window this process runs in. `None` means any shift can cover it.
    #[serde(default)]
    pub shift: Option<Shift>,
}

impl Process {
    pub fn calendar_for(&self, brand: &Brand) -> OperatingCalendar {
        self.calendar.unwrap_or(brand.calendar)
    }

    /// A process with a shift window can only be covered by someone on that shift:
    /// the declared windows overlap (8-17, 10-19, 13-22), so two shifts in one day collide.
    pub fn accepts(&self, emp: &Employee) -> bool {
        match self.shift {
            None => true,
            Some(required) => required == emp.shift,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assignment {
    pub id: Id,
    pub employee_id: Id,
    pub brand_id: Id,
    pub process_id: Option<Id>,
    pub is_primary: bool,
}

impl Assignment {
    pub fn covers(&self, process: &Process) -> bool {
        self.brand_id == process.brand_id
            && (self.process_id.is_none() || self.process_id == Some(process.id))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageOverride {
    pub id: Id,
    pub process_id: Id,
    pub date: NaiveDate,
    pub min_staff: u32,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Holiday {
    pub id: Id,
    pub date: NaiveDate,
    pub name: String,
    pub scope: HolidayScope,
    pub scope_id: Option<Id>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Leave {
    pub id: Id,
    pub employee_id: Id,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub kind: LeaveKind,
    pub status: LeaveStatus,
    pub note: String,
}

impl Leave {
    pub fn covers(&self, date: NaiveDate) -> bool {
        self.status == LeaveStatus::Approved
            && date >= self.start_date
            && date <= self.end_date
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Roster {
    pub id: Id,
    pub month: NaiveDate,
    pub name: String,
    pub strategy: Strategy,
    pub status: RosterStatus,
    pub version: i64,
    pub parent_id: Option<Id>,
    pub created_by: String,
    pub created_at: chrono::NaiveDateTime,
    pub published_at: Option<chrono::NaiveDateTime>,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub employee_id: Id,
    pub date: NaiveDate,
    pub status: DayStatus,
    pub brand_id: Option<Id>,
    pub process_id: Option<Id>,
    pub moved_off: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    pub max_consecutive_days: u32,
    pub min_rest_days_per_week: u32,
    pub max_off_moves_per_month: u32,
    pub week_start: u32,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            max_consecutive_days: 6,
            min_rest_days_per_week: 1,
            max_off_moves_per_month: 2,
            week_start: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Critical,
    Warning,
    Info,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub id: String,
    pub code: String,
    pub severity: Severity,
    pub date: Option<NaiveDate>,
    pub employee_id: Option<Id>,
    pub brand_id: Option<Id>,
    pub process_id: Option<Id>,
    pub title: String,
    pub detail: String,
    pub suggestions: Vec<String>,
    pub suggested_employee_ids: Vec<Id>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    pub required_shifts: u32,
    pub filled_shifts: u32,
    pub coverage_pct: f64,
    pub gap_count: u32,
    pub gap_days: u32,
    pub working_days: u32,
    pub offs_honored_pct: f64,
    pub offs_moved: u32,
    pub avg_work_days: f64,
    pub max_work_days: u32,
    pub min_work_days: u32,
    pub workload_spread: u32,
    pub comp_offs_earned: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageCell {
    pub date: NaiveDate,
    pub brand_id: Id,
    pub process_id: Id,
    pub required: u32,
    pub assigned: u32,
}

impl CoverageCell {
    pub fn status(&self) -> &'static str {
        if self.required == 0 {
            "closed"
        } else if self.assigned < self.required {
            "short"
        } else if self.assigned > self.required {
            "over"
        } else {
            "ok"
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventRow {
    pub id: Id,
    pub roster_id: Option<Id>,
    pub kind: String,
    pub message: String,
    pub actor: String,
    pub created_at: chrono::NaiveDateTime,
    pub employee_ids: Vec<Id>,
}

pub fn month_bounds(month: NaiveDate) -> (NaiveDate, NaiveDate) {
    let first = NaiveDate::from_ymd_opt(month.year(), month.month(), 1).unwrap();
    let next = if month.month() == 12 {
        NaiveDate::from_ymd_opt(month.year() + 1, 1, 1).unwrap()
    } else {
        NaiveDate::from_ymd_opt(month.year(), month.month() + 1, 1).unwrap()
    };
    (first, next.pred_opt().unwrap())
}

pub fn days_in_month(month: NaiveDate) -> Vec<NaiveDate> {
    let (start, end) = month_bounds(month);
    let mut out = Vec::new();
    let mut d = start;
    while d <= end {
        out.push(d);
        d = d.succ_opt().unwrap();
    }
    out
}

pub fn weekday_index(date: NaiveDate) -> u32 {
    date.weekday().num_days_from_monday()
}

pub fn is_weekend(date: NaiveDate) -> bool {
    matches!(date.weekday(), Weekday::Sat | Weekday::Sun)
}

pub fn iso_week_key(date: NaiveDate) -> (i32, u32) {
    let w = date.iso_week();
    (w.year(), w.week())
}
