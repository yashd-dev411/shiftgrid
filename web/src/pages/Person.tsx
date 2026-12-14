import { useMemo, useState } from 'react'
import { Link, useParams } from 'react-router-dom'
import { ArrowLeft, CalendarPlus, Mail, Star } from 'lucide-react'
import { useData } from '../data'
import { api } from '../api'
import { useFmt, useT } from '../i18n'
import {
  Avatar,
  Badge,
  Button,
  Card,
  Empty,
  Field,
  Modal,
  Select,
  Input,
  Textarea,
  useAction,
} from '../ui'
import { entriesByEmployee, monthDays, weekdayOf } from '../lib'
import type { DayStatus, LeaveKind } from '../types'

export default function PersonPage() {
  const { id } = useParams()
  const t = useT()
  const fmt = useFmt()
  const { org, detail, month, today, actor, refresh } = useData()
  const { busy, run } = useAction()
  const [leaveOpen, setLeaveOpen] = useState(false)
  const [kind, setKind] = useState<LeaveKind>('planned_leave')
  const [start, setStart] = useState(month.slice(0, 8) + '01')
  const [end, setEnd] = useState(month.slice(0, 8) + '01')
  const [note, setNote] = useState('')

  const employee = org?.employees.find((e) => e.id === Number(id))
  const entries = useMemo(() => entriesByEmployee(detail).get(Number(id)) ?? new Map(), [detail, id])
  const days = useMemo(() => monthDays(month || `${today.slice(0, 7)}-01`), [month, today])

  const summary = useMemo(() => {
    const counts: Record<string, number> = {}
    for (const entry of entries.values()) counts[entry.status] = (counts[entry.status] ?? 0) + 1
    return counts
  }, [entries])

  const sheet = useMemo(
    () => (org?.leaves ?? []).filter((l) => l.employeeId === Number(id)).sort((a, b) => b.startDate.localeCompare(a.startDate)),
    [org, id],
  )

  if (!employee) {
    return (
      <div className="page">
        <Empty title={t('common.empty')} body={t('team.noAssignments')} />
      </div>
    )
  }

  const pod = org?.pods.find((p) => p.id === employee.podId)
  const lead = pod?.leadId ? org?.employees.find((e) => e.id === pod.leadId) : undefined
  const brands = (org?.assignments ?? [])
    .filter((a) => a.employeeId === employee.id)
    .map((a) => ({ assignment: a, brand: org?.brands.find((b) => b.id === a.brandId) }))
  const upcoming = sheet.filter((l) => l.status === 'approved' && l.endDate >= today)

  const offOnPreferred =
    employee.preferredOffDay == null
      ? null
      : [...entries.values()].filter((e) => e.status === 'weekly_off').length
        ? [...entries.values()].filter(
            (e) => e.status === 'weekly_off' && weekdayOf(e.date) === employee.preferredOffDay,
          ).length / [...entries.values()].filter((e) => e.status === 'weekly_off').length
        : null

  const saveLeave = () =>
    run(async () => {
      await api.createLeave({
        employeeId: employee.id,
        startDate: start,
        endDate: end,
        kind,
        note,
        status: actor?.role === 'manager' ? 'approved' : 'pending',
      })
      await refresh()
      setLeaveOpen(false)
      setNote('')
    }, t('toast.leaveAdded'))

  const calendarOffset = weekdayOf(days[0])

  return (
    <div className="page">
      <header className="page__head">
        <div>
          <Link to="/people" className="kicker" style={{ textDecoration: 'none' }}>
            <ArrowLeft size={12} /> {t('person.backToTeam')}
          </Link>
          <h1 className="page__title" style={{ display: 'flex', alignItems: 'center', gap: 'var(--s4)' }}>
            <Avatar name={employee.name} hue={employee.hue} size="lg" />
            {employee.name}
          </h1>
          <div className="row" style={{ marginTop: 'var(--s2)' }}>
            <Badge tone={employee.role === 'manager' ? 'accent' : employee.role === 'pod_lead' ? 'info' : 'ghost'}>
              {t(`role.${employee.role}`)}
            </Badge>
            <Badge tone="ghost">{pod?.name}</Badge>
            <Badge tone="ghost">{t(`shift.${employee.shift}`)}</Badge>
            {!employee.active && <Badge tone="warn">{t('team.inactive')}</Badge>}
            {brands.length === 0 && <Badge tone="violet">{t('status.bench')}</Badge>}
          </div>
        </div>
        <div className="page__actions">
          <Button variant="primary" icon={<CalendarPlus size={15} />} onClick={() => setLeaveOpen(true)}>
            {t('actions.addLeave')}
          </Button>
        </div>
      </header>

      <div className="statgrid">
        <div className="stat">
          <div className="stat__label">{t('person.shifts')}</div>
          <div className="stat__value">{fmt.num(summary.working ?? 0)}</div>
          <div className="stat__foot">{fmt.month(month)}</div>
        </div>
        <div className="stat">
          <div className="stat__label">{t('person.offDays')}</div>
          <div className="stat__value">{fmt.num(summary.weekly_off ?? 0)}</div>
          <div className="stat__foot">
            {employee.weeklyOffDays.map((d) => t(`weekday.short.${d}`)).join(' · ')}
          </div>
        </div>
        <div className="stat">
          <div className="stat__label">{t('person.leaveDays')}</div>
          <div className="stat__value">{fmt.num((summary.leave ?? 0) + (summary.unavailable ?? 0))}</div>
          <div className="stat__foot">
            {t('person.compOffs')}: {fmt.num(summary.comp_off ?? 0)}
          </div>
        </div>
        <div className="stat">
          <div className="stat__label">{t('person.honored')}</div>
          <div className="stat__value">
            {offOnPreferred == null ? '—' : fmt.pct(offOnPreferred * 100)}
          </div>
          <div className="stat__foot">
            <Star size={11} /> {employee.preferredOffDay != null ? t(`weekday.${employee.preferredOffDay}`) : '—'}
          </div>
        </div>
      </div>

      <div className="grid">
        <div className="col-8">
          <Card title={t('person.calendar')} hint={fmt.month(month)}>
            <div className="cal" role="grid">
              {[0, 1, 2, 3, 4, 5, 6].map((d) => (
                <div key={d} className="cal__dow" role="columnheader">
                  {t(`weekday.short.${d}`)}
                </div>
              ))}
              {Array.from({ length: calendarOffset }, (_, i) => (
                <div key={`blank-${i}`} className="cal__cell is-blank" />
              ))}
              {days.map((d) => {
                const entry = entries.get(d)
                const status = (entry?.status ?? '') as DayStatus | ''
                const brand = entry?.brandId ? org?.brands.find((b) => b.id === entry.brandId) : undefined
                return (
                  <div
                    key={d}
                    role="gridcell"
                    className={`cal__cell${d === today ? ' is-today' : ''}`}
                    data-status={status || undefined}
                    title={`${fmt.dateLong(d)}${brand ? ` · ${brand.name}` : ''}`}
                  >
                    <b>{Number(d.slice(8))}</b>
                    {status && (
                      <span style={{ lineHeight: 1.15 }}>
                        {status === 'working' ? brand?.code ?? t('person.worked') : t(`status.${status}`)}
                      </span>
                    )}
                  </div>
                )
              })}
            </div>
            <div className="legend" style={{ marginTop: 'var(--s4)' }}>
              <span className="legend__item">
                <span className="swatch" data-tone="working" /> {t('status.working')}
              </span>
              <span className="legend__item">
                <span className="swatch" data-tone="off" /> {t('status.weekly_off')}
              </span>
              <span className="legend__item">
                <span className="swatch" data-tone="holiday" /> {t('status.holiday')}
              </span>
              <span className="legend__item">
                <span className="swatch" data-tone="leave" /> {t('status.leave')}
              </span>
              <span className="legend__item">
                <span className="swatch" data-tone="comp" /> {t('status.comp_off')}
              </span>
            </div>
          </Card>
        </div>

        <div className="col-4 stack">
          <Card title={t('person.contacts')}>
            <div className="stack" style={{ gap: 'var(--s3)' }}>
              <div className="row">
                <Mail size={14} className="muted" />
                <a href={`mailto:${employee.email}`}>{employee.email}</a>
              </div>
              <div className="spread">
                <span className="muted">{t('team.joined')}</span>
                <span className="mono">{fmt.date(employee.joinedOn)}</span>
              </div>
              <div className="spread">
                <span className="muted">{t('pods.lead')}</span>
                <span>{lead ? <Link to={`/person/${lead.id}`}>{lead.name}</Link> : '—'}</span>
              </div>
              <div className="spread">
                <span className="muted">{t('team.preferredOff')}</span>
                <span>
                  {employee.preferredOffDay != null ? t(`weekday.${employee.preferredOffDay}`) : '—'}
                </span>
              </div>
            </div>
          </Card>

          <Card title={t('person.assignments')} flush>
            {brands.length === 0 ? (
              <div className="card__body muted">{t('team.noAssignments')}</div>
            ) : (
              <div style={{ padding: 'var(--s2) var(--s4)' }}>
                {brands.map(({ assignment, brand }) => (
                  <div key={assignment.id} className="event" style={{ alignItems: 'center' }}>
                    <span className="dot" style={{ background: brand?.color }} />
                    <div className="event__body" style={{ flex: 1 }}>
                      <b>{brand?.name}</b>
                      <div className="muted" style={{ fontSize: 11 }}>
                        {assignment.processId
                          ? org?.processes.find((p) => p.id === assignment.processId)?.name
                          : t('team.wholeBrand')}
                      </div>
                    </div>
                    {assignment.isPrimary && <Badge tone="ok">{t('brands.owner')}</Badge>}
                  </div>
                ))}
              </div>
            )}
          </Card>

          <Card title={t('person.upcoming')} flush>
            {upcoming.length === 0 ? (
              <div className="card__body muted">{t('person.none')}</div>
            ) : (
              <div style={{ padding: 'var(--s2) var(--s4)' }}>
                {upcoming.map((l) => (
                  <div key={l.id} className="event">
                    <span className="event__time">
                      {fmt.date(l.startDate)}
                      {l.endDate !== l.startDate ? ` – ${fmt.date(l.endDate)}` : ''}
                    </span>
                    <div className="event__body">
                      {t(`leave.${l.kind}`)}
                      {l.note && <div className="muted">{l.note}</div>}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </Card>
        </div>
      </div>

      <Card title={t('person.leaveHistory')} flush>
        {sheet.length === 0 ? (
          <div className="card__body muted">{t('person.none')}</div>
        ) : (
          <table className="table">
            <thead>
              <tr>
                <th>{t('setup.kind')}</th>
                <th>{t('setup.start')}</th>
                <th>{t('setup.end')}</th>
                <th>{t('common.status')}</th>
                <th>{t('common.notes')}</th>
              </tr>
            </thead>
            <tbody>
              {sheet.map((l) => (
                <tr key={l.id}>
                  <td>{t(`leave.${l.kind}`)}</td>
                  <td className="mono">{fmt.date(l.startDate)}</td>
                  <td className="mono">{fmt.date(l.endDate)}</td>
                  <td>
                    <Badge
                      tone={
                        l.status === 'approved' ? 'ok' : l.status === 'pending' ? 'warn' : 'danger'
                      }
                    >
                      {t(`leave.status.${l.status}`)}
                    </Badge>
                  </td>
                  <td className="muted">{l.note || '—'}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Card>

      <Modal
        open={leaveOpen}
        title={t('actions.addLeave')}
        subtitle={employee.name}
        onClose={() => setLeaveOpen(false)}
        footer={
          <>
            <Button variant="ghost" onClick={() => setLeaveOpen(false)}>
              {t('actions.cancel')}
            </Button>
            <Button variant="primary" loading={busy} onClick={saveLeave}>
              {t('actions.save')}
            </Button>
          </>
        }
      >
        <div className="formgrid">
          <Field label={t('setup.kind')}>
            <Select value={kind} onChange={(e) => setKind(e.target.value as LeaveKind)}>
              {(['planned_leave', 'comp_off', 'sick_leave', 'unavailable'] as LeaveKind[]).map((k) => (
                <option key={k} value={k}>
                  {t(`leave.${k}`)}
                </option>
              ))}
            </Select>
          </Field>
          <Field label={t('setup.scope')}>
            <Input
              value={actor?.role === 'manager' ? t('leave.status.approved') : t('leave.status.pending')}
              readOnly
            />
          </Field>
          <Field label={t('setup.start')}>
            <Input type="date" value={start} onChange={(e) => setStart(e.target.value)} />
          </Field>
          <Field label={t('setup.end')}>
            <Input type="date" value={end} onChange={(e) => setEnd(e.target.value)} />
          </Field>
          <Field label={t('common.notes')} className="col-span-2">
            <Textarea value={note} onChange={(e) => setNote(e.target.value)} />
          </Field>
        </div>
      </Modal>
    </div>
  )
}
