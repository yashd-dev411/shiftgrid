import { useMemo, useState } from 'react'
import { Link } from 'react-router-dom'
import { Filter, Search, Wrench } from 'lucide-react'
import { useData } from '../data'
import { api } from '../api'
import { useFmt, useT } from '../i18n'
import { Badge, Button, Card, Drawer, Empty, Field, Input, Select, Textarea, useAction, cx } from '../ui'
import {
  coverageMap,
  coverageTone,
  entriesByEmployee,
  isWeekend,
  monthDays,
  weekdayOf,
} from '../lib'
import { statusKey } from '../types'
import type { DayStatus, Entry } from '../types'

const EDITABLE: DayStatus[] = ['working', 'weekly_off', 'holiday', 'leave', 'comp_off', 'unavailable', 'bench']

interface Editing {
  employeeId: number
  date: string
}

export default function RosterPage() {
  const t = useT()
  const fmt = useFmt()
  const { org, detail, month, today, rosterId, refreshDetail } = useData()
  const { busy, run } = useAction()

  const [view, setView] = useState<'people' | 'processes'>('people')
  const [pod, setPod] = useState('all')
  const [brand, setBrand] = useState('all')
  const [search, setSearch] = useState('')
  const [editing, setEditing] = useState<Editing | null>(null)
  const [status, setStatus] = useState<DayStatus>('working')
  const [brandId, setBrandId] = useState<number | ''>('')
  const [processId, setProcessId] = useState<number | ''>('')
  const [note, setNote] = useState('')
  const [addLeave, setAddLeave] = useState(false)

  const days = useMemo(() => monthDays(month || `${today.slice(0, 7)}-01`), [month, today])
  const entries = useMemo(() => entriesByEmployee(detail), [detail])
  const coverage = useMemo(() => coverageMap(detail), [detail])

  const brandEmployees = useMemo(() => {
    if (!org || brand === 'all') return null
    const ids = new Set(org.assignments.filter((a) => a.brandId === Number(brand)).map((a) => a.employeeId))
    return ids
  }, [org, brand])

  const rows = useMemo(() => {
    if (!org) return []
    return org.employees
      .filter((e) => e.active)
      .filter((e) => (pod === 'all' ? true : e.podId === Number(pod)))
      .filter((e) => (brandEmployees ? brandEmployees.has(e.id) : true))
      .filter((e) => (search ? e.name.toLowerCase().includes(search.toLowerCase()) : true))
      .filter((e) => entries.has(e.id) || e.role === 'agent')
      .sort((a, b) => {
        const pa = org.pods.findIndex((p) => p.id === a.podId)
        const pb = org.pods.findIndex((p) => p.id === b.podId)
        return pa - pb || a.name.localeCompare(b.name)
      })
  }, [org, pod, brand, search, brandEmployees, entries])

  const dayTotals = useMemo(() => {
    const map = new Map<string, { required: number; assigned: number }>()
    for (const cell of detail?.coverage ?? []) {
      const row = map.get(cell.date) ?? { required: 0, assigned: 0 }
      row.required += cell.required
      row.assigned += cell.assigned
      map.set(cell.date, row)
    }
    return map
  }, [detail])

  const processRows = useMemo(() => {
    if (!org) return []
    const brands = new Map(org.brands.map((b) => [b.id, b]))
    const needle = search.toLowerCase()
    return org.processes
      .map((p) => ({ process: p, brand: brands.get(p.brandId) }))
      .filter((row): row is { process: typeof row.process; brand: NonNullable<typeof row.brand> } => Boolean(row.brand))
      .filter(({ brand: b }) => (pod === 'all' ? true : b.podId === Number(pod)))
      .filter(({ brand: b }) => (brand === 'all' ? true : b.id === Number(brand)))
      .filter(({ process: p, brand: b }) =>
        needle ? `${b.code} ${b.name} ${p.name}`.toLowerCase().includes(needle) : true,
      )
      .sort((a, b) => a.brand.name.localeCompare(b.brand.name) || a.process.name.localeCompare(b.process.name))
  }, [org, pod, brand, search])

  const processTotals = useMemo(() => {
    const map = new Map<string, { required: number; assigned: number }>()
    for (const { process: p } of processRows) {
      for (const d of days) {
        const cell = coverage.get(`${p.id}:${d}`)
        if (!cell) continue
        const row = map.get(d) ?? { required: 0, assigned: 0 }
        row.required += cell.required
        row.assigned += cell.assigned
        map.set(d, row)
      }
    }
    return map
  }, [processRows, days, coverage])

  const namesByProcess = useMemo(() => {
    const map = new Map<string, string[]>()
    if (!detail || !org) return map
    for (const e of detail.entries) {
      if (e.status !== 'working' || !e.brandId) continue
      const name = org.employees.find((x) => x.id === e.employeeId)?.name ?? `#${e.employeeId}`
      const processIds = e.processId
        ? [e.processId]
        : org.processes.filter((p) => p.brandId === e.brandId).map((p) => p.id)
      for (const pid of processIds) {
        const key = `${pid}:${e.date}`
        const list = map.get(key) ?? []
        list.push(name)
        map.set(key, list)
      }
    }
    return map
  }, [detail, org])

  const gapHere = useMemo(() => {
    if (!editing || !brandId) return []
    return (org?.processes ?? [])
      .filter((p) => p.brandId === Number(brandId))
      .map((p) => ({ p, cell: coverage.get(`${p.id}:${editing.date}`) }))
      .filter(({ cell }) => cell && cell.assigned < cell.required)
  }, [editing, brandId, org, coverage])

  if (!detail || !rosterId) {
    return (
      <div className="page">
        <header className="page__head">
          <div>
            <div className="kicker">{t('roster.kicker')}</div>
            <h1 className="page__title">{t('roster.title')}</h1>
            <p className="page__sub">{t('roster.subtitle')}</p>
          </div>
        </header>
        <Empty
          title={t('overview.noRoster')}
          body={t('overview.noRosterHint')}
          action={
            <Link to="/plans" className="btn btn--primary">
              {t('actions.newPlan')}
            </Link>
          }
        />
      </div>
    )
  }

  const { metrics } = detail
  const openEditor = (employeeId: number, date: string) => {
    const entry = entries.get(employeeId)?.get(date)
    const emp = org?.employees.find((e) => e.id === employeeId)
    const primary = org?.assignments.find((a) => a.employeeId === employeeId && a.isPrimary)
    setEditing({ employeeId, date })
    setStatus(entry?.status ?? 'working')
    setBrandId(entry?.brandId ?? primary?.brandId ?? '')
    setProcessId(entry?.processId ?? '')
    setNote(entry?.note ?? '')
    setAddLeave(false)
    void emp
  }

  const editingEmployee = editing ? org?.employees.find((e) => e.id === editing.employeeId) : undefined
  const brandsForPicker = org?.brands ?? []
  const processesForPicker = brandId
    ? (org?.processes ?? []).filter((p) => p.brandId === Number(brandId))
    : []

  const save = () =>
    run(async () => {
      if (!editing || !rosterId) return
      await api.patchEntry(rosterId, {
        employeeId: editing.employeeId,
        date: editing.date,
        status,
        brandId: status === 'working' ? brandId || null : null,
        processId: status === 'working' ? processId || null : null,
        note,
      })
      if (addLeave && status === 'leave') {
        await api.createLeave({
          employeeId: editing.employeeId,
          startDate: editing.date,
          endDate: editing.date,
          kind: 'planned_leave',
          status: 'approved',
          note,
        })
      }
      await refreshDetail()
      setEditing(null)
    }, t('toast.saved'))

  const repair = () =>
    run(async () => {
      if (!rosterId) return
      await api.repair(rosterId)
      await refreshDetail()
    }, t('toast.repaired'))

  const tone = coverageTone(metrics.filledShifts, metrics.requiredShifts)

  return (
    <div className="page">
      <header className="page__head">
        <div>
          <div className="kicker">{t('roster.kicker')}</div>
          <h1 className="page__title">{t('roster.title')}</h1>
          <p className="page__sub">{t('roster.subtitle')}</p>
        </div>
        <div className="page__actions">
          <Badge tone={tone === 'ok' ? 'ok' : tone === 'warn' ? 'warn' : 'danger'}>
            {t('common.coverage')} {fmt.pct(metrics.coveragePct)}
          </Badge>
          <Badge tone="ghost">{t('overview.offsMoved')} {fmt.num(metrics.offsMoved)}</Badge>
          <Button variant="quiet" icon={<Wrench size={15} />} loading={busy} onClick={repair}>
            {t('actions.repair')}
          </Button>
        </div>
      </header>

      <Card flush>
        <div className="rostertools">
          <Filter size={15} className="muted" aria-hidden />
          <div className="segmented" role="group" aria-label={t('roster.view')}>
            <button type="button" className={view === 'people' ? 'is-active' : ''} onClick={() => setView('people')}>
              {t('roster.viewPeople')}
            </button>
            <button type="button" className={view === 'processes' ? 'is-active' : ''} onClick={() => setView('processes')}>
              {t('roster.viewProcess')}
            </button>
          </div>
          <Select
            aria-label={t('roster.filterPod')}
            className="select--inline"
            value={pod}
            onChange={(e) => setPod(e.target.value)}
          >
            <option value="all">{t('roster.filterAll')}</option>
            {org?.pods.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </Select>
          <Select
            aria-label={t('roster.filterBrand')}
            className="select--inline"
            value={brand}
            onChange={(e) => setBrand(e.target.value)}
          >
            <option value="all">{t('brands.select')}</option>
            {org?.brands.map((b) => (
              <option key={b.id} value={b.id}>
                {b.name}
              </option>
            ))}
          </Select>
          <div className="grow" style={{ position: 'relative' }}>
            <Search
              size={14}
              aria-hidden
              style={{ position: 'absolute', insetInlineStart: 10, top: 11, color: 'var(--muted)' }}
            />
            <Input
              aria-label={t('roster.search')}
              placeholder={t('roster.search')}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              style={{ paddingInlineStart: 30 }}
            />
          </div>
          <span className="muted" style={{ marginInlineStart: 'auto' }}>
            {view === 'people'
              ? t('roster.show', { count: rows.length })
              : t('roster.showProcesses', { count: processRows.length })}
          </span>
        </div>

        {view === 'processes' ? (
          <div className="grid-scroll">
            <table className="rgrid">
              <thead>
                <tr>
                  <th className="agent">{t('common.process')}</th>
                  {days.map((d) => (
                    <th key={d}>
                      <div
                        className="dayhead"
                        data-weekend={isWeekend(d)}
                        data-today={d === today}
                        title={fmt.dateLong(d)}
                      >
                        <span>{t(`weekday.short.${weekdayOf(d)}`)}</span>
                        <b>{Number(d.slice(8))}</b>
                      </div>
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {processRows.map(({ process: p, brand: b }) => (
                  <tr key={p.id}>
                    <td className="agent">
                      <div className="agentline">
                        <span className="cell__mark" style={{ ['--chip' as string]: b.color }} />
                        <div>
                          <div className="agentline__name">{p.name}</div>
                          <div className="agentline__meta">
                            {b.code} · {b.name}
                          </div>
                        </div>
                      </div>
                    </td>
                    {days.map((d) => {
                      const cell = coverage.get(`${p.id}:${d}`)
                      const assigned = cell?.assigned ?? 0
                      const required = cell?.required ?? 0
                      const names = namesByProcess.get(`${p.id}:${d}`) ?? []
                      return (
                        <td key={d}>
                          <div
                            className="covcell"
                            data-tone={coverageTone(assigned, required)}
                            title={`${b.name} · ${p.name} · ${fmt.date(d)} · ${t('aria.coverage', {
                              date: fmt.date(d),
                            })} ${assigned}/${required}${names.length ? ` · ${names.join(', ')}` : ''}`}
                          >
                            <span className="mono">
                              {assigned}/{required}
                            </span>
                            <span className="covcell__bar" />
                          </div>
                        </td>
                      )
                    })}
                  </tr>
                ))}
              </tbody>
              <tfoot>
                <tr className="covrow">
                  <td className="agent">{t('roster.coverageRow')}</td>
                  {days.map((d) => {
                    const total = processTotals.get(d)
                    const filled = total?.assigned ?? 0
                    const required = total?.required ?? 0
                    return (
                      <td key={d}>
                        <div className="covcell" data-tone={coverageTone(filled, required)}>
                          <span className="mono">
                            {filled}/{required}
                          </span>
                          <span className="covcell__bar" />
                        </div>
                      </td>
                    )
                  })}
                </tr>
              </tfoot>
            </table>
            {processRows.length === 0 && <Empty title={t('roster.noProcesses')} body={t('roster.noProcessesHint')} />}
          </div>
        ) : (
        <div className="grid-scroll">
          <table className="rgrid">
            <thead>
              <tr>
                <th className="agent">{t('common.name')}</th>
                {days.map((d) => (
                  <th key={d}>
                    <div
                      className="dayhead"
                      data-weekend={isWeekend(d)}
                      data-today={d === today}
                      title={fmt.dateLong(d)}
                    >
                      <span>{t(`weekday.short.${weekdayOf(d)}`)}</span>
                      <b>{Number(d.slice(8))}</b>
                    </div>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((emp) => {
                const empEntries = entries.get(emp.id)
                const podName = org?.pods.find((p) => p.id === emp.podId)?.name
                return (
                  <tr key={emp.id}>
                    <td className="agent">
                      <div className="agentline">
                        <span className="avatar avatar--sm" style={{ ['--hue' as string]: emp.hue }}>
                          {emp.name.split(' ').map((p) => p[0]).slice(0, 2).join('')}
                        </span>
                        <Link to={`/person/${emp.id}`} className="agentline__name" style={{ color: 'inherit', textDecoration: 'none' }}>
                          {emp.name}
                        </Link>
                        <span className="agentline__meta">{podName?.split(' ')[0]}</span>
                      </div>
                    </td>
                    {days.map((d) => {
                      const entry: Entry | undefined = empEntries?.get(d)
                      const cellStatus = (entry?.status ?? 'bench') as DayStatus
                      const brandFor = entry?.brandId ? org?.brands.find((b) => b.id === entry.brandId) : undefined
                      return (
                        <td key={d}>
                          <button
                            type="button"
                            className={cx(
                              'cell',
                              `cell--${cellStatus}`,
                              d === today && 'is-today',
                              entry?.movedOff && 'is-moved',
                            )}
                            aria-label={t('aria.editCell', {
                              name: emp.name,
                              date: fmt.date(d),
                            })}
                            title={`${emp.name} · ${fmt.date(d)} · ${t(statusKey[cellStatus])}${
                              brandFor ? ` · ${brandFor.name}` : ''
                            }`}
                            onClick={() => openEditor(emp.id, d)}
                          >
                            {cellStatus === 'working' ? (
                              <>
                                <span
                                  className="cell__mark"
                                  style={{ ['--chip' as string]: brandFor?.color ?? '#16130f' }}
                                />
                                <span className="cell__code">{brandFor?.code ?? '—'}</span>
                              </>
                            ) : (
                              <span className="cell__mark">{cellStatus === 'leave' ? 'L' : cellStatus === 'comp_off' ? 'C' : ''}</span>
                            )}
                          </button>
                        </td>
                      )
                    })}
                  </tr>
                )
              })}
            </tbody>
            <tfoot>
              <tr className="covrow">
                <td className="agent">{t('roster.coverageRow')}</td>
                {days.map((d) => {
                  const total = dayTotals.get(d)
                  const filled = total?.assigned ?? 0
                  const required = total?.required ?? 0
                  const dayTone = coverageTone(filled, required)
                  return (
                    <td key={d}>
                      <div
                        className="covcell"
                        data-tone={dayTone}
                        title={t('aria.coverage', { date: fmt.date(d) })}
                      >
                        <span className="mono">
                          {filled}/{required}
                        </span>
                        <span className="covcell__bar" />
                      </div>
                    </td>
                  )
                })}
              </tr>
            </tfoot>
          </table>
        </div>
        )}

        <div className="gridlegend">
          {(
            [
              ['working', 'status.working'],
              ['weekly_off', 'status.weekly_off'],
              ['holiday', 'status.holiday'],
              ['leave', 'status.leave'],
              ['comp_off', 'status.comp_off'],
              ['bench', 'status.bench'],
            ] as const
          ).map(([toneKey, labelKey]) => (
            <span key={toneKey} className="legend__item">
              <span className="swatch" data-tone={toneKey} /> {t(labelKey)}
            </span>
          ))}
          <span className="legend__item">
            <span className="swatch" data-tone="moved" /> {t('common.moved')}
          </span>
        </div>
      </Card>

      <Drawer
        open={Boolean(editing)}
        title={t('editor.title')}
        subtitle={
          editing && editingEmployee
            ? `${editingEmployee.name} · ${fmt.dateLong(editing.date)}`
            : undefined
        }
        onClose={() => setEditing(null)}
        footer={
          <>
            <Button variant="ghost" onClick={() => setEditing(null)}>
              {t('actions.cancel')}
            </Button>
            <Button variant="primary" loading={busy} onClick={save}>
              {t('editor.save')}
            </Button>
          </>
        }
      >
        {editing && editingEmployee && (
          <>
            {detail.roster.status === 'published' && (
              <div className="insight">
                <div className="insight__head">{t('editor.publishedHint')}</div>
              </div>
            )}

            <Field label={t('editor.status')}>
              <Select value={status} onChange={(e) => setStatus(e.target.value as DayStatus)}>
                {EDITABLE.map((s) => (
                  <option key={s} value={s}>
                    {t(statusKey[s])}
                  </option>
                ))}
              </Select>
            </Field>

            {status === 'working' && (
              <>
                <Field label={t('editor.brand')} hint={t('editor.autoBrand')}>
                  <Select
                    value={brandId}
                    onChange={(e) => {
                      setBrandId(e.target.value ? Number(e.target.value) : '')
                      setProcessId('')
                    }}
                  >
                    <option value="">—</option>
                    {brandsForPicker.map((b) => (
                      <option key={b.id} value={b.id}>
                        {b.name}
                      </option>
                    ))}
                  </Select>
                </Field>
                <Field label={t('editor.process')} hint={t('editor.processHint')}>
                  <Select
                    value={processId}
                    onChange={(e) => setProcessId(e.target.value ? Number(e.target.value) : '')}
                    disabled={!brandId}
                  >
                    <option value="">—</option>
                    {processesForPicker.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.name}
                      </option>
                    ))}
                  </Select>
                </Field>
                {gapHere.length > 0 && (
                  <div className="insight">
                    <div className="insight__head">{t('common.short')}</div>
                    {gapHere.map(({ p, cell }) => (
                      <p key={p.id}>
                        {t('editor.gapHere', { brand: mapsBrand(p.brandId), process: p.name })} ·{' '}
                        <span className="mono">
                          {cell?.assigned}/{cell?.required}
                        </span>
                      </p>
                    ))}
                  </div>
                )}
                <p className="field__hint">{t('editor.workingHint')}</p>
              </>
            )}

            <Field label={t('editor.note')}>
              <Textarea
                value={note}
                onChange={(e) => setNote(e.target.value)}
                placeholder={t('editor.notePlaceholder')}
              />
            </Field>

            {status === 'leave' && !addLeave && (
              <Button
                variant="quiet"
                onClick={() => setAddLeave(true)}
                icon={<span className="dot dot--leave" />}
              >
                {t('editor.addLeave')}
              </Button>
            )}
            {addLeave && <Badge tone="info">{t('leave.status.approved')}</Badge>}
          </>
        )}
      </Drawer>
    </div>
  )

  function mapsBrand(id: number) {
    return org?.brands.find((b) => b.id === id)?.name ?? ''
  }
}
