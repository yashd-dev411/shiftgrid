export type DayStatus =
  | 'working'
  | 'weekly_off'
  | 'holiday'
  | 'leave'
  | 'comp_off'
  | 'unavailable'
  | 'bench'

export type Calendar = 'all_days' | 'except_holidays' | 'weekdays' | 'business_days'
export type Role = 'manager' | 'pod_lead' | 'agent'
export type Strategy = 'balanced' | 'coverage_first' | 'protect_offs'
export type RosterStatus = 'draft' | 'in_review' | 'approved' | 'published' | 'archived'

export interface Pod {
  id: number
  name: string
  leadId: number | null
  color: string
}

export interface Employee {
  id: number
  name: string
  email: string
  podId: number
  role: Role
  weeklyOffDays: number[]
  preferredOffDay: number | null
  shift: 'morning' | 'general' | 'evening'
  active: boolean
  joinedOn: string
  hue: number
}

export interface Brand {
  id: number
  name: string
  code: string
  podId: number
  color: string
  calendar: Calendar
  notes: string
}

export interface Process {
  id: number
  brandId: number
  name: string
  code: string
  calendar: Calendar | null
  minWeekday: number
  minWeekend: number
  minHoliday: number
  shift: 'morning' | 'general' | 'evening' | null
}

export interface Assignment {
  id: number
  employeeId: number
  brandId: number
  processId: number | null
  isPrimary: boolean
}

export interface CoverageOverride {
  id: number
  processId: number
  date: string
  minStaff: number
  reason: string
}

export interface Holiday {
  id: number
  date: string
  name: string
  scope: 'company' | 'brand' | 'pod'
  scopeId: number | null
}

export type LeaveKind = 'planned_leave' | 'comp_off' | 'sick_leave' | 'unavailable'

export interface Leave {
  id: number
  employeeId: number
  startDate: string
  endDate: string
  kind: LeaveKind
  status: 'pending' | 'approved' | 'rejected'
  note: string
}

export interface Rules {
  maxConsecutiveDays: number
  minRestDaysPerWeek: number
  maxOffMovesPerMonth: number
  weekStart: number
}

export interface Persona {
  id: number
  name: string
  role: string
}

export interface Org {
  pods: Pod[]
  employees: Employee[]
  brands: Brand[]
  processes: Process[]
  assignments: Assignment[]
  overrides: CoverageOverride[]
  holidays: Holiday[]
  leaves: Leave[]
  rules: Rules
  personas: Persona[]
  months: string[]
  today: string
}

export interface Roster {
  id: number
  month: string
  name: string
  strategy: Strategy
  status: RosterStatus
  version: number
  parentId: number | null
  createdBy: string
  createdAt: string
  publishedAt: string | null
  notes: string
}

export interface Entry {
  employeeId: number
  date: string
  status: DayStatus
  brandId: number | null
  processId: number | null
  movedOff: boolean
  note: string
}

export interface CoverageCell {
  date: string
  brandId: number
  processId: number
  required: number
  assigned: number
}

export interface Metrics {
  requiredShifts: number
  filledShifts: number
  coveragePct: number
  gapCount: number
  gapDays: number
  workingDays: number
  offsHonoredPct: number
  offsMoved: number
  avgWorkDays: number
  maxWorkDays: number
  minWorkDays: number
  workloadSpread: number
  compOffsEarned: number
}

export type Severity = 'critical' | 'warning' | 'info'

export interface Issue {
  id: string
  code: string
  severity: Severity
  date: string | null
  employeeId: number | null
  brandId: number | null
  processId: number | null
  title: string
  detail: string
  suggestions: string[]
  suggestedEmployeeIds: number[]
}

export interface EventRow {
  id: number
  rosterId: number | null
  kind: string
  message: string
  actor: string
  createdAt: string
  employeeIds: number[]
}

export interface RosterDetail {
  roster: Roster
  entries: Entry[]
  coverage: CoverageCell[]
  issues: Issue[]
  metrics: Metrics
  events: EventRow[]
}

export interface RosterSummary {
  roster: Roster
  metrics: Metrics
  critical: number
  warnings: number
  planRank: number
}

export interface Insight {
  headline: string
  paragraphs: string[]
  actions: string[]
  confidence: string
}

export const WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']

export const statusKey: Record<DayStatus, string> = {
  working: 'status.working',
  weekly_off: 'status.weekly_off',
  holiday: 'status.holiday',
  leave: 'status.leave',
  comp_off: 'status.comp_off',
  unavailable: 'status.unavailable',
  bench: 'status.bench',
}
