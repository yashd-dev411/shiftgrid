import type {
  CoverageOverride,
  Employee,
  EventRow,
  Holiday,
  Insight,
  Leave,
  Org,
  Process,
  RosterDetail,
  RosterSummary,
  Strategy,
  Assignment,
} from './types'

const ACTOR_KEY = 'shiftgrid.actor'
const LOCALE_KEY = 'shiftgrid.locale'

export function getActor(): number | null {
  const v = localStorage.getItem(ACTOR_KEY)
  return v ? Number(v) : null
}
export function setActor(id: number | null) {
  if (id === null) localStorage.removeItem(ACTOR_KEY)
  else localStorage.setItem(ACTOR_KEY, String(id))
}

export function getStoredLocale(): string {
  return localStorage.getItem(LOCALE_KEY) || 'en'
}
export function setStoredLocale(code: string) {
  localStorage.setItem(LOCALE_KEY, code)
}

async function req<T>(path: string, init?: RequestInit): Promise<T> {
  const headers = new Headers(init?.headers)
  headers.set('content-type', 'application/json')
  const actor = getActor()
  if (actor) headers.set('x-actor-id', String(actor))
  const res = await fetch(`/api${path}`, { ...init, headers })
  if (!res.ok) {
    let message = `${res.status} ${res.statusText}`
    try {
      const body = (await res.json()) as { error?: string }
      if (body.error) message = body.error
    } catch {
      /* keep status text */
    }
    throw new Error(message)
  }
  if (res.status === 204) return undefined as T
  return (await res.json()) as T
}

export const api = {
  org: () => req<Org>('/org'),
  events: () => req<EventRow[]>('/events'),
  rosters: (month: string) => req<RosterSummary[]>(`/rosters?month=${month}`),
  roster: (id: number) => req<RosterDetail>(`/rosters/${id}`),
  generate: (month: string, strategy: Strategy, name?: string) =>
    req<{ rosterId: number; detail: RosterDetail }>('/rosters/generate', {
      method: 'POST',
      body: JSON.stringify({ month, strategy, name }),
    }),
  patchEntry: (
    id: number,
    body: {
      employeeId: number
      date: string
      status: string
      brandId?: number | null
      processId?: number | null
      note?: string
    },
  ) => req<RosterDetail>(`/rosters/${id}/entries`, { method: 'PATCH', body: JSON.stringify(body) }),
  status: (id: number, action: 'submit' | 'approve' | 'publish' | 'archive') =>
    req<RosterDetail>(`/rosters/${id}/status`, {
      method: 'POST',
      body: JSON.stringify({ action }),
    }),
  repair: (id: number) => req<RosterDetail>(`/rosters/${id}/repair`, { method: 'POST', body: '{}' }),
  clone: (id: number, name?: string) =>
    req<{ rosterId: number; detail: RosterDetail }>(`/rosters/${id}/clone`, {
      method: 'POST',
      body: JSON.stringify({ name }),
    }),
  removeRoster: (id: number) => req<{ deleted: number }>(`/rosters/${id}`, { method: 'DELETE' }),
  insight: (rosterId: number, issueId: string) =>
    req<Insight>('/insights', {
      method: 'POST',
      body: JSON.stringify({ rosterId, issueId }),
    }),

  createEmployee: (body: Partial<Employee> & { name: string; podId: number }) =>
    req<{ id: number }>('/employees', { method: 'POST', body: JSON.stringify(body) }),
  updateEmployee: (id: number, body: Partial<Employee>) =>
    req<{ id: number }>(`/employees/${id}`, { method: 'PATCH', body: JSON.stringify(body) }),
  createPod: (body: { name: string; leadId: number | null; color: string }) =>
    req<{ id: number }>('/pods', { method: 'POST', body: JSON.stringify(body) }),
  updatePod: (id: number, body: { name: string; leadId: number | null; color: string }) =>
    req<{ id: number }>(`/pods/${id}`, { method: 'PATCH', body: JSON.stringify(body) }),

  createBrand: (body: Record<string, unknown>) =>
    req<{ id: number }>('/brands', { method: 'POST', body: JSON.stringify(body) }),
  updateBrand: (id: number, body: Record<string, unknown>) =>
    req<{ id: number }>(`/brands/${id}`, { method: 'PATCH', body: JSON.stringify(body) }),
  removeBrand: (id: number) => req<{ deleted: number }>(`/brands/${id}`, { method: 'DELETE' }),

  createProcess: (body: Partial<Process>) =>
    req<{ id: number }>('/processes', { method: 'POST', body: JSON.stringify(body) }),
  updateProcess: (id: number, body: Partial<Process>) =>
    req<{ id: number }>(`/processes/${id}`, { method: 'PATCH', body: JSON.stringify(body) }),
  removeProcess: (id: number) =>
    req<{ deleted: number }>(`/processes/${id}`, { method: 'DELETE' }),

  createAssignment: (body: Partial<Assignment>) =>
    req<{ id: number }>('/assignments', { method: 'POST', body: JSON.stringify(body) }),
  removeAssignment: (id: number) =>
    req<{ deleted: number }>(`/assignments/${id}`, { method: 'DELETE' }),

  createOverride: (body: Partial<CoverageOverride>) =>
    req<{ id: number }>('/overrides', { method: 'POST', body: JSON.stringify(body) }),
  removeOverride: (id: number) =>
    req<{ deleted: number }>(`/overrides/${id}`, { method: 'DELETE' }),

  createHoliday: (body: Partial<Holiday>) =>
    req<{ id: number }>('/holidays', { method: 'POST', body: JSON.stringify(body) }),
  removeHoliday: (id: number) =>
    req<{ deleted: number }>(`/holidays/${id}`, { method: 'DELETE' }),

  createLeave: (body: Partial<Leave> & { employeeId: number; startDate: string; endDate: string }) =>
    req<{ id: number }>('/leaves', { method: 'POST', body: JSON.stringify(body) }),
  updateLeave: (id: number, body: Record<string, unknown>) =>
    req<{ id: number }>(`/leaves/${id}`, { method: 'PATCH', body: JSON.stringify(body) }),
  removeLeave: (id: number) => req<{ deleted: number }>(`/leaves/${id}`, { method: 'DELETE' }),
}

export function exportUrl(rosterId: number, format: 'csv' | 'xlsx') {
  return `/api/rosters/${rosterId}/export?format=${format}`
}
