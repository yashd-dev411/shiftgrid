import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react'
import type { ReactNode } from 'react'
import { api, getActor, setActor } from './api'
import type {
  EventRow,
  Org,
  Persona,
  RosterDetail,
  RosterSummary,
} from './types'

interface DataCtx {
  org: Org | null
  error: string | null
  loading: boolean
  month: string
  setMonth: (month: string) => void
  rosters: RosterSummary[]
  rosterId: number | null
  selectRoster: (id: number) => void
  detail: RosterDetail | null
  detailLoading: boolean
  events: EventRow[]
  refresh: () => Promise<void>
  refreshDetail: () => Promise<void>
  actor: Persona | null
  setActorId: (id: number) => void
  today: string
}

const Ctx = createContext<DataCtx | null>(null)

const SELECTED = 'shiftgrid.roster.'

export function DataProvider({ children }: { children: ReactNode }) {
  const [org, setOrg] = useState<Org | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [loading, setLoading] = useState(true)
  const [month, setMonthState] = useState('')
  const [rosters, setRosters] = useState<RosterSummary[]>([])
  const [rosterId, setRosterId] = useState<number | null>(null)
  const [detail, setDetail] = useState<RosterDetail | null>(null)
  const [detailLoading, setDetailLoading] = useState(false)
  const [events, setEvents] = useState<EventRow[]>([])
  const [actorId, setActorIdState] = useState<number | null>(getActor())

  const monthRef = useRef(month)
  monthRef.current = month

  const rosterIdRef = useRef<number | null>(rosterId)
  rosterIdRef.current = rosterId

  const loadOrg = useCallback(async () => {
    const next = await api.org()
    setOrg(next)
    setActorIdState((current) => {
      const exists = next.personas.some((p) => p.id === current)
      const chosen = exists ? current : (next.personas[0]?.id ?? null)
      if (chosen !== null) setActor(chosen)
      return chosen
    })
    setMonthState((current) => {
      if (current && next.months.includes(current)) return current
      const todayMonth = `${next.today.slice(0, 7)}-01`
      if (next.months.includes(todayMonth)) return todayMonth
      return next.months[0] ?? todayMonth
    })
    setError(null)
    return next
  }, [])

  const loadMonth = useCallback(async (m: string) => {
    if (!m) return null
    const list = await api.rosters(m)
    setRosters(list)
    const current = rosterIdRef.current
    const saved = Number(localStorage.getItem(`${SELECTED}${m}`) ?? 0)
    const candidate =
      (current && list.find((r) => r.roster.id === current)?.roster.id) ||
      (saved && list.find((r) => r.roster.id === saved)?.roster.id) ||
      list.find((r) => r.roster.status === 'published')?.roster.id ||
      list.find((r) => r.roster.status === 'approved')?.roster.id ||
      list[0]?.roster.id ||
      null
    rosterIdRef.current = candidate
    setRosterId(candidate)
    return candidate
  }, [])

  const loadDetail = useCallback(async (id: number | null) => {
    if (!id) {
      setDetail(null)
      return
    }
    setDetailLoading(true)
    try {
      setDetail(await api.roster(id))
    } finally {
      setDetailLoading(false)
    }
  }, [])

  useEffect(() => {
    let alive = true
    ;(async () => {
      try {
        await loadOrg()
      } catch (err) {
        if (alive) setError((err as Error).message)
      } finally {
        if (alive) setLoading(false)
      }
    })()
    return () => {
      alive = false
    }
  }, [loadOrg])

  useEffect(() => {
    if (!month) return
    loadMonth(month).catch((err) => setError((err as Error).message))
  }, [month, loadMonth])

  useEffect(() => {
    if (!rosterId) {
      setDetail(null)
      return
    }
    localStorage.setItem(`${SELECTED}${monthRef.current}`, String(rosterId))
    loadDetail(rosterId).catch((err) => setError((err as Error).message))
  }, [rosterId, loadDetail])

  const refresh = useCallback(async () => {
    await loadOrg()
    let id = rosterIdRef.current
    if (monthRef.current) id = await loadMonth(monthRef.current)
    await loadDetail(id)
    try {
      setEvents(await api.events())
    } catch {
      /* notifications are optional */
    }
  }, [loadOrg, loadMonth, loadDetail])

  const refreshDetail = useCallback(async () => {
    await loadDetail(rosterId)
    if (monthRef.current) await loadMonth(monthRef.current)
    try {
      setEvents(await api.events())
    } catch {
      /* ignore */
    }
  }, [loadDetail, loadMonth, rosterId])

  useEffect(() => {
    api
      .events()
      .then(setEvents)
      .catch(() => setEvents([]))
  }, [])

  const setMonth = useCallback((m: string) => {
    setRosterId(null)
    setDetail(null)
    setMonthState(m)
  }, [])

  const selectRoster = useCallback((id: number) => {
    setRosterId(id)
  }, [])

  const setActorId = useCallback((id: number) => {
    setActor(id)
    setActorIdState(id)
  }, [])

  const value = useMemo<DataCtx>(
    () => ({
      org,
      error,
      loading,
      month,
      setMonth,
      rosters,
      rosterId,
      selectRoster,
      detail,
      detailLoading,
      events,
      refresh,
      refreshDetail,
      actor: org?.personas.find((p) => p.id === actorId) ?? org?.personas[0] ?? null,
      setActorId,
      today: org?.today ?? new Date().toISOString().slice(0, 10),
    }),
    [
      org,
      error,
      loading,
      month,
      setMonth,
      rosters,
      rosterId,
      selectRoster,
      detail,
      detailLoading,
      events,
      refresh,
      refreshDetail,
      actorId,
      setActorId,
    ],
  )

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>
}

export function useData() {
  const ctx = useContext(Ctx)
  if (!ctx) throw new Error('useData must be used inside DataProvider')
  return ctx
}
