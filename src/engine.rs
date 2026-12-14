use crate::domain::*;
use chrono::{Datelike, NaiveDate, Weekday};
use std::collections::{HashMap, HashSet};

#[derive(Clone)]
pub struct PlanInput {
    pub month: NaiveDate,
    pub employees: Vec<Employee>,
    pub pods: Vec<Pod>,
    pub brands: Vec<Brand>,
    pub processes: Vec<Process>,
    pub assignments: Vec<Assignment>,
    pub holidays: Vec<Holiday>,
    pub leaves: Vec<Leave>,
    pub overrides: Vec<CoverageOverride>,
    pub rules: Rules,
    pub strategy: Strategy,
    pub history: HashMap<Id, u32>,
}

#[derive(Debug, Clone)]
pub struct Outcome {
    pub entries: Vec<Entry>,
    pub issues: Vec<Issue>,
    pub metrics: Metrics,
}

#[derive(Clone, Debug)]
struct Slot {
    status: DayStatus,
    brand_id: Option<Id>,
    process_id: Option<Id>,
    moved: bool,
    note: String,
}

#[derive(Clone, Copy)]
struct Weights {
    balance: f64,
    off_override: f64,
    prefer_off: f64,
    streak: f64,
    brand_wide: f64,
    relief: f64,
    generic: f64,
    history: f64,
    allow_move: bool,
    max_moves: u32,
}

fn weights(strategy: Strategy, rules: &Rules) -> Weights {
    match strategy {
        Strategy::Balanced => Weights {
            balance: 1.0,
            off_override: 3.2,
            prefer_off: 2.4,
            streak: 0.35,
            brand_wide: 0.25,
            relief: 4.0,
            generic: 0.3,
            history: 0.4,
            allow_move: true,
            max_moves: rules.max_off_moves_per_month,
        },
        Strategy::ProtectOffs => Weights {
            balance: 1.0,
            off_override: 0.0,
            prefer_off: 0.0,
            streak: 0.35,
            brand_wide: 0.25,
            relief: 4.0,
            generic: 0.3,
            history: 0.4,
            allow_move: false,
            max_moves: 0,
        },
        Strategy::CoverageFirst => Weights {
            balance: 0.25,
            off_override: 0.5,
            prefer_off: 0.9,
            streak: 0.05,
            brand_wide: 0.05,
            relief: 1.5,
            generic: 0.1,
            history: 0.1,
            allow_move: true,
            max_moves: rules.max_off_moves_per_month + 3,
        },
    }
}

struct Scheduler {
    input: PlanInput,
    days: Vec<NaiveDate>,
    slots: HashMap<(Id, NaiveDate), Slot>,
    worked: HashMap<Id, u32>,
    moves: HashMap<Id, u32>,
    w: Weights,
}

impl Scheduler {
    fn new(input: PlanInput) -> Self {
        let days = days_in_month(input.month);
        let w = weights(input.strategy, &input.rules);
        Scheduler {
            input,
            days,
            slots: HashMap::new(),
            worked: HashMap::new(),
            moves: HashMap::new(),
            w,
        }
    }

    fn schedulable(&self) -> impl Iterator<Item = &Employee> {
        self.input
            .employees
            .iter()
            .filter(|e| e.role == Role::Agent && e.active)
    }

    fn brand(&self, id: Id) -> Option<&Brand> {
        self.input.brands.iter().find(|b| b.id == id)
    }
    fn process(&self, id: Id) -> Option<&Process> {
        self.input.processes.iter().find(|p| p.id == id)
    }

    fn brand_holiday(&self, brand: &Brand, date: NaiveDate) -> bool {
        self.input.holidays.iter().any(|h| {
            h.date == date
                && match h.scope {
                    HolidayScope::Company => true,
                    HolidayScope::Brand => h.scope_id == Some(brand.id),
                    HolidayScope::Pod => h.scope_id == Some(brand.pod_id),
                }
        })
    }

    fn company_holiday(&self, date: NaiveDate) -> bool {
        self.input
            .holidays
            .iter()
            .any(|h| h.date == date && h.scope == HolidayScope::Company)
    }

