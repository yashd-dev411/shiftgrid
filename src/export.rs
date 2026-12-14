use crate::domain::*;
use crate::store::{Org, RosterDetail};
use anyhow::Result;
use chrono::Datelike;
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook};

fn status_code(e: &Entry, org: &Org) -> String {
    match e.status {
        DayStatus::Working => e
            .brand_id
            .and_then(|id| org.brands.iter().find(|b| b.id == id))
            .map(|b| b.code.clone())
            .unwrap_or_else(|| "W".into()),
        DayStatus::WeeklyOff => "OFF".into(),
        DayStatus::Holiday => "HOL".into(),
        DayStatus::Leave => "LV".into(),
        DayStatus::CompOff => "CO".into(),
        DayStatus::Unavailable => "UNAV".into(),
        DayStatus::Bench => "—".into(),
    }
}

pub fn csv(detail: &RosterDetail, org: &Org) -> String {
    let mut out = String::from("\u{FEFF}");
    let days = days_in_month(detail.roster.month);
    out.push_str("Employee,Email,Pod,Shift,Focus");
    for d in &days {
        out.push_str(&format!(",{} {}", d.format("%a"), d.format("%d")));
    }
    out.push('\n');

    let mut employees: Vec<&Employee> = org
        .employees
        .iter()
        .filter(|e| e.role == Role::Agent && e.active)
        .collect();
    employees.sort_by_key(|e| (e.pod_id, e.name.clone()));
    let pod_name = |id: Id| {
        org.pods
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_default()
    };
    let focus = |id: Id| {
        let mut codes: Vec<String> = org
            .assignments
            .iter()
            .filter(|a| a.employee_id == id)
            .filter_map(|a| org.brands.iter().find(|b| b.id == a.brand_id))
            .map(|b| b.code.clone())
            .collect();
        codes.sort();
        codes.dedup();
        codes.join(" ")
    };
    for e in &employees {
        out.push_str(&format!(
            "{},{},{},{},{}",
            e.name,
            e.email,
            pod_name(e.pod_id),
            e.shift.label(),
            focus(e.id)
        ));
        for d in &days {
            let code = detail
                .entries
                .iter()
                .find(|en| en.employee_id == e.id && en.date == *d)
                .map(|en| status_code(en, org))
                .unwrap_or_else(|| "—".into());
            out.push(',');
            out.push_str(&code);
        }
        out.push('\n');
    }

    out.push('\n');
    out.push_str("Coverage by day,Filled,Required,Coverage %,Gaps\n");
    let mut d = days[0];
    while d <= *days.last().unwrap() {
        let cells: Vec<&CoverageCell> = detail.coverage.iter().filter(|c| c.date == d && c.required > 0).collect();
        let required: u32 = cells.iter().map(|c| c.required).sum();
        let filled: u32 = cells.iter().map(|c| c.assigned.min(c.required)).sum();
        let gaps = cells.iter().filter(|c| c.assigned < c.required).count();
        let pct = if required == 0 {
            100.0
        } else {
            (filled as f64 / required as f64) * 100.0
        };
        out.push_str(&format!(
            "{},{},{},{:.1},{}\n",
            d.format("%a %d %b"),
            filled,
            required,
            pct,
            gaps
        ));
        d = d.succ_opt().unwrap();
    }
    out
}

