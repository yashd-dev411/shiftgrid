use crate::domain::*;
use crate::store::{self, month_label, NewRoster};
use anyhow::Result;
use chrono::NaiveDate;
use sqlx::SqlitePool;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

struct AgentSeed {
    name: &'static str,
    pod: i64,
    role: Role,
    offs: &'static [u32],
    preferred: Option<u32>,
    shift: Shift,
    joined: &'static str,
    hue: i32,
    brand: Option<&'static str>,
    process: Option<&'static str>,
}

const fn a(
    name: &'static str,
    pod: i64,
    offs: &'static [u32],
    preferred: Option<u32>,
    shift: Shift,
    joined: &'static str,
    hue: i32,
    brand: &'static str,
    process: Option<&'static str>,
) -> AgentSeed {
    AgentSeed {
        name,
        pod,
        role: Role::Agent,
        offs,
        preferred,
        shift,
        joined,
        hue,
        brand: Some(brand),
        process,
    }
}

const fn lead(
    name: &'static str,
    pod: i64,
    shift: Shift,
    joined: &'static str,
    hue: i32,
) -> AgentSeed {
    AgentSeed {
        name,
        pod,
        role: Role::PodLead,
        offs: &[6],
        preferred: Some(6),
        shift,
        joined,
        hue,
        brand: None,
        process: None,
    }
}

struct BrandSeed {
    code: &'static str,
    name: &'static str,
    pod: i64,
    color: &'static str,
    calendar: OperatingCalendar,
    notes: &'static str,
    processes: Vec<ProcessSeed>,
}

struct ProcessSeed {
    code: &'static str,
    name: &'static str,
    calendar: Option<OperatingCalendar>,
    weekday: u32,
    weekend: u32,
    holiday: u32,
}

const fn p(
    code: &'static str,
    name: &'static str,
    calendar: Option<OperatingCalendar>,
    weekday: u32,
    weekend: u32,
    holiday: u32,
) -> ProcessSeed {
    ProcessSeed {
        code,
        name,
        calendar,
        weekday,
        weekend,
        holiday,
    }
}

pub async fn seed_if_empty(pool: &SqlitePool) -> Result<bool> {
    if store::count_rows(pool, "employees").await? > 0 {
        return Ok(false);
    }
    seed(pool).await?;
    Ok(true)
}

pub const TABLES: [&str; 11] = [
    "entries",
    "events",
    "rosters",
    "leaves",
    "holidays",
    "coverage_overrides",
    "assignments",
    "processes",
    "brands",
    "employees",
    "pods",
];

pub async fn reseed(pool: &SqlitePool) -> Result<()> {
    for table in TABLES {
        sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {table}")))
            .execute(pool)
            .await?;
    }
    let _ = sqlx::query("DELETE FROM sqlite_sequence").execute(pool).await;
    seed(pool).await
}

