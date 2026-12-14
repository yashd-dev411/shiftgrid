import { useMemo } from 'react'
import { useData } from './data'
import type {
  Brand,
  Employee,
  Entry,
  Org,
  Pod,
  Process,
  RosterDetail,
} from './types'

export interface OrgMaps {
  empById: Map<number, Employee>
  brandById: Map<number, Brand>
  processById: Map<number, Process>
  podById: Map<number, Pod>
  brandProcesses: (brandId: number) => Process[]
  podEmployees: (podId: number) => Employee[]
  employeeBrands: (employeeId: number) => Brand[]
  employeeLabel: (id: number | null) => string
  brandLabel: (id: number | null) => string
  processLabel: (id: number | null) => string
}

export function buildMaps(org: Org | null): OrgMaps {
  const empById = new Map((org?.employees ?? []).map((e) => [e.id, e]))
  const brandById = new Map((org?.brands ?? []).map((b) => [b.id, b]))
  const processById = new Map((org?.processes ?? []).map((p) => [p.id, p]))
  const podById = new Map((org?.pods ?? []).map((p) => [p.id, p]))

  return {
    empById,
    brandById,
    processById,
    podById,
    brandProcesses: (brandId) => (org?.processes ?? []).filter((p) => p.brandId === brandId),
    podEmployees: (podId) => (org?.employees ?? []).filter((e) => e.podId === podId),
    employeeBrands: (employeeId) => {
      const ids = new Set(
        (org?.assignments ?? [])
          .filter((a) => a.employeeId === employeeId)
          .map((a) => a.brandId),
      )
      return [...ids].map((id) => brandById.get(id)).filter((b): b is Brand => Boolean(b))
    },
    employeeLabel: (id) => (id && empById.get(id)?.name) || '—',
    brandLabel: (id) => (id && brandById.get(id)?.name) || '—',
    processLabel: (id) => (id && processById.get(id)?.name) || '—',
  }
}

export function useMaps() {
  const { org } = useData()
  return useMemo(() => buildMaps(org), [org])
}

export function coverageKey(processId: number, date: string) {
  return `${processId}:${date}`
}

export function coverageMap(detail: RosterDetail | null) {
  const map = new Map<string, { required: number; assigned: number }>()
  for (const cell of detail?.coverage ?? []) {
    map.set(coverageKey(cell.processId, cell.date), {
      required: cell.required,
      assigned: cell.assigned,
    })
  }
  return map
}

export function coverageTone(filled: number, required: number): 'ok' | 'warn' | 'danger' | 'closed' {
  if (required <= 0) return 'closed'
  if (filled >= required) return 'ok'
  const ratio = filled / required
  return ratio >= 0.75 ? 'warn' : 'danger'
}

export function entriesByEmployee(detail: RosterDetail | null) {
  const map = new Map<number, Map<string, Entry>>()
  for (const entry of detail?.entries ?? []) {
    let days = map.get(entry.employeeId)
    if (!days) {
      days = new Map()
      map.set(entry.employeeId, days)
    }
    days.set(entry.date, entry)
  }
  return map
}

export function monthDays(month: string): string[] {
  const [y, m] = month.split('-').map(Number)
  const total = new Date(Date.UTC(y, m, 0)).getUTCDate()
  return Array.from({ length: total }, (_, i) => `${month.slice(0, 7)}-${String(i + 1).padStart(2, '0')}`)
}

export function weekdayOf(iso: string) {
  // 0 = Monday ... 6 = Sunday, matching the scheduling rules
  const d = new Date(`${iso}T00:00:00Z`).getUTCDay()
  return (d + 6) % 7
}

export function isWeekend(iso: string) {
  return weekdayOf(iso) >= 5
}

export function isoRange(start: string, end: string): string[] {
  const out: string[] = []
  const from = new Date(`${start}T00:00:00Z`).getTime()
  const to = new Date(`${end}T00:00:00Z`).getTime()
  for (let t = from; t <= to; t += 86_400_000) {
    out.push(new Date(t).toISOString().slice(0, 10))
  }
  return out
}

export function initials(name: string) {
  return name
    .split(/\s+/)
    .slice(0, 2)
    .map((p) => p[0]?.toUpperCase() ?? '')
    .join('')
}

export function leaveOn(org: Org | null, employeeId: number, date: string) {
  return (org?.leaves ?? []).find(
    (l) =>
      l.employeeId === employeeId &&
      l.status === 'approved' &&
      l.startDate <= date &&
      l.endDate >= date,
  )
}

export function holidayOn(org: Org | null, date: string, brandId?: number | null, podId?: number | null) {
  return (org?.holidays ?? []).find((h) => {
    if (h.date !== date) return false
    if (h.scope === 'company') return true
    if (h.scope === 'brand') return brandId != null && h.scopeId === brandId
    if (h.scope === 'pod') return podId != null && h.scopeId === podId
    return false
  })
}

export function calendarClosed(calendar: string, weekend: boolean, isHoliday: boolean) {
  switch (calendar) {
    case 'all_days':
      return false
    case 'except_holidays':
      return isHoliday
    case 'weekdays':
      return weekend || isHoliday
    case 'business_days':
      return weekend || isHoliday
    default:
      return false
  }
}

export function pctTone(pct: number): 'ok' | 'warn' | 'danger' {
  if (pct >= 99.5) return 'ok'
  if (pct >= 97) return 'warn'
  return 'danger'
}