pub fn xlsx(detail: &RosterDetail, org: &Org) -> Result<Vec<u8>> {
    let mut wb = Workbook::new();
    let days = days_in_month(detail.roster.month);

    let header = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0x161411))
        .set_font_color(Color::RGB(0xF6F3EC))
        .set_align(FormatAlign::Center)
        .set_border(FormatBorder::Thin);
    let label = Format::new().set_bold();
    let muted = Format::new().set_font_color(Color::RGB(0x7A7267));
    let center = Format::new().set_align(FormatAlign::Center);
    let off_fmt = Format::new()
        .set_background_color(Color::RGB(0xF1EDE4))
        .set_align(FormatAlign::Center);
    let holiday_fmt = Format::new()
        .set_background_color(Color::RGB(0xE7EDF2))
        .set_align(FormatAlign::Center);
    let leave_fmt = Format::new()
        .set_background_color(Color::RGB(0xFBE3DC))
        .set_align(FormatAlign::Center);
    let comp_fmt = Format::new()
        .set_background_color(Color::RGB(0xEEE4FA))
        .set_align(FormatAlign::Center);
    let work_fmt = Format::new().set_align(FormatAlign::Center);
    let gap_fmt = Format::new()
        .set_background_color(Color::RGB(0xB42318))
        .set_font_color(Color::RGB(0xFFFFFF))
        .set_align(FormatAlign::Center);

    // ---- Roster grid -----------------------------------------------------
    let mut employees: Vec<&Employee> = org
        .employees
        .iter()
        .filter(|e| e.role == Role::Agent && e.active)
        .collect();
    employees.sort_by_key(|e| (e.pod_id, e.name.clone()));
    {
        let ws = wb.add_worksheet();
        ws.set_name("Roster")?;
        ws.set_column_width(0, 24)?;
        ws.set_column_width(1, 22)?;
        ws.set_column_width(2, 16)?;
        ws.set_column_width(3, 16)?;
        for i in 0..days.len() {
            ws.set_column_width(4 + i as u16, 5.5)?;
        }
        for (c, title) in ["Employee", "Email", "Pod", "Focus"].iter().enumerate() {
            ws.write_string_with_format(0, c as u16, *title, &header)?;
        }
        for (i, d) in days.iter().enumerate() {
            let txt = format!("{} {}", d.format("%a"), d.format("%d"));
            ws.write_string_with_format(0, 4 + i as u16, txt, &header)?;
        }
        for (r, e) in employees.iter().enumerate() {
            let row = r as u32 + 1;
            let pod = org
                .pods
                .iter()
                .find(|p| p.id == e.pod_id)
                .map(|p| p.name.clone())
                .unwrap_or_default();
            let mut focus: Vec<String> = org
                .assignments
                .iter()
                .filter(|a| a.employee_id == e.id)
                .filter_map(|a| org.brands.iter().find(|b| b.id == a.brand_id))
                .map(|b| b.code.clone())
                .collect();
            focus.sort();
            focus.dedup();
            ws.write_string_with_format(row, 0, &e.name, &label)?;
            ws.write_string_with_format(row, 1, &e.email, &muted)?;
            ws.write_string_with_format(row, 2, pod, &center)?;
            ws.write_string_with_format(row, 3, focus.join(" "), &center)?;
            for (i, d) in days.iter().enumerate() {
                let entry = detail
                    .entries
                    .iter()
                    .find(|en| en.employee_id == e.id && en.date == *d);
                let (code, fmt) = match entry {
                    Some(en) => (
                        status_code(en, org),
                        match en.status {
                            DayStatus::Working => work_fmt.clone(),
                            DayStatus::WeeklyOff => off_fmt.clone(),
                            DayStatus::Holiday => holiday_fmt.clone(),
                            DayStatus::Leave | DayStatus::Unavailable => leave_fmt.clone(),
                            DayStatus::CompOff => comp_fmt.clone(),
                            DayStatus::Bench => muted.clone(),
                        },
                    ),
                    None => ("—".into(), muted.clone()),
                };
                ws.write_string_with_format(row, 4 + i as u16, code, &fmt)?;
            }
        }
        ws.set_freeze_panes(1, 1)?;
        ws.autofilter(0, 0, employees.len() as u32, 3 + days.len() as u16)?;
    }

    // ---- Coverage --------------------------------------------------------
    {
        let ws = wb.add_worksheet();
        ws.set_name("Coverage")?;
        ws.set_column_width(0, 14)?;
        ws.set_column_width(1, 26)?;
        ws.set_column_width(2, 22)?;
        ws.set_column_width(3, 10)?;
        ws.set_column_width(4, 10)?;
        ws.set_column_width(5, 12)?;
        for (c, title) in ["Date", "Brand", "Process", "Required", "Assigned", "Status"].iter().enumerate()
        {
            ws.write_string_with_format(0, c as u16, *title, &header)?;
        }
        let mut row = 1u32;
        for cell in &detail.coverage {
            if cell.required == 0 {
                continue;
            }
            let b = org.brands.iter().find(|b| b.id == cell.brand_id);
            let p = org.processes.iter().find(|p| p.id == cell.process_id);
            ws.write_string(row, 0, cell.date.format("%a %d %b").to_string())?;
            ws.write_string(row, 1, b.map(|x| x.name.clone()).unwrap_or_default())?;
            ws.write_string(row, 2, p.map(|x| x.name.clone()).unwrap_or_default())?;
            ws.write_number(row, 3, cell.required as f64)?;
            ws.write_number(row, 4, cell.assigned as f64)?;
            let status = cell.status();
            if status == "short" {
                ws.write_string_with_format(row, 5, "SHORT", &gap_fmt)?;
            } else {
                ws.write_string(row, 5, if status == "over" { "over" } else { "ok" })?;
            }
            row += 1;
        }
        ws.set_freeze_panes(1, 0)?;
    }

    // ---- Gaps ------------------------------------------------------------
    {
        let ws = wb.add_worksheet();
        ws.set_name("Gaps")?;
        ws.set_column_width(0, 14)?;
        ws.set_column_width(1, 52)?;
        ws.set_column_width(2, 70)?;
        for (c, title) in ["Date", "Issue", "Why it happened"].iter().enumerate() {
            ws.write_string_with_format(0, c as u16, *title, &header)?;
        }
        let mut row = 1u32;
        for issue in detail.issues.iter().filter(|i| i.severity == Severity::Critical) {
            ws.write_string(row, 0, issue.date.map(|d| d.format("%a %d %b").to_string()).unwrap_or_default())?;
            ws.write_string(row, 1, issue.title.clone())?;
            ws.write_string(row, 2, issue.detail.clone())?;
            row += 1;
        }
        if row == 1 {
            ws.write_string(1, 0, "No critical gaps in this plan.")?;
        }
    }

    // ---- Summary ---------------------------------------------------------
    {
        let ws = wb.add_worksheet();
        ws.set_name("Summary")?;
        ws.set_column_width(0, 32)?;
        ws.set_column_width(1, 40)?;
        let m = &detail.metrics;
        let rows: [(&str, String); 10] = [
            ("Roster", detail.roster.name.clone()),
            ("Month", detail.roster.month.format("%B %Y").to_string()),
            ("Strategy", detail.roster.strategy.as_str().into()),
            ("Status", detail.roster.status.as_str().into()),
            ("Coverage", format!("{:.1}% ({} / {} shifts)", m.coverage_pct, m.filled_shifts, m.required_shifts)),
            ("Gaps", format!("{} gaps over {} days", m.gap_count, m.gap_days)),
            ("Off days honoured", format!("{:.1}%", m.offs_honored_pct)),
            ("Weekly offs moved", m.offs_moved.to_string()),
            ("Workload spread", format!("{} days ({} to {})", m.workload_spread, m.min_work_days, m.max_work_days)),
            ("Comp-offs accrued", m.comp_offs_earned.to_string()),
        ];
        for (i, (k, v)) in rows.iter().enumerate() {
            ws.write_string_with_format(i as u32, 0, *k, &label)?;
            ws.write_string(i as u32, 1, v)?;
        }
    }

    Ok(wb.save_to_buffer()?)
}
