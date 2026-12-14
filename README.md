<div align="center">

# ShiftGrid

**Monthly rosters for multi-brand operations teams — generated, checked and proven before anyone is scheduled.**

[![Live demo](https://img.shields.io/badge/live_demo-shiftgrid.up.railway.app-6E56CF?style=flat-square&logo=railway&logoColor=white)](https://shiftgrid-production.up.railway.app)
[![Rust](https://img.shields.io/badge/Rust-2024-000000?style=flat-square&logo=rust&logoColor=white)](Cargo.toml)
[![React](https://img.shields.io/badge/React-19-087EA4?style=flat-square&logo=react&logoColor=white)](web/package.json)
[![TypeScript](https://img.shields.io/badge/TypeScript-strict-3178C6?style=flat-square&logo=typescript&logoColor=white)](web/tsconfig.json)
[![SQLite](https://img.shields.io/badge/SQLite-WAL-003B57?style=flat-square&logo=sqlite&logoColor=white)](migrations/0001_init.sql)
[![License: MIT](https://img.shields.io/badge/license-MIT-3DA639?style=flat-square)](LICENSE)

[**Open the app**](https://shiftgrid-production.up.railway.app) · [Approach note](APPROACH.md) · [API](#api) · [How it decides](#scheduling)

</div>

ShiftGrid keeps one workspace — pods, pod leads, brands, processes, employees, assignments, calendars, leaves, shifts and coverage rules — and turns it into a conflict-checked monthly roster for the whole company. Everything the scheduler enforces is visible in the app: required headcount per brand/process/day, who is assigned, what a gap costs, and why.

Rust backend (Axum + SQLite) · React 19 + TypeScript frontend · English, Hindi and Arabic UI.

## Highlights

| | |
| --- | --- |
| **One operating model** | Pods, brands, processes, employees, cross-brand assignments, brand calendars, holidays, coverage overrides, weekly offs, preferred offs, shift windows, leaves and comp-offs all live in SQLite and are editable in the UI. |
| **Roster generation** | Pick a month and a strategy (`balanced`, `protect_offs`, `coverage_first`). The scheduler fills every required process/day, protects weekly offs where it can, then a bounded local-search pass closes the gaps greedy fill leaves behind. |
| **Coverage accounting** | Required headcount is derived per brand, process and date from calendars, process minimums (weekday/weekend/holiday), overrides and holidays. Assigned versus required is shown for every cell. |
| **Conflict detection** | A validator re-runs after generation, repair and every manual edit. Issues carry a code, severity, brand/process/employee, an explanation and suggested people: `coverage_gap`, `overstaffed`, `leave_conflict`, `off_assignment`, `holiday_work`, `shift_mismatch`, `consecutive_days`, `no_weekly_rest`. |
| **Five views** | Company-wide people grid, pod filter, brand pages with daily coverage, a process-level staffing grid, and an individual employee page. |
| **Change handling** | Manual edits immediately show coverage and conflict impact; **Repair roster** re-runs the scheduler over existing entries; remaining gaps stay flagged with suggestions. |
| **Approval workflow** | draft → in review → approved → published, with an event log for any edit after publish. |
| **Exports** | CSV and real `.xlsx` (Excel) via `rust_xlsxwriter`. |
| **Alternative plans** | Generate several plans for one month and compare coverage, fairness and off moves side by side. |
| **Explanations** | Deterministic, plain-language explanations of a conflict — why it happened and what would fix it — designed to be swapped for an LLM later. |
| **Dynamic configuration** | Add brands, pods, processes, employees, assignments, holidays, overrides and leaves without code changes. An employee cannot be aligned to more than two brands. |

## Quick start

Requirements: Rust 1.94+ (edition 2024; `sqlx 0.9` sets the floor), Node 20.19+ / 22.12+, npm.

```bash
# 1. frontend
cd web
npm ci
npm run build          # tsc -b && vite build -> web/dist
cd ..

# 2. backend (serves the API and web/dist on one port)
cp .env.example .env   # optional; defaults work
cargo run
```

Open [http://localhost:8787](http://localhost:8787). On first start the database is created at `data/roster.db` and seeded with the demo workspace (43 people, 38 rostered agents, 4 pods, 23 brands, 37 processes).

Development with hot reload: run `npm run dev` in `web/` (Vite, port 5173) and `cargo run` separately. Set `WEB_DIR` if the built frontend lives elsewhere.

### Environment

| Variable | Default | Purpose |
| --- | --- | --- |
| `PORT` | `8787` | HTTP port (API + static frontend) |
| `DATABASE_PATH` | `data/roster.db` | SQLite file; parent directory is created on start |
| `WEB_DIR` | `web/dist` | Directory containing the built SPA (`index.html` + assets) |
| `DEMO_RESET` | off | `1` wipes and reseeds the workspace on every page load (the deployed demo runs this way) |
| `RUST_LOG` | `shiftgrid=info` | Tracing filter |

SQLite runs in WAL mode. The app is single-process by design; nothing else is required.

## Checks

```bash
cargo test                              # 10 engine unit tests + 18 integration tests (api + store)
cd web && npm run build                 # TypeScript project build + production bundle
cd web && npm run lint                  # oxlint: 0 errors
cd web && npm run i18n:check            # en/hi/ar keys, ICU placeholders and plural categories
```

`cargo clippy` is not part of the verified checks because the clippy component is not installed in this environment.

## Architecture

```
src/
  domain.rs   types, enums, calendars, date helpers
  store.rs    SQLite access, DTOs, roster persistence, repair, export queries
  engine.rs   scheduler, weights, repair, validator, explanations
  seed.rs     idempotent demo workspace (only when the DB is empty)
  api.rs      Axum routes, validation, SPA fallback
  export.rs   CSV + XLSX writers
  main.rs     config, tracing, server
migrations/0001_init.sql
web/src/
  pages/      Overview, Roster, Brands, Pods, Team, Person, Conflicts, Plans, Setup
  ui.tsx      design-system primitives
  data.tsx    shared provider (org, month, roster detail, actor)
  i18n/       en.json, hi.json, ar.json
```

### Data model

- `pods` (name, lead) → employees and brands belong to a pod.
- `employees` — pod, role (`agent`, `pod_lead`, `manager`), weekly offs, preferred off day, shift, active flag.
- `brands` — pod, colour, operating calendar (`all_days`, `except_holidays`, `weekdays`, `business_days`), minimum people per process for weekday/weekend/holiday.
- `processes` — belong to a brand, own minimums, an operating calendar and an optional shift window (`morning`, `general`, `evening`) that limits who can cover them.
- `assignments` — employee ↔ brand, optionally narrowed to one process; `is_primary` marks the brand owner. A `NULL` process means "any process of this brand".
- `coverage_overrides`, `holidays`, `leaves` (kind, status, note).
- `rosters` (month, strategy, status) + `roster_entries` — one row per employee per day with status, brand, process, moved-off flag and note.
- `events` — audit trail for plan generation, edits, approvals and publishes.

The full DDL is in `migrations/0001_init.sql`.

## Scheduling

The engine works day by day and process by process. For each required slot it scores every eligible employee and picks the best available one. A candidate is eligible when:

- they are aligned to the brand (and to the process or the whole brand);
- when the process declares a shift window, their own shift matches it;
- their entry for that day is not blocked by leave, comp-off, unavailability, holiday or weekly off (weekly offs may be moved only by strategies that allow it);
- the assignment keeps rest rules (`max_consecutive_days`, `min_rest_days_per_week`) and the monthly off-move cap;
- the brand still needs headcount on that process for that day.

Scores combine fairness (how much the person has worked), protected-off moves (cost, capped), preferred-off match, current streak, whole-brand versus process-specific alignment, relief priority (floaters are preferred for cover), generic cover and recent history. The three strategies differ only in those weights:

- `balanced` — fairness first, modest off moves.
- `protect_offs` — never moves a weekly off; may leave a gap instead.
- `coverage_first` — fills coverage aggressively, allows more off moves.

After the greedy fill, a bounded single-swap local-search pass re-seats a person into a slot where one swap closes a gap without breaking any rule, which catches the gaps greedy leaves behind.

After generation, the validator recomputes required coverage independently from the entries and emits issues. Nothing is silently accepted: a gap is an issue on the roster.

## Demo dataset

23 brands across 4 pods, 37 processes, 43 people (38 agents + 4 pod leads + 1 operations manager).

- **19 of 23 brands (83%) have one dedicated owner** who covers every process of that brand — a single agent aligned to the brand with all of its processes.
- 4 brands intentionally carry larger teams: Aurora Athletics (all-days flagship — two CS seats plus ACC and NDR), Wildroot Wellness (all-days subscription — two CS seats plus ACC and NDR), Copper & Clay and Quill & Co (separate Customer Support and Retention processes). Their people are assigned to different processes, and CS is shared by more than one agent. The two all-day brands keep a slightly larger team because a process that needs two seats on every calendar day (including weekends and holidays) cannot be held with fewer people once weekly offs are honoured.
- Four bench agents (Naveen Pillai, Sara Fernandes, Imran Sheikh, Pallavi Nair) carry no brand, so each owner stays single and dedicated. Relief is opt-in: an operations manager aligns a bench agent to a brand when a gap needs cover.
- Mixed calendars: 2 brands operate all days, 18 weekdays, 3 business days; 9 public holidays, 4 peak coverage overrides and 10 leaves (9 approved, 1 pending — planned, sick, comp-off and unavailable).
- Managers and pod leads are not rostered; the grid contains the 38 agents.

### Demo mode

The deployed demo runs with `DEMO_RESET=1`: on every page load the SPA calls `POST /api/demo/reset`, which wipes the workspace and reseeds it before the app renders. Clicks, edits, approvals and generated plans are stored normally while you browse, and a refresh puts everything back to the seeded state. Leave the flag off (the default for `cargo run`) to keep changes between restarts.

## API

All JSON, camelCase. `GET /api/org` returns the whole workspace. Roster endpoints:

```
GET    /api/rosters?month=YYYY-MM
POST   /api/rosters/generate        {month, strategy, name?}
GET    /api/rosters/{id}
PATCH  /api/rosters/{id}/entries    {employeeId, date, status, brandId?, processId?, note?}
POST   /api/rosters/{id}/repair
POST   /api/rosters/{id}/status     {action: submit|approve|publish|archive}
POST   /api/rosters/{id}/clone      {name, strategy?}
GET    /api/rosters/compare?month=YYYY-MM        (plans for the month)
GET    /api/rosters/compare?a={rosterId}&b={rosterId}   (detailed diff)
GET    /api/rosters/{id}/export?format=csv|xlsx
POST   /api/insights                {rosterId, issueId}
GET    /api/config                  {demoReset}
POST   /api/demo/reset              wipes and reseeds (403 unless DEMO_RESET=1)
```

Configuration endpoints exist for employees, pods, brands, processes, assignments, overrides, holidays and leaves. See `src/api.rs` for the full router.

## Design decisions

**1. How are employees, brands, processes, pods and their relationships modelled?**
Pods are the organisational unit: each has a lead, and both employees and brands point at a pod. A brand owns processes and carries its own operating calendar plus weekday/weekend/holiday minimums, because "how many people does this brand need" is a brand decision while "how many people does this queue need" is a process decision. The join between people and work is `assignments`, which can point at a brand alone (owner of every process) or at a brand + process (specialist). That one table covers single-owner brands, specialists and cross-brand relief without special cases. Rosters store one entry per employee per day, so "assigned to two processes in a day" is impossible by construction; the validator still checks for overlaps against leave and rest rules.

**2. How does generation decide whether the roster satisfies the constraints?**
Generation is a weighted greedy fill: for each date, each brand, each process, it repeatedly picks the best eligible employee. Eligibility is hard (leave, holiday, off, rest, one-shift-per-day, alignment); preference and fairness are soft scores. The result is not trusted: `validate()` re-derives required coverage from the brand calendar, process minimums, overrides and holidays, compares it with the actual working entries, and checks each employee's leave, off days, holiday work and rest streak. Only then is the plan returned, with issues attached. Required client coverage outranks a preferred off day; the engine may move an off day (within the monthly cap) to protect coverage.

**3. Single-resource brands versus multi-employee brands?**
A single-resource brand has one assignment with `process_id = NULL`: that person is eligible for every process and is the accountable owner. A multi-employee brand has several assignments, usually to different processes, plus at least one generic owner so the brand is never dependent on one queue. The UI labels the owner and displays the full team. Relief floaters are deliberately capped at two brands, so "cover" never turns into an unmanageable portfolio. The seed demonstrates 19 single-owner brands and 4 multi-person brands: two all-day flagships with two CS seats plus ACC and NDR, and two business-day brands with separate CS and Retention processes.

**4. What happens when the only person on a brand is unavailable?**
Their day is blocked by leave and the engine cannot fill the process from the brand's own team. The roster records a `coverage_gap` at critical severity with the brand, process, date and shortfall, plus suggested employees (aligned relief first, then eligible people who could be borrowed). **Repair roster** re-runs the scheduler over the existing plan and fills what it can; if every candidate is already working or off, the gap remains visible for the manager, who can reassign a person from Setup / Roster and repair again. The app never hides a gap by silently lowering the requirement.

**5. Conflicting requirements or insufficient staffing?**
Hard constraints produce issues, not exceptions: leave/comp-off conflicts, holiday work, double duty across processes, too many consecutive days, missing weekly rest, overstaffing and coverage gaps. Soft preferences (preferred off day, fair distribution) influence the score but never block a legal plan. Issues carry severity (critical / warning / info), a plain-language explanation and suggested resources. The Conflicts page groups them, and the Plan page shows the same issues next to the grid. A plan with critical issues can be saved as a draft for review but the UI keeps the shortfall visible; publishing is an explicit human decision.

**6. What is automated and what stays human?**
Automated: coverage derivation, generation, validation, repair, fairness accounting, export, the event log and the first-pass explanation of a conflict. Human: leave approval, plan selection between alternatives, approval/publish, and any conflict the scheduler cannot resolve without breaking a hard rule. The reason is accountability: a roster is a commitment to clients, so the tool proposes and proves, while the operations manager owns the final call.

**7. Doubling the team and brand count?**
The current engine is in-memory and single-node, fine for 38 agents and 37 processes. At double size the plan is: move SQLite to Postgres, generate per pod in parallel, add indexes on entries (roster, date, employee), and replace the greedy scorer with a CP-SAT/ILP model for global optimality on fairness and off moves. Then background jobs (generation queue), pagination/virtualised grids, and role-based access so pod leads can only edit their pod. The APIs already isolate generation and validation, so the swap would not touch the UI contract.

**8. One more week — what first?**
First, an end-to-end scenario suite (availability change → regenerate → approval) with property tests that coverage never drops silently. Second, auth and RBAC, because "self-service leave" only makes sense with real identities. Third, a what-if simulator showing coverage and fairness before a manager commits a change. Performance and an LLM-written explanation layer come after those, not before.

## Assumptions

- A shift is one full working day; the 8-hour morning/evening/general labels are descriptive, not separately scheduled blocks.
- Agents are rostered; the operations manager and pod leads are not.
- One assignment per employee per day. Multi-brand work therefore means different days, not split days.
- Required coverage is per process and per day; a brand owner with a `NULL` process counts for any of that brand's processes.
- Leave must be approved to block scheduling; pending leave is visible but does not remove the person from the plan.
- The demo month is December 2026. Dates are seeded so the dataset shows calendars, holidays, overrides and leave together.
- Authentication is out of scope for this build: the header switches between manager, pod lead and agent roles to demonstrate the workflow. CORS is permissive for local development.

## Deployment

Live on Railway: **https://shiftgrid-production.up.railway.app**

Railway builds the repository's `Dockerfile` (Node stage builds the SPA, Rust stage builds the release binary, final Debian-slim stage serves it), mounts a volume at `/data` for SQLite, and health-checks `/api/health` on every deploy. `railway.json` pins the builder and the health check; no secrets are baked into the image. The container runs as root because Railway mounts the data volume root-owned and the SQLite file must be writable; the build stages are pinned by tag (`node:22-alpine`, `rust:1.99-bookworm`, `debian:bookworm-slim`).

| Setting | Value |
| --- | --- |
| `PORT` | `8080` (Railway domain targets it) |
| `DATABASE_PATH` | `/data/roster.db` (volume mount) |
| `WEB_DIR` | `/app/web/dist` |
| `RUST_LOG` | `shiftgrid=info,tower_http=warn` |
| Health check | `GET /api/health` |

Rollback: Railway keeps every previous deployment — open the service's deployments list and redeploy the last good build (or `railway rollback`). The volume is untouched by a redeploy, so roster data survives. Schema changes are forward-only sqlx migrations; a rollback needs the older binary to tolerate any newer columns, so keep migrations additive.

Running the container yourself:

```bash
docker build -t shiftgrid .
docker run -p 8787:8787 -v shiftgrid-data:/data shiftgrid
```

Use a persistent volume for `/data` (SQLite). Set `DATABASE_PATH`, `PORT` and `WEB_DIR` as needed. Note: Railway rejects a Dockerfile `VOLUME` instruction, so the mount is declared on the platform instead.

## License

[MIT](LICENSE) © ShiftGrid contributors.
