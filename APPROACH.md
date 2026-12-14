# Approach note

## Problem framing

The assessment asks for a roster that is *correct first*: every required brand/process day covered, every exception explained. So the design separates three concerns:

1. **Configuration** — who and what exists: pods, brands, processes, assignments, calendars, leaves, holidays, overrides.
2. **Scheduling** — a deterministic engine that proposes a plan.
3. **Validation** — an independent check that recomputes demand and audits the plan before it is shown or published.

The UI never derives coverage on its own; it renders what the backend's validator produced. That keeps one source of truth.

## Data model decisions

- A brand carries the operating calendar and minimums, because clients buy a brand-level service. Processes carry their own minimums for queues that need different depth.
- One `assignments` table models all three real-world shapes: whole-brand owner (`process_id NULL`), process specialist, and cross-brand relief. No role-specific tables.
- One `roster_entries` row per employee per day makes double-booking structurally impossible and keeps editing simple.
- Leaves are separate from entries: a leave is a request/decision, an entry is what the plan does about it. Only approved leave blocks work.

## Scheduling

A weighted greedy fill per day and process, with hard eligibility (alignment, availability, rest, one assignment/day) and soft scoring (fairness, protected offs, preference, streak, relief priority, generic cover, history). Three strategies change the weights, not the code path, which keeps behaviour explainable: a manager can say "protect offs" and know exactly what will be sacrificed. A bounded single-swap local-search pass runs after the fill and closes gaps that greedy leaves where one swap is legal.

Greedy is the right trade-off at this size: 38 agents × 37 processes × 31 days is small, results are instant, and every assignment can be explained. A global optimiser would improve fairness marginally at the cost of opacity and runtime; the README's scale answer describes that migration.

## Change handling

Manual edits and repair both end with the same validator. Repair re-runs the fill over existing entries, so it only touches gaps; it cannot silently rewrite a manager's decisions. When no eligible person is free, the gap remains critical with suggestions, which is the honest outcome: the system explains what needs attention instead of inventing coverage.

## Trade-offs

- **Greedy vs optimal** — speed and explainability over a few fairness points.
- **SQLite vs Postgres** — zero-setup single binary for the assessment; the store is isolated so the swap is local to `store.rs`.
- **No auth vs RBAC** — the role switcher demonstrates the approval workflow; real identities are the first post-assessment addition.
- **Deterministic explanations vs LLM** — no external key or latency, and the explanation is always reproducible; the endpoint shape allows an LLM to replace the text layer without touching scheduling.
- **Rule-based conflict detection** — coverage, leave, rest, holiday and off rules are checkable and testable. Shift compatibility is modelled as an optional per-process window (morning, general, evening) compared with each person's own shift; it is not an hour-precise overlap check, so two processes on the same window cannot conflict with each other.

## Verification

`cargo test` covers the engine's constraint and validation paths (10 unit tests, including the process shift-window rule), plus 11 API contract tests and 6 store contract tests running against a real temporary SQLite database. The frontend is checked by `tsc -b`, the Vite production build, `oxlint` (0 errors) and an i18n checker that validates all three locales, ICU placeholders and plural categories. A fresh-database API run exercised seed → pod creation → generation → manual leave → gap issue → repair → approved leave → January generation → submit/approve/publish → insight → CSV/XLSX export (17 assertions, all passing after correcting an expected entry count to 38 agents × 31 days).