async fn seed(pool: &SqlitePool) -> Result<()> {
    // ---- Pods -----------------------------------------------------------
    let pods = [
        ("Pod Vega", "#B45309"),
        ("Pod Orion", "#0E7490"),
        ("Pod Lyra", "#6D28D9"),
        ("Pod Atlas", "#4D7C0F"),
    ];
    for (name, color) in pods {
        sqlx::query("INSERT INTO pods (name, color) VALUES (?, ?)")
            .bind(name)
            .bind(color)
            .execute(pool)
            .await?;
    }

    // ---- Brands ---------------------------------------------------------
    const CS: Option<OperatingCalendar> = None;
    let brands: Vec<BrandSeed> = vec![
        BrandSeed {
            code: "NIM",
            name: "Nimbus Skincare",
            pod: 1,
            color: "#B45309",
            calendar: OperatingCalendar::Weekdays,
            notes: "D2C skincare, high weekend pre-order volume handled Monday.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0), p("ORD", "Orders", CS, 1, 1, 0)],
        },
        BrandSeed {
            code: "BRI",
            name: "Brio Coffee",
            pod: 1,
            color: "#9A6B2F",
            calendar: OperatingCalendar::Weekdays,
            notes: "Roastery subscription, 6-day support.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0), p("ACC", "Abandoned Cart", CS, 1, 1, 0)],
        },
        BrandSeed {
            code: "KIT",
            name: "Kite Kids",
            pod: 1,
            color: "#C2410C",
            calendar: OperatingCalendar::BusinessDays,
            notes: "B2B school supplier, business-day SLAs only.",
            processes: vec![p("CS", "Customer Support", CS, 1, 0, 0)],
        },
        BrandSeed {
            code: "HAL",
            name: "Halo Petco",
            pod: 1,
            color: "#0F766E",
            calendar: OperatingCalendar::Weekdays,
            notes: "Pet supplies, delivery exceptions spike on Mondays.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0), p("NDR", "Non-Delivery", CS, 1, 1, 0)],
        },
        BrandSeed {
            code: "SAB",
            name: "Sable Leather",
            pod: 1,
            color: "#7C5C3E",
            calendar: OperatingCalendar::Weekdays,
            notes: "Made-to-order leather goods.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0)],
        },
        BrandSeed {
            code: "AUR",
            name: "Aurora Athletics",
            pod: 1,
            color: "#B91C1C",
            calendar: OperatingCalendar::AllDays,
            notes: "Always-on flagship account. Year-end sale needs extra hands.",
            processes: vec![
                p("CS", "Customer Support", CS, 2, 2, 1),
                p("ACC", "Abandoned Cart", CS, 1, 1, 0),
                p("NDR", "Non-Delivery", CS, 1, 0, 0),
            ],
        },
        BrandSeed {
            code: "FER",
            name: "Fern & Folk",
            pod: 2,
            color: "#4D7C0F",
            calendar: OperatingCalendar::Weekdays,
            notes: "Home plants, seasonal peaks.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0)],
        },
        BrandSeed {
            code: "MOS",
            name: "Mossy Home",
            pod: 2,
            color: "#15803D",
            calendar: OperatingCalendar::Weekdays,
            notes: "Home textiles.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0)],
        },
        BrandSeed {
            code: "DRI",
            name: "Drift Bikes",
            pod: 2,
            color: "#0369A1",
            calendar: OperatingCalendar::Weekdays,
            notes: "Cycling gear, high ticket value.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0), p("ACC", "Abandoned Cart", CS, 1, 1, 0)],
        },
        BrandSeed {
            code: "LUM",
            name: "Lumen Audio",
            pod: 2,
            color: "#7C3AED",
            calendar: OperatingCalendar::Weekdays,
            notes: "Premium audio, warranty queries.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0)],
        },
        BrandSeed {
            code: "COP",
            name: "Copper & Clay",
            pod: 2,
            color: "#B45309",
            calendar: OperatingCalendar::BusinessDays,
            notes: "Handmade ceramics, retention-heavy.",
            processes: vec![
                p("CS", "Customer Support", CS, 1, 0, 0),
                p("RET", "Retention", CS, 1, 0, 0),
            ],
        },
        BrandSeed {
            code: "TAN",
            name: "Tangerine Tea",
            pod: 2,
            color: "#D97706",
            calendar: OperatingCalendar::Weekdays,
            notes: "Tea subscription.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0)],
        },
        BrandSeed {
            code: "VER",
            name: "Verbena Beauty",
            pod: 3,
            color: "#BE185D",
            calendar: OperatingCalendar::Weekdays,
            notes: "Clean beauty, launch calendar.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0), p("ACC", "Abandoned Cart", CS, 1, 1, 0)],
        },
        BrandSeed {
            code: "KES",
            name: "Kestrel Outdoors",
            pod: 3,
            color: "#0E7490",
            calendar: OperatingCalendar::Weekdays,
            notes: "Camping equipment, delivery exceptions.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0), p("NDR", "Non-Delivery", CS, 1, 0, 0)],
        },
        BrandSeed {
            code: "MAR",
            name: "Marigold Foods",
            pod: 3,
            color: "#CA8A04",
            calendar: OperatingCalendar::Weekdays,
            notes: "Packaged foods.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0)],
        },
        BrandSeed {
            code: "IND",
            name: "Indigo Denim",
            pod: 3,
            color: "#4338CA",
            calendar: OperatingCalendar::Weekdays,
            notes: "Denim, exchange-heavy.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0), p("RET", "Retention", CS, 1, 1, 0)],
        },
        BrandSeed {
            code: "WIL",
            name: "Wildroot Wellness",
            pod: 3,
            color: "#15803D",
            calendar: OperatingCalendar::AllDays,
            notes: "Subscription wellness, 365-day support.",
            processes: vec![
                p("CS", "Customer Support", CS, 2, 2, 1),
                p("ACC", "Abandoned Cart", CS, 1, 1, 0),
                p("NDR", "Non-Delivery", CS, 1, 0, 0),
            ],
        },
        BrandSeed {
            code: "PIC",
            name: "Pico Prints",
            pod: 3,
            color: "#9F1239",
            calendar: OperatingCalendar::Weekdays,
            notes: "Print-on-demand.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0)],
        },
        BrandSeed {
            code: "SUN",
            name: "Sundial Watches",
            pod: 4,
            color: "#B45309",
            calendar: OperatingCalendar::Weekdays,
            notes: "Watches, high-touch support.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0)],
        },
        BrandSeed {
            code: "COB",
            name: "Cobalt Accessories",
            pod: 4,
            color: "#0E7490",
            calendar: OperatingCalendar::Weekdays,
            notes: "Tech accessories.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0), p("NDR", "Non-Delivery", CS, 1, 0, 0)],
        },
        BrandSeed {
            code: "MEA",
            name: "Meadow & Mint",
            pod: 4,
            color: "#4D7C0F",
            calendar: OperatingCalendar::Weekdays,
            notes: "Garden supplies, seasonal.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0)],
        },
        BrandSeed {
            code: "WFL",
            name: "Wildflower Candles",
            pod: 4,
            color: "#A16207",
            calendar: OperatingCalendar::Weekdays,
            notes: "Candles, gift season peak.",
            processes: vec![p("CS", "Customer Support", CS, 1, 1, 0)],
        },
        BrandSeed {
            code: "QUI",
            name: "Quill & Co",
            pod: 4,
            color: "#6D28D9",
            calendar: OperatingCalendar::BusinessDays,
            notes: "Stationery for offices, B2B SLAs.",
            processes: vec![
                p("CS", "Customer Support", CS, 1, 0, 0),
                p("RET", "Retention", CS, 1, 0, 0),
            ],
        },
    ];

    let mut brand_ids = std::collections::HashMap::new();
    let mut process_ids = std::collections::HashMap::new();
    for b in &brands {
        let r = sqlx::query(
            "INSERT INTO brands (name, code, pod_id, color, calendar, notes) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(b.name)
        .bind(b.code)
        .bind(b.pod)
        .bind(b.color)
        .bind(b.calendar.as_str())
        .bind(b.notes)
        .execute(pool)
        .await?;
        let bid = r.last_insert_rowid();
        brand_ids.insert(b.code, bid);
        for pr in &b.processes {
            let r = sqlx::query(
                "INSERT INTO processes (brand_id, name, code, calendar, min_weekday, min_weekend, min_holiday)
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(bid)
            .bind(pr.name)
            .bind(pr.code)
            .bind(pr.calendar.map(|c| c.as_str().to_string()))
            .bind(pr.weekday)
            .bind(pr.weekend)
            .bind(pr.holiday)
            .execute(pool)
            .await?;
            process_ids.insert((b.code, pr.code), r.last_insert_rowid());
        }
    }

    // ---- People ---------------------------------------------------------
    let mut employees: Vec<AgentSeed> = vec![
        a("Meera Rajan", 1, &[6], Some(6), Shift::General, "2023-06-12", 24, "NIM", None),
        a("Farhan Qureshi", 1, &[6], Some(6), Shift::Morning, "2022-11-03", 32, "BRI", None),
        a("Sneha Kulkarni", 1, &[6], Some(6), Shift::General, "2024-02-19", 8, "KIT", None),
        a("Dev Patel", 1, &[6], Some(6), Shift::Evening, "2023-09-01", 198, "HAL", None),
        a("Ritika Bose", 1, &[6], Some(6), Shift::Morning, "2024-07-22", 340, "SAB", None),
        a("Kabir Shah", 1, &[0], Some(6), Shift::General, "2022-04-11", 12, "AUR", Some("CS")),
        a("Tara Menon", 1, &[1], Some(6), Shift::Morning, "2023-01-30", 28, "AUR", Some("CS")),
        a("Zoya Khan", 1, &[2], Some(6), Shift::Evening, "2024-05-06", 168, "AUR", Some("ACC")),
        a("Ishaan Verma", 1, &[3], Some(6), Shift::General, "2023-08-14", 206, "AUR", Some("NDR")),
        a("Naina Reddy", 1, &[4], Some(6), Shift::General, "2024-10-01", 284, "AUR", None),
        a("Arnav Joshi", 2, &[6], Some(6), Shift::General, "2023-03-15", 20, "FER", None),
        a("Divya Pillai", 2, &[6], Some(6), Shift::Morning, "2022-12-05", 40, "MOS", None),
        a("Rohit Bansal", 2, &[6], Some(5), Shift::Evening, "2024-01-09", 184, "DRI", None),
        a("Sanya Kapoor", 2, &[6], Some(6), Shift::General, "2023-06-27", 300, "LUM", None),
        a("Aditya Ghosh", 2, &[0], Some(6), Shift::Morning, "2022-09-19", 36, "COP", Some("CS")),
        a("Nandini Rao", 2, &[5], Some(5), Shift::General, "2023-11-13", 320, "COP", Some("RET")),
        a("Yash Thakur", 2, &[1], Some(6), Shift::Evening, "2024-03-04", 176, "COP", None),
        a("Tanya Bhatia", 2, &[6], Some(6), Shift::General, "2023-02-20", 16, "TAN", None),
        a("Ira Saxena", 3, &[6], Some(6), Shift::Morning, "2022-08-01", 344, "VER", None),
        a("Manav Sinha", 3, &[6], Some(6), Shift::General, "2023-05-22", 192, "KES", None),
        a("Pooja Hegde", 3, &[6], Some(6), Shift::Evening, "2024-04-15", 44, "MAR", None),
        a("Vikram Chauhan", 3, &[6], Some(6), Shift::General, "2022-10-10", 260, "IND", None),
        a("Leela Nair", 3, &[0], Some(6), Shift::Morning, "2023-07-03", 156, "WIL", Some("CS")),
        a("Om Prakash", 3, &[2], Some(6), Shift::General, "2024-06-17", 200, "WIL", Some("CS")),
        a("Riya Sen", 3, &[4], Some(6), Shift::Evening, "2023-12-11", 288, "WIL", Some("ACC")),
        a("Karan Malhotra", 3, &[5], Some(6), Shift::General, "2022-05-09", 208, "WIL", None),
        a("Aditi Menon", 3, &[6], Some(6), Shift::Morning, "2024-08-26", 4, "PIC", None),
        a("Shreya Kulkarni", 4, &[6], Some(6), Shift::General, "2023-04-17", 48, "SUN", None),
        a("Aryan Bhatt", 4, &[6], Some(6), Shift::Evening, "2022-07-25", 204, "COB", None),
        a("Neha Desai", 4, &[6], Some(6), Shift::Morning, "2024-02-05", 336, "MEA", None),
        a("Kunal Shah", 4, &[6], Some(5), Shift::General, "2023-10-02", 52, "WFL", None),
        AgentSeed {
            name: "Nikhil Rao",
            pod: 4,
            role: Role::Agent,
            offs: &[6],
            preferred: Some(6),
            shift: Shift::General,
            joined: "2026-12-14",
            hue: 216,
            brand: Some("QUI"),
            process: Some("CS"),
        },
        a("Megha Iyer", 4, &[6], Some(6), Shift::Morning, "2022-11-28", 292, "QUI", Some("RET")),
        a("Sameer Ali", 4, &[5], Some(5), Shift::General, "2023-09-25", 60, "QUI", None),
        AgentSeed {
            name: "Naveen Pillai",
            pod: 1,
            role: Role::Agent,
            offs: &[1],
            preferred: Some(1),
            shift: Shift::General,
            joined: "2023-02-13",
            hue: 220,
            brand: None,
            process: None,
        },
        AgentSeed {
            name: "Sara Fernandes",
            pod: 2,
            role: Role::Agent,
            offs: &[3],
            preferred: Some(3),
            shift: Shift::General,
            joined: "2022-06-20",
            hue: 36,
            brand: None,
            process: None,
        },
        AgentSeed {
            name: "Imran Sheikh",
            pod: 3,
            role: Role::Agent,
            offs: &[2],
            preferred: Some(2),
            shift: Shift::General,
            joined: "2024-03-18",
            hue: 264,
            brand: None,
            process: None,
        },
        AgentSeed {
            name: "Pallavi Nair",
            pod: 4,
            role: Role::Agent,
            offs: &[4],
            preferred: Some(4),
            shift: Shift::General,
            joined: "2023-08-07",
            hue: 92,
            brand: None,
            process: None,
        },
        lead("Priya Nair", 1, Shift::General, "2021-05-10", 14),
        lead("Rahul Menon", 2, Shift::General, "2021-09-06", 188),
        lead("Ananya Iyer", 3, Shift::General, "2022-01-24", 308),
        lead("Arjun Deshmukh", 4, Shift::General, "2021-11-15", 100),
        AgentSeed {
            name: "Aisha Verma",
            pod: 1,
            role: Role::Manager,
            offs: &[5, 6],
            preferred: Some(6),
            shift: Shift::General,
            joined: "2020-02-03",
            hue: 22,
            brand: None,
            process: None,
        },
    ];
    employees.sort_by_key(|e| (e.pod, e.name));

    for e in &employees {
        let local = e.name.to_lowercase().replace(' ', ".");
        let email = format!("{}@shiftgrid.demo", local.replace("..", "."));
        let r = sqlx::query(
            "INSERT INTO employees (name, email, pod_id, role, weekly_off_days, preferred_off_day, shift, active, joined_on, hue)
             VALUES (?, ?, ?, ?, ?, ?, ?, 1, ?, ?)",
        )
        .bind(e.name)
        .bind(&email)
        .bind(e.pod)
        .bind(e.role.as_str())
        .bind(
            e.offs
                .iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(","),
        )
        .bind(e.preferred.map(|x| x as i64))
        .bind(e.shift.as_str())
        .bind(e.joined)
        .bind(e.hue as i64)
        .execute(pool)
        .await?;
        let eid = r.last_insert_rowid();
        if let Some(code) = e.brand {
            let bid = brand_ids[code];
            let pid = e
                .process
                .map(|pc| process_ids[&(code, pc)]);
            sqlx::query(
                "INSERT INTO assignments (employee_id, brand_id, process_id, is_primary) VALUES (?, ?, ?, 1)",
            )
            .bind(eid)
            .bind(bid)
            .bind(pid)
            .execute(pool)
            .await?;
        }
    }

    // The four relief agents (Naveen Pillai, Sara Fernandes, Imran Sheikh,
    // Pallavi Nair) stay on the bench with no brand assigned, so every
    // single-owner brand keeps exactly one dedicated employee who handles all
    // of its processes. Relief cover is opt-in: an operations manager aligns a
    // bench agent to a brand when a gap needs one.

    // Declare a shift window on a process only when every agent trained on its brand
    // works the same shift, so the demo data keeps full coverage while showing the rule.
    sqlx::query(
        "UPDATE processes SET shift = (
            SELECT MIN(e.shift)
            FROM employees e
            JOIN assignments a ON a.employee_id = e.id AND a.brand_id = processes.brand_id
            WHERE e.role = 'agent' AND e.active = 1
            GROUP BY e.shift
            HAVING (SELECT COUNT(DISTINCT e2.shift)
                    FROM employees e2
                    JOIN assignments a2 ON a2.employee_id = e2.id
                                       AND a2.brand_id = processes.brand_id
                    WHERE e2.role = 'agent' AND e2.active = 1) = 1
         )",
    )
    .execute(pool)
    .await?;

    // Pod leads.
    for (idx, lead_name) in ["Priya Nair", "Rahul Menon", "Ananya Iyer", "Arjun Deshmukh"]
        .iter()
        .enumerate()
    {
        let row = sqlx::query("SELECT id FROM employees WHERE name = ?")
            .bind(lead_name)
            .fetch_one(pool)
            .await?;
        let lid: i64 = sqlx::Row::get(&row, "id");
        sqlx::query("UPDATE pods SET lead_id = ? WHERE id = ?")
            .bind(lid)
            .bind(idx as i64 + 1)
            .execute(pool)
            .await?;
    }

    // ---- Holidays ------------------------------------------------------
    let holidays: [(&str, &str, HolidayScope, Option<i64>); 9] = [
        ("2026-08-15", "Independence Day", HolidayScope::Company, None),
        ("2026-10-02", "Gandhi Jayanti", HolidayScope::Company, None),
        ("2026-11-08", "Diwali", HolidayScope::Company, None),
        ("2026-12-10", "Sable Leather stocktake", HolidayScope::Brand, Some(brand_ids["SAB"])),
        ("2026-12-18", "Pod Atlas offsite", HolidayScope::Pod, Some(4)),
        ("2026-12-25", "Christmas", HolidayScope::Company, None),
        ("2027-01-01", "New Year", HolidayScope::Company, None),
        ("2027-01-26", "Republic Day", HolidayScope::Company, None),
        ("2027-03-04", "Holi", HolidayScope::Company, None),
    ];
    for (date, name, scope, scope_id) in holidays {
        sqlx::query("INSERT INTO holidays (date, name, scope, scope_id) VALUES (?, ?, ?, ?)")
            .bind(date)
            .bind(name)
            .bind(scope.as_str())
            .bind(scope_id)
            .execute(pool)
            .await?;
    }

    // ---- Coverage overrides (peak days) --------------------------------
    let aurora_cs = process_ids[&("AUR", "CS")];
    let wildroot_cs = process_ids[&("WIL", "CS")];
    for (date, pid, min, reason) in [
        ("2026-12-26", aurora_cs, 3, "Year-end sale"),
        ("2026-12-27", aurora_cs, 3, "Year-end sale"),
        ("2026-12-31", aurora_cs, 3, "Year-end sale"),
        ("2026-12-24", wildroot_cs, 2, "Subscription renewal week"),
    ] {
        sqlx::query(
            "INSERT INTO coverage_overrides (process_id, date, min_staff, reason) VALUES (?, ?, ?, ?)",
        )
        .bind(pid)
        .bind(date)
        .bind(min)
        .bind(reason)
        .execute(pool)
        .await?;
    }

    // ---- Leaves --------------------------------------------------------
    // Leave on a single-owner brand has no cover, so it surfaces a coverage
    // gap (the §3F scenario). Leave on a multi-person brand is absorbed by the
    // owner's colleagues, so it stays green.
    let leaves: [(&str, &str, &str, LeaveKind, LeaveStatus, &str); 10] = [
        ("Meera Rajan", "2026-12-21", "2026-12-21", LeaveKind::PlannedLeave, LeaveStatus::Approved, "Family wedding"),
        ("Dev Patel", "2026-12-05", "2026-12-05", LeaveKind::Unavailable, LeaveStatus::Approved, "Exam day"),
        ("Sneha Kulkarni", "2026-12-28", "2026-12-28", LeaveKind::PlannedLeave, LeaveStatus::Approved, "Sister's wedding"),
        ("Pooja Hegde", "2026-12-10", "2026-12-10", LeaveKind::SickLeave, LeaveStatus::Approved, "Migraine"),
        ("Ritika Bose", "2026-12-18", "2026-12-18", LeaveKind::PlannedLeave, LeaveStatus::Pending, "Waiting on approval"),
        ("Kabir Shah", "2026-12-09", "2026-12-11", LeaveKind::SickLeave, LeaveStatus::Approved, "Viral fever"),
        ("Zoya Khan", "2026-12-15", "2026-12-15", LeaveKind::CompOff, LeaveStatus::Approved, "Comp off for Diwali cover"),
        ("Aditya Ghosh", "2026-12-21", "2026-12-22", LeaveKind::PlannedLeave, LeaveStatus::Approved, "Family trip"),
        ("Riya Sen", "2026-12-22", "2026-12-22", LeaveKind::PlannedLeave, LeaveStatus::Approved, "Exam day"),
        ("Sameer Ali", "2026-12-27", "2026-12-28", LeaveKind::PlannedLeave, LeaveStatus::Approved, "Year-end travel"),
    ];
    for (name, start, end, kind, status, note) in leaves {
        let row = sqlx::query("SELECT id FROM employees WHERE name = ?")
            .bind(name)
            .fetch_one(pool)
            .await?;
        let eid: i64 = sqlx::Row::get(&row, "id");
        sqlx::query(
            "INSERT INTO leaves (employee_id, start_date, end_date, kind, status, note) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(eid)
        .bind(start)
        .bind(end)
        .bind(kind.as_str())
        .bind(status.as_str())
        .bind(note)
        .execute(pool)
        .await?;
    }

    // ---- Rosters: last month published, this month published + alternatives
    let manager = "Aisha Verma";
    let nov = d("2026-11-01");
    let dec = d("2026-12-01");
    store::generate_roster(
        pool,
        NewRoster {
            month: nov,
            strategy: Strategy::Balanced,
            name: &format!("Balanced · {}", month_label(nov)),
            status: RosterStatus::Published,
            actor: manager,
            notes: "Closed and published.",
        },
    )
    .await?;
    let dec_balanced = store::generate_roster(
        pool,
        NewRoster {
            month: dec,
            strategy: Strategy::Balanced,
            name: &format!("Balanced · {}", month_label(dec)),
            status: RosterStatus::Published,
            actor: manager,
            notes: "Live plan. Edits after publication notify the affected agents.",
        },
    )
    .await?;
    store::generate_roster(
        pool,
        NewRoster {
            month: dec,
            strategy: Strategy::CoverageFirst,
            name: &format!("Coverage-first · {}", month_label(dec)),
            status: RosterStatus::Draft,
            actor: manager,
            notes: "Alternative plan: trades more weekly offs for zero gaps.",
        },
    )
    .await?;
    store::generate_roster(
        pool,
        NewRoster {
            month: dec,
            strategy: Strategy::ProtectOffs,
            name: &format!("Protect-offs · {}", month_label(dec)),
            status: RosterStatus::Draft,
            actor: manager,
            notes: "Alternative plan: weekly offs are never moved, gaps stay visible.",
        },
    )
    .await?;
    let _ = dec_balanced;

    // A couple of hand-made notifications so the feed is not empty on day one.
    store::log_event(
        pool,
        None,
        "system",
        "Roster policy checked: 6-day maximum, 1 rest day per ISO week, 2 off-day trades per agent per month.",
        "Roster policy",
        &[],
    )
    .await?;
    store::log_event(
        pool,
        None,
        "system",
        "Seeded 23 brands, 4 pods and 43 people. December is live; two alternative plans are in review.",
        "System",
        &[],
    )
    .await?;

    Ok(())
}