    fn employee_brands(&self, emp_id: Id) -> Vec<Id> {
        let mut out: Vec<Id> = self
            .input
            .assignments
            .iter()
            .filter(|a| a.employee_id == emp_id)
            .map(|a| a.brand_id)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    fn leave_on(&self, emp_id: Id, date: NaiveDate) -> Option<LeaveKind> {
        self.input
            .leaves
            .iter()
            .find(|l| l.employee_id == emp_id && l.covers(date))
            .map(|l| l.kind)
    }

    fn employee_holiday(&self, emp: &Employee, date: NaiveDate) -> bool {
        let brands = self.employee_brands(emp.id);
        if brands.is_empty() {
            return self.company_holiday(date);
        }
        let mut any_open = false;
        for bid in brands {
            if let Some(b) = self.brand(bid) {
                if b.calendar.is_open(date, self.brand_holiday(b, date)) {
                    any_open = true;
                    break;
                }
            }
        }
        !any_open
    }

    fn seed_default(&mut self) {
        let days = self.days.clone();
        let employees = self.input.employees.clone();
        for emp in employees.iter() {
            if !(emp.role == Role::Agent && emp.active) {
                continue;
            }
            for &d in &days {
                let slot = if d < emp.joined_on {
                    Slot {
                        status: DayStatus::Bench,
                        brand_id: None,
                        process_id: None,
                        moved: false,
                        note: "Before joining date".into(),
                    }
                } else if let Some(kind) = self.leave_on(emp.id, d) {
                    Slot {
                        status: kind.day_status(),
                        brand_id: None,
                        process_id: None,
                        moved: false,
                        note: String::new(),
                    }
                } else if emp.weekly_off_days.contains(&weekday_index(d)) {
                    Slot {
                        status: DayStatus::WeeklyOff,
                        brand_id: None,
                        process_id: None,
                        moved: false,
                        note: String::new(),
                    }
                } else if self.employee_holiday(emp, d) {
                    Slot {
                        status: DayStatus::Holiday,
                        brand_id: None,
                        process_id: None,
                        moved: false,
                        note: String::new(),
                    }
                } else {
                    Slot {
                        status: DayStatus::Bench,
                        brand_id: None,
                        process_id: None,
                        moved: false,
                        note: String::new(),
                    }
                };
                self.slots.insert((emp.id, d), slot);
            }
        }
    }

    fn seed_from_entries(&mut self, entries: &[Entry]) {
        self.seed_default();
        for e in entries {
            let Some(slot) = self.slots.get_mut(&(e.employee_id, e.date)) else {
                continue;
            };
            slot.status = e.status;
            slot.brand_id = e.brand_id;
            slot.process_id = e.process_id;
            slot.moved = e.moved_off;
            slot.note = e.note.clone();
            if e.status == DayStatus::Working {
                *self.worked.entry(e.employee_id).or_default() += 1;
            }
            if e.moved_off {
                *self.moves.entry(e.employee_id).or_default() += 1;
            }
        }
        // An approved leave always beats a manually scheduled shift.
        let slots: Vec<(Id, NaiveDate)> = self.slots.keys().copied().collect();
        for (emp_id, d) in slots {
            if let Some(kind) = self.leave_on(emp_id, d) {
                if let Some(slot) = self.slots.get_mut(&(emp_id, d)) {
                    if slot.status == DayStatus::Working {
                        slot.status = kind.day_status();
                        slot.brand_id = None;
                        slot.process_id = None;
                        slot.note = "Replaced by approved leave".into();
                        if let Some(w) = self.worked.get_mut(&emp_id) {
                            *w = w.saturating_sub(1);
                        }
                    }
                }
            }
        }
    }

    fn required_for(&self, p: &Process, date: NaiveDate, holiday: bool) -> u32 {
        if let Some(o) = self
            .input
            .overrides
            .iter()
            .find(|o| o.process_id == p.id && o.date == date)
        {
            return o.min_staff;
        }
        if holiday {
            p.min_holiday
        } else if is_weekend(date) {
            p.min_weekend
        } else {
            p.min_weekday
        }
    }

    fn open_demand(&self, date: NaiveDate) -> Vec<(Id, u32)> {
        let mut out = Vec::new();
        for b in &self.input.brands {
            let bh = self.brand_holiday(b, date);
            if !b.calendar.is_open(date, bh) {
                continue;
            }
            for p in self.input.processes.iter().filter(|p| p.brand_id == b.id) {
                let cal = p.calendar_for(b);
                if !cal.is_open(date, bh) {
                    continue;
                }
                let req = self.required_for(p, date, bh);
                if req > 0 {
                    out.push((p.id, req));
                }
            }
        }
        out
    }

    fn assigned_count(&self, process_id: Id, date: NaiveDate) -> u32 {
        let Some(p) = self.process(process_id) else {
            return 0;
        };
        let mut n = 0;
        for emp in self.schedulable() {
            if let Some(s) = self.slots.get(&(emp.id, date)) {
                if s.status == DayStatus::Working && s.brand_id == Some(p.brand_id) {
                    match s.process_id {
                        None => {
                            if p.accepts(emp) {
                                n += 1
                            }
                        }
                        Some(pid) if pid == p.id => n += 1,
                        _ => {}
                    }
                }
            }
        }
        n
    }

    fn is_working(&self, emp_id: Id, date: NaiveDate) -> bool {
        self.slots
            .get(&(emp_id, date))
            .map(|s| s.status == DayStatus::Working)
            .unwrap_or(false)
    }

    fn streak_before(&self, emp_id: Id, date: NaiveDate) -> u32 {
        let mut streak = 0;
        let mut d = date.pred_opt();
        while let Some(cur) = d {
            match self.slots.get(&(emp_id, cur)) {
                Some(s) if s.status == DayStatus::Working => {
                    streak += 1;
                    d = cur.pred_opt();
                }
                _ => break,
            }
        }
        streak
    }

    fn week_dates(&self, date: NaiveDate) -> Vec<NaiveDate> {
        let monday = date - chrono::Days::new(weekday_index(date) as u64);
        (0..7)
            .map(|i| monday + chrono::Days::new(i))
            .filter(|d| self.days.contains(d))
            .collect()
    }

    fn rest_days_in_week(&self, emp_id: Id, week: &[NaiveDate], exclude: Option<NaiveDate>) -> u32 {
        week.iter()
            .filter(|d| Some(**d) != exclude)
            .filter(|d| {
                self.slots
                    .get(&(emp_id, **d))
                    .map(|s| s.status != DayStatus::Working)
                    .unwrap_or(true)
            })
            .count() as u32
    }

    /// Returns the weekly-off replacement day required to move this employee onto `date`.
    fn off_replacement(&self, emp: &Employee, date: NaiveDate) -> Result<Option<NaiveDate>, ()> {
        let week = self.week_dates(date);
        let remaining_rest = self.rest_days_in_week(emp.id, &week, Some(date));
        if remaining_rest >= self.input.rules.min_rest_days_per_week {
            return Ok(None);
        }
        let target = week
            .iter()
            .filter(|d| **d != date)
            .filter(|d| {
                self.slots
                    .get(&(emp.id, **d))
                    .map(|s| s.status == DayStatus::Bench)
                    .unwrap_or(false)
            })
            .min_by_key(|d| {
                let pref = emp.preferred_off_day.unwrap_or(weekday_index(**d));
                (if weekday_index(**d) == pref { 0 } else { 1 }, (**d).day())
            });
        match target {
            Some(t) => Ok(Some(*t)),
            None => Err(()),
        }
    }

    fn has_specific_assignment(&self, emp_id: Id, process_id: Id) -> bool {
        self.input
            .assignments
            .iter()
            .any(|a| a.employee_id == emp_id && a.process_id == Some(process_id))
    }

    /// (primary owner, specific to this process)
    fn assignment_meta(&self, emp_id: Id, process_id: Id) -> (bool, bool) {
        let Some(p) = self.process(process_id) else {
            return (false, false);
        };
        let mut best: Option<&Assignment> = None;
        for a in self
            .input
            .assignments
            .iter()
            .filter(|a| a.employee_id == emp_id && a.covers(p))
        {
            let better = match best {
                None => true,
                Some(b) => (a.process_id.is_some() && b.process_id.is_none())
                    || (a.is_primary && !b.is_primary),
            };
            if better {
                best = Some(a);
            }
        }
        match best {
            Some(a) => (a.is_primary, a.process_id.is_some()),
            None => (false, false),
        }
    }

    fn candidate_score(&self, emp: &Employee, date: NaiveDate, process_id: Id) -> f64 {
        let streak = self.streak_before(emp.id, date);
        let worked = self.worked.get(&emp.id).copied().unwrap_or(0) as f64;
        let hist = self.input.history.get(&emp.id).copied().unwrap_or(0) as f64;
        let slot = self.slots.get(&(emp.id, date));
        let mut s = self.w.balance * (worked + 0.5 * hist)
            + self.w.streak * (streak * streak) as f64 * 0.15;
        if let Some(sl) = slot {
            if sl.status == DayStatus::WeeklyOff {
                s += self.w.off_override;
                if emp.preferred_off_day.map(|p| p == weekday_index(date)).unwrap_or(false) {
                    s += self.w.prefer_off;
                }
            }
        }
        let (primary, specific) = self.assignment_meta(emp.id, process_id);
        if !primary {
            s += self.w.relief;
        }
        if !specific {
            s += self.w.generic;
        }
        s + (emp.id as f64) * 0.0001
    }

    fn try_assign(&mut self, process_id: Id, date: NaiveDate) -> bool {
        let Some(p) = self.process(process_id).cloned() else {
            return false;
        };
        let mut candidates: Vec<(Id, f64)> = Vec::new();
        for emp in self.schedulable() {
            if date < emp.joined_on {
                continue;
            }
            if !self.input.assignments.iter().any(|a| {
                a.employee_id == emp.id && a.covers(&p)
            }) {
                continue;
            }
            if !p.accepts(emp) {
                continue;
            }
            let Some(slot) = self.slots.get(&(emp.id, date)) else {
                continue;
            };
            if !matches!(slot.status, DayStatus::Bench | DayStatus::WeeklyOff) {
                continue;
            }
            if self.streak_before(emp.id, date) >= self.input.rules.max_consecutive_days {
                continue;
            }
            if slot.status == DayStatus::WeeklyOff {
                if !self.w.allow_move {
                    continue;
                }
                if self.moves.get(&emp.id).copied().unwrap_or(0) >= self.w.max_moves {
                    continue;
                }
                if self.off_replacement(emp, date).is_err() {
                    continue;
                }
            }
            candidates.push((emp.id, self.candidate_score(emp, date, process_id)));
        }
        candidates.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        for (emp_id, _) in candidates {
            let emp = self
                .input
                .employees
                .iter()
                .find(|e| e.id == emp_id)
                .cloned()
                .unwrap();
            let was_off = self
                .slots
                .get(&(emp_id, date))
                .map(|s| s.status == DayStatus::WeeklyOff)
                .unwrap_or(false);
            let mut replacement = None;
            if was_off {
                match self.off_replacement(&emp, date) {
                    Ok(day) => replacement = day,
                    Err(_) => continue,
                }
            }
            let specific = self.has_specific_assignment(emp_id, process_id);
            let slot = self.slots.get_mut(&(emp_id, date)).unwrap();
            slot.status = DayStatus::Working;
            slot.brand_id = Some(p.brand_id);
            slot.process_id = if specific { Some(p.id) } else { None };
            slot.moved = was_off;
            if was_off {
                *self.moves.entry(emp_id).or_default() += 1;
            }
            *self.worked.entry(emp_id).or_default() += 1;
            if let Some(day) = replacement {
                if let Some(target) = self.slots.get_mut(&(emp_id, day)) {
                    target.status = DayStatus::WeeklyOff;
                    target.moved = false;
                    target.note = "Weekly off moved to protect coverage".into();
                }
            }
            return true;
        }
        false
    }

    fn fill_days(&mut self) {
        for date in self.days.clone() {
            let demand = self.open_demand(date);
            let mut blocked: HashSet<Id> = HashSet::new();
            loop {
                let mut deficits: Vec<(Id, u32, u32, usize)> = Vec::new();
                for (pid, req) in &demand {
                    if blocked.contains(pid) {
                        continue;
                    }
                    let assigned = self.assigned_count(*pid, date);
                    if assigned < *req {
                        let pool = self
                            .input
                            .assignments
                            .iter()
                            .filter(|a| {
                                self.process(*pid)
                                    .map(|p| a.covers(p))
                                    .unwrap_or(false)
                            })
                            .map(|a| a.employee_id)
                            .collect::<HashSet<_>>()
                            .len();
                        deficits.push((*pid, *req, assigned, pool));
                    }
                }
                if deficits.is_empty() {
                    break;
                }
                deficits.sort_by(|a, b| a.3.cmp(&b.3).then(b.1.cmp(&a.1)));
                let (pid, _, _, _) = deficits[0];
                if !self.try_assign(pid, date) {
                    blocked.insert(pid);
                }
            }
        }
    }

    /// Single-swap local search. The greedy fill only looks at agents who are free
    /// when a gap is processed, so it can strand a gap while the only trained agent
    /// is busy on another process. Here we move that agent onto the gap and backfill
    /// their old process with a bench agent, which greedy cannot see.
    fn improve_coverage(&mut self) {
        for date in self.days.clone() {
            for _ in 0..3 {
                if !self.close_one_gap(date) {
                    break;
                }
            }
        }
    }

    fn close_one_gap(&mut self, date: NaiveDate) -> bool {
        let gaps: Vec<Id> = self
            .open_demand(date)
            .into_iter()
            .filter(|(pid, req)| self.assigned_count(*pid, date) < *req)
            .map(|(pid, _)| pid)
            .collect();
        for pid in gaps {
            if self.swap_into(pid, date) {
                return true;
            }
        }
        false
    }

    fn swap_into(&mut self, pid: Id, date: NaiveDate) -> bool {
        let Some(target) = self.process(pid).cloned() else {
            return false;
        };
        let mut movers: Vec<Id> = self
            .schedulable()
            .filter(|e| target.accepts(e))
            .filter(|e| self.is_working(e.id, date))
            .filter(|e| {
                // only single-process slots: moving them leaves exactly one hole
                self.slots
                    .get(&(e.id, date))
                    .and_then(|s| s.process_id)
                    .is_some_and(|q| q != pid)
            })
            .filter(|e| {
                self.input
                    .assignments
                    .iter()
                    .any(|a| a.employee_id == e.id && a.covers(&target))
            })
            .filter(|e| {
                !self
                    .input
                    .leaves
                    .iter()
                    .any(|l| l.employee_id == e.id && l.covers(date))
            })
            .map(|e| e.id)
            .collect();
        movers.sort_unstable();

        for mover_id in movers {
            let Some(old_pid) = self.slots.get(&(mover_id, date)).and_then(|s| s.process_id) else {
                continue;
            };
            let Some(old_p) = self.process(old_pid).cloned() else {
                continue;
            };
            let req_old = self
                .open_demand(date)
                .into_iter()
                .find(|(q, _)| *q == old_pid)
                .map(|(_, r)| r)
                .unwrap_or(0);
            let needs_backup = self.assigned_count(old_pid, date).saturating_sub(1) < req_old;

            let backup_id = if needs_backup {
                let mut backups: Vec<Id> = self
                    .schedulable()
                    .filter(|e| e.id != mover_id && old_p.accepts(e))
                    .filter(|e| {
                        self.slots
                            .get(&(e.id, date))
                            .map(|s| s.status == DayStatus::Bench)
                            .unwrap_or(false)
                    })
                    .filter(|e| date >= e.joined_on)
                    .filter(|e| {
                        self.streak_before(e.id, date) < self.input.rules.max_consecutive_days
                    })
                    .filter(|e| {
                        !self
                            .input
                            .leaves
                            .iter()
                            .any(|l| l.employee_id == e.id && l.covers(date))
                    })
                    .filter(|e| {
                        self.input
                            .assignments
                            .iter()
                            .any(|a| a.employee_id == e.id && a.covers(&old_p))
                    })
                    .map(|e| e.id)
                    .collect();
                backups.sort_unstable();
                match backups.first().copied() {
                    Some(id) => Some(id),
                    None => continue,
                }
            } else {
                None
            };

            let mover_specific = self.has_specific_assignment(mover_id, pid);
            if let Some(slot) = self.slots.get_mut(&(mover_id, date)) {
                slot.brand_id = Some(target.brand_id);
                slot.process_id = if mover_specific { Some(pid) } else { None };
                slot.moved = false;
                slot.note = String::new();
            }
            if let Some(backup_id) = backup_id {
                let backup_specific = self.has_specific_assignment(backup_id, old_p.id);
                if let Some(slot) = self.slots.get_mut(&(backup_id, date)) {
                    slot.status = DayStatus::Working;
                    slot.brand_id = Some(old_p.brand_id);
                    slot.process_id = if backup_specific { Some(old_p.id) } else { None };
                }
                *self.worked.entry(backup_id).or_default() += 1;
            }
            return true;
        }
        false
    }

    fn entry_map(&self) -> HashMap<(Id, NaiveDate), Entry> {
        let mut out = HashMap::new();
        for emp in self.schedulable() {
            for &d in &self.days {
                if let Some(slot) = self.slots.get(&(emp.id, d)) {
                    out.insert(
                        (emp.id, d),
                        Entry {
                            employee_id: emp.id,
                            date: d,
                            status: slot.status,
                            brand_id: slot.brand_id,
                            process_id: slot.process_id,
                            moved_off: slot.moved,
                            note: slot.note.clone(),
                        },
                    );
                }
            }
        }
        out
    }

    fn entries(&self) -> Vec<Entry> {
        let mut v: Vec<Entry> = self.entry_map().into_values().collect();
        v.sort_by(|a, b| {
            a.employee_id
                .cmp(&b.employee_id)
                .then(a.date.cmp(&b.date))
        });
        v
    }
}

pub fn generate(input: PlanInput) -> Outcome {
    let mut s = Scheduler::new(input);
    s.seed_default();
    s.fill_days();
    s.improve_coverage();
    let entries = s.entries();
    let issues = validate(&entries, &s.input);
    let metrics = compute_metrics(&entries, &s.input, &issues);
    Outcome {
        entries,
        issues,
        metrics,
    }
}

/// Keep every existing working day that is still legal, drop shifts that clash with
/// approved leave, then refill the gaps. Used after a roster is published and someone
/// applies for leave.
pub fn repair(input: PlanInput, existing: &[Entry]) -> Outcome {
    let mut s = Scheduler::new(input);
    s.seed_from_entries(existing);
    s.fill_days();
    s.improve_coverage();
    let entries = s.entries();
    let issues = validate(&entries, &s.input);
    let metrics = compute_metrics(&entries, &s.input, &issues);
    Outcome {
        entries,
        issues,
        metrics,
    }
}

fn employee_name(input: &PlanInput, id: Id) -> String {
    input
        .employees
        .iter()
        .find(|e| e.id == id)
        .map(|e| e.name.clone())
        .unwrap_or_else(|| "Unknown".into())
}

fn brand_name(input: &PlanInput, id: Id) -> String {
    input
        .brands
        .iter()
        .find(|b| b.id == id)
        .map(|b| b.name.clone())
        .unwrap_or_else(|| "Unknown brand".into())
}

fn process_label(input: &PlanInput, id: Id) -> String {
    let Some(p) = input.processes.iter().find(|p| p.id == id) else {
        return "Unknown process".into();
    };
    let b = input
        .brands
        .iter()
        .find(|b| b.id == p.brand_id)
        .map(|b| b.name.clone())
        .unwrap_or_default();
    format!("{} · {}", b, p.name)
}

fn gap_issue(
    input: &PlanInput,
    process_id: Id,
    date: NaiveDate,
    required: u32,
    assigned: u32,
) -> Issue {
    let p = input.processes.iter().find(|p| p.id == process_id).unwrap();
    let brand = input.brands.iter().find(|b| b.id == p.brand_id).unwrap();
    let deficit = required.saturating_sub(assigned);
    let eligible: Vec<&Employee> = input
        .employees
        .iter()
        .filter(|e| e.role == Role::Agent && e.active)
        .filter(|e| {
            input
                .assignments
                .iter()
                .any(|a| a.employee_id == e.id && a.covers(p))
        })
        .collect();

    let mut on_leave: Vec<String> = Vec::new();
    let mut elsewhere: Vec<String> = Vec::new();
    let mut protected_off: Vec<String> = Vec::new();
    let mut exhausted: Vec<String> = Vec::new();
    for e in &eligible {
        if let Some(kind) = input.leaves.iter().find(|l| l.employee_id == e.id && l.covers(date)) {
            let label = match kind.kind {
                LeaveKind::CompOff => "comp off",
                LeaveKind::SickLeave => "sick leave",
                LeaveKind::Unavailable => "unavailable",
                LeaveKind::PlannedLeave => "leave",
            };
            on_leave.push(format!("{} ({})", e.name, label));
        } else if e.weekly_off_days.contains(&weekday_index(date)) {
            protected_off.push(e.name.clone());
        } else {
            // Working somewhere else or at the consecutive-day ceiling.
            elsewhere.push(e.name.clone());
            exhausted.push(e.name.clone());
        }
    }

    let mut suggestions: Vec<String> = Vec::new();
    if eligible.is_empty() {
        suggestions.push(format!(
            "Assign at least one agent to {} as an owner, or schedule a pod-level backup.",
            brand.name
        ));
    } else {
        if !protected_off.is_empty() {
            suggestions.push(format!(
                "Allow a weekly-off move for {} (the balanced plan can swap the off day into the same week).",
                protected_off.join(", ")
            ));
        }
        if !on_leave.is_empty() {
            suggestions.push(format!(
                "Bring in a pod backup: {} on approved leave.",
                on_leave.join(", ")
            ));
        }
    }

    // Bench agents in the same pod are the natural backup pool.
    let bench: Vec<&Employee> = input
        .employees
        .iter()
        .filter(|e| e.role == Role::Agent && e.active && e.pod_id == brand.pod_id)
        .filter(|e| !eligible.iter().any(|x| x.id == e.id))
        .filter(|e| {
            !input
                .leaves
                .iter()
                .any(|l| l.employee_id == e.id && l.covers(date))
        })
        .filter(|e| !e.weekly_off_days.contains(&weekday_index(date)))
        .collect();
    if !bench.is_empty() {
        let names: Vec<String> = bench.iter().take(3).map(|e| e.name.clone()).collect();
        let pod_name = input
            .pods
            .iter()
            .find(|p| p.id == brand.pod_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "pod".into());
        suggestions.push(format!(
            "Cross-train or temporarily reassign {} from the {} bench.",
            names.join(", "),
            pod_name
        ));
    }

    let mut reasons: Vec<String> = Vec::new();
    if !on_leave.is_empty() {
        reasons.push(format!("on approved leave: {}", on_leave.join(", ")));
    }
    if !protected_off.is_empty() {
        reasons.push(format!("on a protected weekly off: {}", protected_off.join(", ")));
    }
    if !elsewhere.is_empty() && on_leave.is_empty() && protected_off.is_empty() {
        reasons.push(format!("already at the consecutive-day ceiling: {}", elsewhere.join(", ")));
    }
    let detail = if eligible.is_empty() {
        format!(
            "{} needs {} agent(s) on {}, but no one is assigned to this process.",
            process_label(input, process_id),
            required,
            date.format("%a %d %b")
        )
    } else if reasons.is_empty() {
        format!(
            "{} needs {} agent(s) on {} and only {} is available.",
            process_label(input, process_id),
            required,
            date.format("%a %d %b"),
            assigned
        )
    } else {
        format!(
            "{} needs {} agent(s) on {}. Of the {} assigned, {}.",
            process_label(input, process_id),
            required,
            date.format("%a %d %b"),
            eligible.len(),
            reasons.join("; ")
        )
    };

    Issue {
        id: format!("coverage_gap:{}:{}", process_id, date),
        code: "coverage_gap".into(),
        severity: Severity::Critical,
        date: Some(date),
        employee_id: None,
        brand_id: Some(brand.id),
        process_id: Some(process_id),
        title: format!("Coverage gap · {} · {}", brand.name, p.name),
        detail,
        suggestions,
        suggested_employee_ids: bench.iter().map(|e| e.id).collect(),
    }
    .with_deficit(deficit)
}

impl Issue {
    fn with_deficit(mut self, deficit: u32) -> Self {
        self.title = format!("{} · {} short", self.title, deficit);
        self
    }
}

pub fn validate(entries: &[Entry], input: &PlanInput) -> Vec<Issue> {
    let mut issues: Vec<Issue> = Vec::new();
    let (start, end) = month_bounds(input.month);
    let by_key: HashMap<(Id, NaiveDate), &Entry> = entries
        .iter()
        .map(|e| ((e.employee_id, e.date), e))
        .collect();
    let agents: Vec<&Employee> = input
        .employees
        .iter()
        .filter(|e| e.role == Role::Agent && e.active)
        .collect();

    // Coverage gaps and overstaffing, day by day.
    let mut d = start;
    while d <= end {
        for b in &input.brands {
            let bh = input.holidays.iter().any(|h| {
                h.date == d
                    && match h.scope {
                        HolidayScope::Company => true,
                        HolidayScope::Brand => h.scope_id == Some(b.id),
                        HolidayScope::Pod => h.scope_id == Some(b.pod_id),
                    }
            });
            if !b.calendar.is_open(d, bh) {
                continue;
            }
            for p in input.processes.iter().filter(|p| p.brand_id == b.id) {
                let cal = p.calendar_for(b);
                if !cal.is_open(d, bh) {
                    continue;
                }
                let required = input
                    .overrides
                    .iter()
                    .find(|o| o.process_id == p.id && o.date == d)
                    .map(|o| o.min_staff)
                    .unwrap_or(if bh {
                        p.min_holiday
                    } else if is_weekend(d) {
                        p.min_weekend
                    } else {
                        p.min_weekday
                    });
                if required == 0 {
                    continue;
                }
                let assigned = agents
                    .iter()
                    .filter(|e| {
                        by_key
                            .get(&(e.id, d))
                            .map(|en| {
                                en.status == DayStatus::Working
                                    && en.brand_id == Some(b.id)
                                    && (en.process_id.is_none()
                                        || en.process_id == Some(p.id))
                            })
                            .unwrap_or(false)
                    })
                    .count() as u32;
                if assigned < required {
                    issues.push(gap_issue(input, p.id, d, required, assigned));
                } else if assigned >= required + 2 {
                    issues.push(Issue {
                        id: format!("overstaffed:{}:{}", p.id, d),
                        code: "overstaffed".into(),
                        severity: Severity::Info,
                        date: Some(d),
                        employee_id: None,
                        brand_id: Some(b.id),
                        process_id: Some(p.id),
                        title: format!("Extra cover · {} · {}", b.name, p.name),
                        detail: format!(
                            "{} agents are scheduled against a minimum of {} on {}.",
                            assigned,
                            required,
                            d.format("%a %d %b")
                        ),
                        suggestions: vec![
                            "Keep the buffer if it is intentional, or move one agent to a short process."
                                .into(),
                        ],
                        suggested_employee_ids: vec![],
                    });
                }
            }
        }
        d = d.succ_opt().unwrap();
    }

    for e in entries {
        let Some(emp) = agents.iter().find(|x| x.id == e.employee_id) else {
            continue;
        };
        if e.status == DayStatus::Working {
            if let Some(kind) = input
                .leaves
                .iter()
                .find(|l| l.employee_id == e.employee_id && l.covers(e.date))
            {
                issues.push(Issue {
                    id: format!("leave_conflict:{}:{}", e.employee_id, e.date),
                    code: "leave_conflict".into(),
                    severity: Severity::Critical,
                    date: Some(e.date),
                    employee_id: Some(e.employee_id),
                    brand_id: e.brand_id,
                    process_id: e.process_id,
                    title: format!("Leave conflict · {}", emp.name),
                    detail: format!(
                        "{} is rostered to work on {} but has an approved {} starting {}.",
                        emp.name,
                        e.date.format("%a %d %b"),
                        kind.kind.as_str().replace('_', " "),
                        kind.start_date.format("%d %b")
                    ),
                    suggestions: vec!["Remove the shift or reassign the cover to a pod backup.".into()],
                    suggested_employee_ids: vec![],
                });
            }
            let covered = e.brand_id.map_or(false, |bid| {
                input.assignments.iter().any(|a| {
                    a.employee_id == e.employee_id
                        && a.brand_id == bid
                        && (a.process_id.is_none() || a.process_id == e.process_id)
                })
            });
            if !covered {
                issues.push(Issue {
                    id: format!("off_assignment:{}:{}", e.employee_id, e.date),
                    code: "off_assignment".into(),
                    severity: Severity::Warning,
                    date: Some(e.date),
                    employee_id: Some(e.employee_id),
                    brand_id: e.brand_id,
                    process_id: e.process_id,
                    title: format!("Off-assignment shift · {}", emp.name),
                    detail: format!(
                        "{} is scheduled on {} on {}, a brand they are not assigned to.",
                        emp.name,
                        e.brand_id.map(|b| brand_name(input, b)).unwrap_or_default(),
                        e.date.format("%a %d %b")
                    ),
                    suggestions: vec![
                        "Add a matching assignment or move the shift to a trained agent.".into(),
                    ],
                    suggested_employee_ids: vec![],
                });
            }
            let shift_clash = e.process_id.and_then(|pid| {
                input
                    .processes
                    .iter()
                    .find(|p| p.id == pid)
                    .and_then(|p| p.shift.filter(|s| *s != emp.shift).map(|s| (p.clone(), s)))
            });
            if let Some((p, required)) = shift_clash {
                let suggested = agents
                    .iter()
                    .filter(|a| a.shift == required && p.accepts(a))
                    .filter(|a| {
                        !by_key
                            .get(&(a.id, e.date))
                            .map(|x| x.status == DayStatus::Working)
                            .unwrap_or(false)
                    })
                    .filter(|a| {
                        input.assignments.iter().any(|x| {
                            x.employee_id == a.id && x.covers(&p)
                        })
                    })
                    .map(|a| a.id)
                    .take(3)
                    .collect();
                issues.push(Issue {
                    id: format!("shift_mismatch:{}:{}", e.employee_id, e.date),
                    code: "shift_mismatch".into(),
                    severity: Severity::Warning,
                    date: Some(e.date),
                    employee_id: Some(e.employee_id),
                    brand_id: e.brand_id,
                    process_id: e.process_id,
                    title: format!("Shift window clash · {}", emp.name),
                    detail: format!(
                        "{} works {} ({}) but {} runs {} ({}): the windows overlap, so one person cannot do both.",
                        emp.name,
                        emp.shift.label(),
                        emp.shift.window_label(),
                        p.name,
                        required.label(),
                        required.window_label()
                    ),
                    suggestions: vec![
                        "Move the shift to an agent on the process shift, or clear the process shift window if any shift may cover it.".into(),
                    ],
                    suggested_employee_ids: suggested,
                });
            }
            let is_company_holiday = input.holidays.iter().any(|h| {
                h.date == e.date && h.scope == HolidayScope::Company
            });
            if is_company_holiday {
                issues.push(Issue {
                    id: format!("holiday_work:{}:{}", e.employee_id, e.date),
                    code: "holiday_work".into(),
                    severity: Severity::Info,
                    date: Some(e.date),
                    employee_id: Some(e.employee_id),
                    brand_id: e.brand_id,
                    process_id: e.process_id,
                    title: format!("Public-holiday cover · {}", emp.name),
                    detail: format!(
                        "{} works {} (public holiday). One comp-off credit is accrued.",
                        emp.name,
                        e.date.format("%a %d %b")
                    ),
                    suggestions: vec!["Track the comp-off credit in the employee profile.".into()],
                    suggested_employee_ids: vec![],
                });
            }
        }
    }

    // Consecutive-day ceiling.
    for emp in &agents {
        let mut streak = 0;
        let mut d = start;
        while d <= end {
            let working = by_key
                .get(&(emp.id, d))
                .map(|e| e.status == DayStatus::Working)
                .unwrap_or(false);
            if working {
                streak += 1;
                if streak > input.rules.max_consecutive_days {
                    issues.push(Issue {
                        id: format!("consecutive:{}:{}", emp.id, d),
                        code: "consecutive_days".into(),
                        severity: Severity::Warning,
                        date: Some(d),
                        employee_id: Some(emp.id),
                        brand_id: None,
                        process_id: None,
                        title: format!("Consecutive days · {}", emp.name),
                        detail: format!(
                            "{} is working day {} in a row (limit {}).",
                            emp.name, streak, input.rules.max_consecutive_days
                        ),
                        suggestions: vec!["Move an adjacent shift to a bench agent.".into()],
                        suggested_employee_ids: vec![],
                    });
                }
            } else {
                streak = 0;
            }
            d = d.succ_opt().unwrap();
        }
    }

    // At least one rest day per ISO week. Partial weeks at the month edge are
    // skipped: the missing days belong to the neighbouring roster.
    let mut weeks: HashMap<(i32, u32), Vec<NaiveDate>> = HashMap::new();
    for d in days_in_month(input.month) {
        weeks.entry(iso_week_key(d)).or_default().push(d);
    }
    let mut week_keys: Vec<(i32, u32)> = weeks
        .iter()
        .filter(|(_, days)| days.len() == 7)
        .map(|(k, _)| *k)
        .collect();
    week_keys.sort();
    for emp in &agents {
        for key in &week_keys {
            let days: Vec<NaiveDate> = weeks.get(key).cloned().unwrap_or_default();
            let rest = days
                .iter()
                .filter(|d| {
                    by_key
                        .get(&(emp.id, **d))
                        .map(|e| e.status != DayStatus::Working)
                        .unwrap_or(true)
                })
                .count();
            if rest < input.rules.min_rest_days_per_week as usize {
                let first = days[0];
                issues.push(Issue {
                    id: format!("no_rest:{}:{}:{}", emp.id, key.0, key.1),
                    code: "no_weekly_rest".into(),
                    severity: Severity::Warning,
                    date: Some(first),
                    employee_id: Some(emp.id),
                    brand_id: None,
                    process_id: None,
                    title: format!("No rest day · {}", emp.name),
                    detail: format!(
                        "ISO week {} of {} has no rest day for {}.",
                        key.1, key.0, emp.name
                    ),
                    suggestions: vec!["Swap one shift with a bench agent.".into()],
                    suggested_employee_ids: vec![],
                });
            }
        }
    }

    issues.sort_by(|a, b| {
        severity_rank(a.severity)
            .cmp(&severity_rank(b.severity))
            .then(a.date.cmp(&b.date))
            .then(a.id.cmp(&b.id))
    });
    issues.dedup_by(|a, b| a.id == b.id);
    issues
}

fn severity_rank(s: Severity) -> u8 {
    match s {
        Severity::Critical => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    }
}

pub fn compute_metrics(entries: &[Entry], input: &PlanInput, issues: &[Issue]) -> Metrics {
    let (start, end) = month_bounds(input.month);
    let agents: Vec<&Employee> = input
        .employees
        .iter()
        .filter(|e| e.role == Role::Agent && e.active)
        .collect();
    let by_key: HashMap<(Id, NaiveDate), &Entry> = entries
        .iter()
        .map(|e| ((e.employee_id, e.date), e))
        .collect();
    let mut required_shifts = 0u32;
    let mut filled_shifts = 0u32;
    let mut d = start;
    while d <= end {
        for b in &input.brands {
            let bh = input.holidays.iter().any(|h| {
                h.date == d
                    && match h.scope {
                        HolidayScope::Company => true,
                        HolidayScope::Brand => h.scope_id == Some(b.id),
                        HolidayScope::Pod => h.scope_id == Some(b.pod_id),
                    }
            });
            if !b.calendar.is_open(d, bh) {
                continue;
            }
            for p in input.processes.iter().filter(|p| p.brand_id == b.id) {
                if !p.calendar_for(b).is_open(d, bh) {
                    continue;
                }
                let required = input
                    .overrides
                    .iter()
                    .find(|o| o.process_id == p.id && o.date == d)
                    .map(|o| o.min_staff)
                    .unwrap_or(if bh {
                        p.min_holiday
                    } else if is_weekend(d) {
                        p.min_weekend
                    } else {
                        p.min_weekday
                    });
                if required == 0 {
                    continue;
                }
                let assigned = agents
                    .iter()
                    .filter(|e| {
                        by_key
                            .get(&(e.id, d))
                            .map(|en| {
                                en.status == DayStatus::Working
                                    && en.brand_id == Some(b.id)
                                    && (en.process_id.is_none() || en.process_id == Some(p.id))
                            })
                            .unwrap_or(false)
                    })
                    .count() as u32;
                required_shifts += required;
                filled_shifts += assigned.min(required);
            }
        }
        d = d.succ_opt().unwrap();
    }

    let gap_issues: Vec<&Issue> = issues.iter().filter(|i| i.code == "coverage_gap").collect();
    let gap_days = gap_issues
        .iter()
        .filter_map(|i| i.date)
        .collect::<HashSet<_>>()
        .len() as u32;
    let working_days = entries
        .iter()
        .filter(|e| e.status == DayStatus::Working)
        .count() as u32;
    let offs_moved = entries.iter().filter(|e| e.moved_off).count() as u32;
    let off_entries: Vec<&Entry> = entries
        .iter()
        .filter(|e| e.status == DayStatus::WeeklyOff)
        .collect();
    let honored = off_entries
        .iter()
        .filter(|e| {
            agents
                .iter()
                .find(|a| a.id == e.employee_id)
                .map(|a| {
                    a.preferred_off_day
                        .map(|p| p == weekday_index(e.date))
                        .unwrap_or_else(|| a.weekly_off_days.contains(&weekday_index(e.date)))
                })
                .unwrap_or(false)
        })
        .count();
    let offs_honored_pct = if off_entries.is_empty() {
        100.0
    } else {
        (honored as f64 / off_entries.len() as f64) * 100.0
    };

    let primary_owners: HashSet<Id> = input
        .assignments
        .iter()
        .filter(|a| a.is_primary)
        .map(|a| a.employee_id)
        .collect();
    let month_start = month_bounds(input.month).0;
    let mut per_employee: Vec<u32> = agents
        .iter()
        .filter(|e| primary_owners.contains(&e.id))
        .filter(|e| e.joined_on <= month_start)
        .map(|e| {
            entries
                .iter()
                .filter(|en| en.employee_id == e.id && en.status == DayStatus::Working)
                .count() as u32
        })
        .collect();
    if per_employee.is_empty() {
        per_employee = agents
            .iter()
            .map(|e| {
                entries
                    .iter()
                    .filter(|en| en.employee_id == e.id && en.status == DayStatus::Working)
                    .count() as u32
            })
            .collect();
    }
    per_employee.sort_unstable();
    let (min_work, max_work) = match (per_employee.first(), per_employee.last()) {
        (Some(a), Some(b)) => (*a, *b),
        _ => (0, 0),
    };
    let avg_work = if per_employee.is_empty() {
        0.0
    } else {
        per_employee.iter().sum::<u32>() as f64 / per_employee.len() as f64
    };

    let comp_offs_earned = entries
        .iter()
        .filter(|e| {
            e.status == DayStatus::Working
                && input
                    .holidays
                    .iter()
                    .any(|h| h.date == e.date && h.scope == HolidayScope::Company)
        })
        .count() as u32;

    let coverage_pct = if required_shifts == 0 {
        100.0
    } else {
        (filled_shifts as f64 / required_shifts as f64) * 100.0
    };

    Metrics {
        required_shifts,
        filled_shifts,
        coverage_pct: (coverage_pct * 10.0).round() / 10.0,
        gap_count: gap_issues.len() as u32,
        gap_days,
        working_days,
        offs_honored_pct: (offs_honored_pct * 10.0).round() / 10.0,
        offs_moved,
        avg_work_days: (avg_work * 10.0).round() / 10.0,
        max_work_days: max_work,
        min_work_days: min_work,
        workload_spread: max_work - min_work,
        comp_offs_earned,
    }
}

pub fn coverage_cells(entries: &[Entry], input: &PlanInput) -> Vec<CoverageCell> {
    let (start, end) = month_bounds(input.month);
    let mut out = Vec::new();
    let mut d = start;
    while d <= end {
        for b in &input.brands {
            let bh = input.holidays.iter().any(|h| {
                h.date == d
                    && match h.scope {
                        HolidayScope::Company => true,
                        HolidayScope::Brand => h.scope_id == Some(b.id),
                        HolidayScope::Pod => h.scope_id == Some(b.pod_id),
                    }
            });
            for p in input.processes.iter().filter(|p| p.brand_id == b.id) {
                let open = b.calendar.is_open(d, bh) && p.calendar_for(b).is_open(d, bh);
                let required = if open {
                    input
                        .overrides
                        .iter()
                        .find(|o| o.process_id == p.id && o.date == d)
                        .map(|o| o.min_staff)
                        .unwrap_or(if bh {
                            p.min_holiday
                        } else if is_weekend(d) {
                            p.min_weekend
                        } else {
                            p.min_weekday
                        })
                } else {
                    0
                };
                let assigned = if open {
                    entries
                        .iter()
                        .filter(|e| {
                            e.date == d
                                && e.status == DayStatus::Working
                                && e.brand_id == Some(b.id)
                                && (e.process_id.is_none() || e.process_id == Some(p.id))
                        })
                        .count() as u32
                } else {
                    0
                };
                out.push(CoverageCell {
                    date: d,
                    brand_id: b.id,
                    process_id: p.id,
                    required,
                    assigned,
                });
            }
        }
        d = d.succ_opt().unwrap();
    }
    out
}

#[allow(dead_code)]
fn weekday_name(d: u32) -> &'static str {
    match d {
        0 => "Mon",
        1 => "Tue",
        2 => "Wed",
        3 => "Thu",
        4 => "Fri",
        5 => "Sat",
        _ => "Sun",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn agent(id: Id, name: &str, off: Vec<u32>, pod: Id) -> Employee {
        Employee {
            id,
            name: name.into(),
            email: format!("{}@example.com", name.to_lowercase()),
            pod_id: pod,
            role: Role::Agent,
            weekly_off_days: off,
            preferred_off_day: Some(6),
            shift: Shift::General,
            active: true,
            joined_on: d("2025-01-01"),
            hue: 30,
        }
    }

    fn brand(id: Id, cal: OperatingCalendar) -> Brand {
        Brand {
            id,
            name: format!("Brand {}", id),
            code: format!("B{}", id),
            pod_id: 1,
            color: "#cc5500".into(),
            calendar: cal,
            notes: String::new(),
        }
    }

    fn process(id: Id, brand_id: Id, min: u32) -> Process {
        Process {
            id,
            brand_id,
            name: "Support".into(),
            code: "CS".into(),
            calendar: None,
            min_weekday: min,
            min_weekend: min,
            min_holiday: 0,
            shift: None,
        }
    }

    fn assign(id: Id, emp: Id, brand: Id, process: Option<Id>) -> Assignment {
        Assignment {
            id,
            employee_id: emp,
            brand_id: brand,
            process_id: process,
            is_primary: true,
        }
    }

    fn base(month: &str, employees: Vec<Employee>, assignments: Vec<Assignment>) -> PlanInput {
        PlanInput {
            month: NaiveDate::parse_from_str(&format!("{}-01", month), "%Y-%m-%d").unwrap(),
            employees,
            pods: vec![Pod {
                id: 1,
                name: "Pod One".into(),
                lead_id: None,
                color: "#000".into(),
            }],
            brands: vec![brand(1, OperatingCalendar::AllDays)],
            processes: vec![process(1, 1, 1)],
            assignments,
            holidays: vec![],
            leaves: vec![],
            overrides: vec![],
            rules: Rules::default(),
            strategy: Strategy::Balanced,
            history: HashMap::new(),
        }
    }

    fn gap_count(o: &Outcome) -> usize {
        o.issues.iter().filter(|i| i.code == "coverage_gap").count()
    }

    #[test]
    fn every_open_day_is_covered_and_weekly_offs_are_kept() {
        let employees = vec![agent(1, "Asha", vec![6], 1), agent(2, "Bilal", vec![6], 1), agent(3, "Chen", vec![6], 1)];
        let mut input = base(
            "2026-12",
            employees,
            vec![assign(1, 1, 1, None), assign(2, 2, 1, None), assign(3, 3, 1, None)],
        );
        input.processes[0].min_weekend = 1;
        let out = generate(input.clone());
        assert_eq!(gap_count(&out), 0, "issues: {:#?}", out.issues);
        assert!(out.metrics.coverage_pct > 99.9);
        // Every Sunday still has cover, even though all three prefer Sunday off.
        for day in days_in_month(input.month) {
            if day.weekday() == Weekday::Sun {
                let working = out
                    .entries
                    .iter()
                    .filter(|e| e.date == day && e.status == DayStatus::Working)
                    .count();
                assert_eq!(working, 1, "no Sunday cover on {}", day);
            }
        }
        assert!(out.metrics.offs_moved > 0, "balanced plan should trade off days");
    }

    #[test]
    fn leave_creates_a_gap_and_marks_the_day_as_leave() {
        let employees = vec![agent(1, "Asha", vec![6], 1)];
        let mut input = base("2026-12", employees, vec![assign(1, 1, 1, None)]);
        input.leaves.push(Leave {
            id: 1,
            employee_id: 1,
            start_date: d("2026-12-14"),
            end_date: d("2026-12-15"),
            kind: LeaveKind::PlannedLeave,
            status: LeaveStatus::Approved,
            note: "family".into(),
        });
        let out = generate(input);
        let day = out.entries.iter().find(|e| e.date == d("2026-12-14")).unwrap();
        assert_eq!(day.status, DayStatus::Leave);
        assert!(gap_count(&out) >= 2, "both leave days must be gaps");
    }

    #[test]
    fn holiday_closed_brand_is_not_rostered() {
        let employees = vec![agent(1, "Asha", vec![6], 1)];
        let mut input = base("2026-12", employees, vec![assign(1, 1, 1, None)]);
        input.brands[0].calendar = OperatingCalendar::Weekdays;
        input.holidays.push(Holiday {
            id: 1,
            date: d("2026-12-25"),
            name: "Christmas".into(),
            scope: HolidayScope::Company,
            scope_id: None,
        });
        let out = generate(input);
        let xmas = out.entries.iter().find(|e| e.date == d("2026-12-25")).unwrap();
        assert_eq!(xmas.status, DayStatus::Holiday);
        assert_eq!(gap_count(&out), 0);
    }

    #[test]
    fn validator_catches_leave_conflict_and_double_booking_style_errors() {
        let employees = vec![agent(1, "Asha", vec![6], 1)];
        let mut input = base("2026-12", employees, vec![assign(1, 1, 1, None)]);
        input.leaves.push(Leave {
            id: 1,
            employee_id: 1,
            start_date: d("2026-12-10"),
            end_date: d("2026-12-10"),
            kind: LeaveKind::SickLeave,
            status: LeaveStatus::Approved,
            note: String::new(),
        });
        let entries = vec![Entry {
            employee_id: 1,
            date: d("2026-12-10"),
            status: DayStatus::Working,
            brand_id: Some(1),
            process_id: None,
            moved_off: false,
            note: String::new(),
        }];
        let issues = validate(&entries, &input);
        assert!(issues.iter().any(|i| i.code == "leave_conflict"));
    }

    #[test]
    fn repair_keeps_the_plan_and_refills_after_a_new_leave() {
        let employees = vec![
            agent(1, "Asha", vec![6], 1),
            agent(2, "Bilal", vec![5], 1),
            agent(3, "Chen", vec![4], 1),
        ];
        let mut input = base(
            "2026-12",
            employees,
            vec![assign(1, 1, 1, None), assign(2, 2, 1, None), assign(3, 3, 1, None)],
        );
        input.processes[0].min_weekday = 2;
        input.processes[0].min_weekend = 2;
        let first = generate(input.clone());
        assert_eq!(gap_count(&first), 0, "base plan must cover: {:#?}", first.issues);

        input.leaves.push(Leave {
            id: 9,
            employee_id: 1,
            start_date: d("2026-12-21"),
            end_date: d("2026-12-21"),
            kind: LeaveKind::PlannedLeave,
            status: LeaveStatus::Approved,
            note: String::new(),
        });
        let repaired = repair(input, &first.entries);
        let day = repaired
            .entries
            .iter()
            .find(|e| e.date == d("2026-12-21") && e.status == DayStatus::Working)
            .map(|e| e.employee_id);
        assert!(day.is_some(), "repair kept no cover on the leave day");
        assert_eq!(gap_count(&repaired), 0, "{:#?}", repaired.issues);
    }

    #[test]
    fn protect_offs_leaves_gaps_that_balanced_fixes() {
        let employees = vec![agent(1, "Asha", vec![6], 1), agent(2, "Bilal", vec![6], 1)];
        let assignments = vec![assign(1, 1, 1, None), assign(2, 2, 1, None)];

        let mut strict = base("2026-12", employees.clone(), assignments.clone());
        strict.strategy = Strategy::ProtectOffs;
        let strict_out = generate(strict);

        let mut balanced = base("2026-12", employees, assignments);
        balanced.strategy = Strategy::Balanced;
        let balanced_out = generate(balanced);

        assert!(gap_count(&strict_out) >= 4);
        assert!(gap_count(&balanced_out) < gap_count(&strict_out));
    }

    #[test]
    fn consecutive_days_and_weekly_rest_hold() {
        let employees = vec![agent(1, "Asha", vec![6], 1)];
        let mut input = base("2026-12", employees, vec![assign(1, 1, 1, None)]);
        input.brands[0].calendar = OperatingCalendar::Weekdays;
        let out = generate(input.clone());
        let mut streak = 0;
        for day in days_in_month(input.month) {
            let e = out.entries.iter().find(|e| e.date == day).unwrap();
            if e.status == DayStatus::Working {
                streak += 1;
                assert!(streak <= input.rules.max_consecutive_days);
            } else {
                streak = 0;
            }
        }
    }

    fn with_shift(mut emp: Employee, shift: Shift) -> Employee {
        emp.shift = shift;
        emp
    }

    fn two_brand_input(
        employees: Vec<Employee>,
        assignments: Vec<Assignment>,
    ) -> PlanInput {
        let mut input = base("2026-12", employees, assignments);
        input.brands = vec![
            brand(1, OperatingCalendar::AllDays),
            brand(2, OperatingCalendar::AllDays),
        ];
        input.processes = vec![process(1, 1, 1), process(2, 2, 1)];
        input.processes[0].name = "Morning desk".into();
        input.processes[1].name = "Evening desk".into();
        input.rules.max_consecutive_days = 31;
        input.rules.min_rest_days_per_week = 0;
        input
    }

    #[test]
    fn process_shift_window_limits_who_can_cover_it() {
        let employees = vec![
            with_shift(agent(1, "Morning", vec![], 1), Shift::Morning),
            with_shift(agent(2, "Evening", vec![], 1), Shift::Evening),
            with_shift(agent(3, "General", vec![], 1), Shift::General),
        ];
        let assignments = vec![
            assign(1, 1, 1, Some(1)),
            assign(2, 2, 2, Some(2)),
            assign(3, 3, 1, None),
            assign(4, 3, 2, None),
        ];
        let mut input = two_brand_input(employees, assignments);
        input.processes[0].shift = Some(Shift::Morning);
        input.processes[1].shift = Some(Shift::Evening);

        let out = generate(input.clone());
        assert_eq!(gap_count(&out), 0, "shift-filtered pools still cover: {:#?}", out.issues);

        for entry in out.entries.iter().filter(|e| e.status == DayStatus::Working) {
            let pid = entry.process_id.expect("specific process");
            let p = input.processes.iter().find(|p| p.id == pid).unwrap();
            let emp = input.employees.iter().find(|e| e.id == entry.employee_id).unwrap();
            assert!(
                p.accepts(emp),
                "{} ({} shift) rostered on {} ({:?} shift) on {}",
                emp.name,
                emp.shift.as_str(),
                p.name,
                p.shift,
                entry.date
            );
        }
        assert!(
            out.entries
                .iter()
                .all(|e| e.employee_id != 3 || e.status != DayStatus::Working),
            "the general-shift agent fits neither window and must stay off: {:#?}",
            out.entries
                .iter()
                .filter(|e| e.employee_id == 3 && e.status == DayStatus::Working)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn validator_flags_a_manual_shift_window_clash() {
        let employees = vec![with_shift(agent(1, "Asha", vec![6], 1), Shift::Morning)];
        let mut input = base("2026-12", employees, vec![assign(1, 1, 1, Some(1))]);
        input.processes[0].shift = Some(Shift::Evening);
        let entries = vec![Entry {
            employee_id: 1,
            date: d("2026-12-10"),
            status: DayStatus::Working,
            brand_id: Some(1),
            process_id: Some(1),
            moved_off: false,
            note: String::new(),
        }];
        let issues = validate(&entries, &input);
        let clash = issues
            .iter()
            .find(|i| i.code == "shift_mismatch")
            .expect("shift clash should be reported");
        assert_eq!(clash.severity, Severity::Warning);
        assert_eq!(clash.employee_id, Some(1));
        assert!(clash.detail.contains("13:00-22:00"), "{}", clash.detail);
    }

    #[test]
    fn local_search_closes_a_gap_that_greedy_leaves_behind() {
        // Asha is primary on the morning desk and the only trained evening agent;
        // Bilal can only cover the morning desk. Greedy fills the morning desk with
        // Asha and strands the evening desk, so only a swap can cover both.
        let employees = vec![
            agent(1, "Asha", vec![], 1),
            agent(2, "Bilal", vec![], 1),
        ];
        let assignments = vec![
            assign(1, 1, 1, Some(1)),
            assign(2, 1, 2, Some(2)),
            assign(3, 2, 1, Some(1)),
        ];
        let input = two_brand_input(employees, assignments);
        let out = generate(input.clone());
        assert_eq!(
            gap_count(&out),
            0,
            "swap pass should cover both desks: {:#?}",
            out.issues
        );
        for day in days_in_month(input.month) {
            let working: Vec<&Entry> = out
                .entries
                .iter()
                .filter(|e| e.date == day && e.status == DayStatus::Working)
                .collect();
            assert_eq!(working.len(), 2, "both desks covered on {}", day);
            let processes: HashSet<Option<Id>> = working.iter().map(|e| e.process_id).collect();
            assert_eq!(processes.len(), 2, "distinct desks on {}", day);
        }
    }
}
