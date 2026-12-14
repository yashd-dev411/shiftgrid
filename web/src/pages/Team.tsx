import { useMemo, useState } from 'react'
import { Link, useSearchParams } from 'react-router-dom'
import { Pencil, Plus, Search, Trash2, UserRound } from 'lucide-react'
import { useData } from '../data'
import { api } from '../api'
import { useFmt, useT } from '../i18n'
import {
  Avatar,
  Badge,
  Button,
  Card,
  Drawer,
  Field,
  IconButton,
  Input,
  Select,
  useAction,
} from '../ui'
import { useMaps } from '../lib'
import type { Employee, Role } from '../types'

const ROLE_OPTIONS: Role[] = ['agent', 'pod_lead', 'manager']
const SHIFTS = ['morning', 'general', 'evening'] as const

interface Draft {
  id?: number
  name: string
  email: string
  podId: number
  role: Role
  shift: 'morning' | 'general' | 'evening'
  off1: number
  off2: number | ''
  preferredOffDay: number | ''
  joinedOn: string
  active: boolean
}

const EMPTY: Draft = {
  name: '',
  email: '',
  podId: 0,
  role: 'agent',
  shift: 'general',
  off1: 5,
  off2: 6,
  preferredOffDay: 6,
  joinedOn: new Date().toISOString().slice(0, 10),
  active: true,
}

export default function TeamPage() {
  const t = useT()
  const fmt = useFmt()
  const { org, detail, month, refresh } = useData()
  const maps = useMaps()
  const { busy, run } = useAction()
  const [params, setParams] = useSearchParams()
  const [search, setSearch] = useState('')
  const [draft, setDraft] = useState<Draft | null>(null)
  const [newBrand, setNewBrand] = useState<number | ''>('')
  const [newProcess, setNewProcess] = useState<number | ''>('')
  const [isPrimary, setIsPrimary] = useState(false)

  const podFilter = params.get('pod') ?? 'all'

  const rows = useMemo(() => {
    if (!org) return []
    return org.employees
      .filter((e) => (podFilter === 'all' ? true : e.podId === Number(podFilter)))
      .filter((e) =>
        search
          ? `${e.name} ${e.email}`.toLowerCase().includes(search.toLowerCase()) ||
            maps.employeeBrands(e.id).some((b) => b.name.toLowerCase().includes(search.toLowerCase()))
          : true,
      )
      .sort((a, b) => {
        const rank = (r: Role) => (r === 'manager' ? 0 : r === 'pod_lead' ? 1 : 2)
        return rank(a.role) - rank(b.role) || a.name.localeCompare(b.name)
      })
  }, [org, podFilter, search, maps])

  const monthStart = month.slice(0, 8) + '01'
  const monthEnd = month.slice(0, 8) + '31'

  const openNew = () => {
    setDraft({ ...EMPTY, podId: org?.pods[0]?.id ?? 0 })
    setNewBrand('')
    setNewProcess('')
    setIsPrimary(false)
  }

  const openEdit = (employee: Employee) => {
    setDraft({
      id: employee.id,
      name: employee.name,
      email: employee.email,
      podId: employee.podId,
      role: employee.role,
      shift: employee.shift,
      off1: employee.weeklyOffDays[0] ?? 5,
      off2: employee.weeklyOffDays[1] ?? '',
      preferredOffDay: employee.preferredOffDay ?? '',
      joinedOn: employee.joinedOn,
      active: employee.active,
    })
    setNewBrand('')
    setNewProcess('')
    setIsPrimary(false)
  }

  const save = () =>
    run(async () => {
      if (!draft) return
      const weeklyOffDays = [draft.off1, draft.off2].filter((d): d is number => d !== '' && d >= 0)
      const body = {
        name: draft.name.trim(),
        email: draft.email.trim(),
        podId: draft.podId,
        role: draft.role,
        shift: draft.shift,
        weeklyOffDays,
        preferredOffDay: draft.preferredOffDay === '' ? null : draft.preferredOffDay,
        joinedOn: draft.joinedOn,
        active: draft.active,
      }
      if (draft.id) await api.updateEmployee(draft.id, body)
      else await api.createEmployee(body)
      await refresh()
      setDraft(null)
    }, t('toast.saved'))

  const employeeAssignments = draft?.id
    ? (org?.assignments ?? []).filter((a) => a.employeeId === draft.id)
    : []

  const addAssignment = () =>
    run(async () => {
      if (!draft?.id || !newBrand) return
      await api.createAssignment({
        employeeId: draft.id,
        brandId: Number(newBrand),
        processId: newProcess ? Number(newProcess) : null,
        isPrimary: isPrimary && employeeAssignments.length === 0,
      })
      await refresh()
      setNewBrand('')
      setNewProcess('')
    }, t('team.assignmentAdded'))

  const removeAssignment = (id: number) =>
    run(async () => {
      await api.removeAssignment(id)
      await refresh()
    }, t('toast.deleted'))

  const draftBrands = (org?.brands ?? []).filter((b) => b.podId === draft?.podId)
  const draftProcesses = newBrand
    ? (org?.processes ?? []).filter((p) => p.brandId === Number(newBrand))
    : []

  return (
    <div className="page">
      <header className="page__head">
        <div>
          <div className="kicker">{t('team.kicker')}</div>
          <h1 className="page__title">{t('team.title')}</h1>
          <p className="page__sub">{t('team.subtitle')}</p>
        </div>
        <div className="page__actions">
          <Button variant="primary" icon={<Plus size={15} />} onClick={openNew}>
            {t('team.addEmployee')}
          </Button>
        </div>
      </header>

      <Card flush>
        <div className="rostertools">
          <div style={{ position: 'relative', flex: '1 1 220px', maxWidth: 340 }}>
            <Search
              size={14}
              aria-hidden
              style={{ position: 'absolute', insetInlineStart: 10, top: 11, color: 'var(--muted)' }}
            />
            <Input
              aria-label={t('team.search')}
              placeholder={t('team.search')}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              style={{ paddingInlineStart: 30 }}
            />
          </div>
          <Select
            aria-label={t('team.pod')}
            className="select--inline"
            value={podFilter}
            onChange={(e) => {
              const v = e.target.value
              if (v === 'all') setParams({})
              else setParams({ pod: v })
            }}
          >
            <option value="all">{t('roster.filterAll')}</option>
            {org?.pods.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </Select>
          <span className="muted" style={{ marginInlineStart: 'auto' }}>
            {t('roster.show', { count: rows.length })}
          </span>
        </div>

        <div className="table-wrap" style={{ maxHeight: 640 }}>
          <table className="table" style={{ minWidth: 860 }}>
            <thead>
              <tr>
                <th>{t('team.name')}</th>
                <th>{t('team.role')}</th>
                <th>{t('team.pod')}</th>
                <th>{t('team.shift')}</th>
                <th>{t('team.offDays')}</th>
                <th>{t('team.brands')}</th>
                <th>{t('team.leave')}</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {rows.map((e) => {
                const pod = maps.podById.get(e.podId)
                const brands = maps.employeeBrands(e.id)
                const leave = (org?.leaves ?? []).filter(
                  (l) => l.employeeId === e.id && l.endDate >= monthStart && l.startDate <= monthEnd,
                )
                const approved = leave.filter((l) => l.status === 'approved')
                const pending = leave.filter((l) => l.status === 'pending')
                return (
                  <tr key={e.id}>
                    <td>
                      <div className="cell-person">
                        <Avatar name={e.name} hue={e.hue} />
                        <div>
                          <Link to={`/person/${e.id}`}>{e.name}</Link>
                          <small>{e.email}</small>
                        </div>
                      </div>
                    </td>
                    <td>
                      <Badge tone={e.role === 'manager' ? 'accent' : e.role === 'pod_lead' ? 'info' : 'ghost'}>
                        {t(`role.${e.role}`)}
                      </Badge>
                    </td>
                    <td className="muted">{pod?.name}</td>
                    <td className="mono" style={{ fontSize: 11 }}>
                      {t(`shift.${e.shift}`)}
                    </td>
                    <td>
                      <div className="row" style={{ gap: 3 }}>
                        {e.weeklyOffDays.map((d) => (
                          <span key={d} className="chip" style={{ fontSize: 10 }}>
                            {t(`weekday.short.${d}`)}
                          </span>
                        ))}
                        {e.preferredOffDay != null && (
                          <span className="muted" style={{ fontSize: 10 }} title={t('team.preferredOff')}>
                            ★ {t(`weekday.short.${e.preferredOffDay}`)}
                          </span>
                        )}
                      </div>
                    </td>
                    <td>
                      <div className="row" style={{ gap: 3 }}>
                        {brands.slice(0, 3).map((b) => (
                          <span key={b.id} className="chip chip--brand" style={{ ['--brand' as string]: b.color }}>
                            {b.code}
                          </span>
                        ))}
                        {brands.length > 3 && <span className="chip">+{brands.length - 3}</span>}
                        {brands.length === 0 && (
                          <span className="badge badge--ghost">{t('status.bench')}</span>
                        )}
                      </div>
                    </td>
                    <td>
                      <div className="row" style={{ gap: 3 }}>
                        {approved.length > 0 && (
                          <Badge tone="info">
                            {t('team.onLeave')} · {fmt.num(approved.length)}
                          </Badge>
                        )}
                        {pending.length > 0 && <Badge tone="warn">{t('team.leavePending')}</Badge>}
                        {leave.length === 0 && <span className="muted">—</span>}
                      </div>
                    </td>
                    <td className="right">
                      <div className="row" style={{ justifyContent: 'flex-end', gap: 2 }}>
                        <Link to={`/person/${e.id}`} className="iconbtn" aria-label={t('team.viewProfile')}>
                          <UserRound size={15} />
                        </Link>
                        <IconButton label={t('actions.edit')} onClick={() => openEdit(e)}>
                          <Pencil size={15} />
                        </IconButton>
                      </div>
                    </td>
                  </tr>
                )
              })}
            </tbody>
          </table>
        </div>
      </Card>

      <Drawer
        open={Boolean(draft)}
        title={draft?.id ? t('team.editEmployee') : t('team.addEmployee')}
        subtitle={draft?.name || undefined}
        onClose={() => setDraft(null)}
        footer={
          <>
            <Button variant="ghost" onClick={() => setDraft(null)}>
              {t('actions.cancel')}
            </Button>
            <Button variant="primary" loading={busy} onClick={save}>
              {t('actions.save')}
            </Button>
          </>
        }
      >
        {draft && (
          <>
            <div className="formgrid">
              <Field label={t('common.name')} className="col-span-2">
                <Input
                  value={draft.name}
                  onChange={(e) => setDraft({ ...draft, name: e.target.value })}
                  required
                />
              </Field>
              <Field label={t('team.email')} className="col-span-2">
                <Input
                  type="email"
                  value={draft.email}
                  onChange={(e) => setDraft({ ...draft, email: e.target.value })}
                />
              </Field>
              <Field label={t('team.pod')}>
                <Select
                  value={draft.podId}
                  onChange={(e) => setDraft({ ...draft, podId: Number(e.target.value) })}
                >
                  {org?.pods.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label={t('team.role')}>
                <Select
                  value={draft.role}
                  onChange={(e) => setDraft({ ...draft, role: e.target.value as Role })}
                >
                  {ROLE_OPTIONS.map((r) => (
                    <option key={r} value={r}>
                      {t(`role.${r}`)}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label={t('team.shift')}>
                <Select
                  value={draft.shift}
                  onChange={(e) =>
                    setDraft({ ...draft, shift: e.target.value as Draft['shift'] })
                  }
                >
                  {SHIFTS.map((s) => (
                    <option key={s} value={s}>
                      {t(`shift.${s}`)}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label={t('team.joined')}>
                <Input
                  type="date"
                  value={draft.joinedOn}
                  onChange={(e) => setDraft({ ...draft, joinedOn: e.target.value })}
                />
              </Field>
              <Field label={t('team.weeklyOff')}>
                <div className="row" style={{ flexWrap: 'nowrap' }}>
                  <Select
                    value={draft.off1}
                    onChange={(e) => setDraft({ ...draft, off1: Number(e.target.value) })}
                  >
                    {[0, 1, 2, 3, 4, 5, 6].map((d) => (
                      <option key={d} value={d}>
                        {t(`weekday.${d}`)}
                      </option>
                    ))}
                  </Select>
                  <Select
                    value={draft.off2}
                    onChange={(e) =>
                      setDraft({ ...draft, off2: e.target.value === '' ? '' : Number(e.target.value) })
                    }
                  >
                    <option value="">—</option>
                    {[0, 1, 2, 3, 4, 5, 6].map((d) => (
                      <option key={d} value={d}>
                        {t(`weekday.${d}`)}
                      </option>
                    ))}
                  </Select>
                </div>
              </Field>
              <Field label={t('team.preferredOff')}>
                <Select
                  value={draft.preferredOffDay}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      preferredOffDay: e.target.value === '' ? '' : Number(e.target.value),
                    })
                  }
                >
                  <option value="">—</option>
                  {[0, 1, 2, 3, 4, 5, 6].map((d) => (
                    <option key={d} value={d}>
                      {t(`weekday.${d}`)}
                    </option>
                  ))}
                </Select>
              </Field>
              <label className="checkline col-span-2">
                <input
                  type="checkbox"
                  checked={draft.active}
                  onChange={(e) => setDraft({ ...draft, active: e.target.checked })}
                />
                {t('team.active')}
              </label>
            </div>

            {draft.id && (
              <>
                <div className="divider" />
                <div className="spread">
                  <div className="card__title">{t('team.assignments')}</div>
                  <Badge tone="ghost">{fmt.num(employeeAssignments.length)}</Badge>
                </div>
                <div className="stack" style={{ gap: 'var(--s2)' }}>
                  {employeeAssignments.length === 0 && (
                    <span className="muted" style={{ fontSize: 12 }}>
                      {t('team.noAssignments')}
                    </span>
                  )}
                  {employeeAssignments.map((a) => (
                    <div key={a.id} className="spread" style={{ gap: 8 }}>
                      <span className="row" style={{ gap: 6 }}>
                        <span
                          className="dot"
                          style={{ background: maps.brandById.get(a.brandId)?.color }}
                        />
                        {maps.brandLabel(a.brandId)}
                        <span className="muted" style={{ fontSize: 11 }}>
                          {a.processId ? maps.processLabel(a.processId) : t('team.wholeBrand')}
                        </span>
                        {a.isPrimary && <Badge tone="ok">{t('brands.owner')}</Badge>}
                      </span>
                      <IconButton label={t('actions.remove')} onClick={() => removeAssignment(a.id)}>
                        <Trash2 size={14} />
                      </IconButton>
                    </div>
                  ))}
                </div>
                <div className="row" style={{ alignItems: 'flex-end', gap: 8 }}>
                  <Field label={t('team.selectBrand')} className="field">
                    <Select
                      value={newBrand}
                      onChange={(e) => {
                        setNewBrand(e.target.value ? Number(e.target.value) : '')
                        setNewProcess('')
                      }}
                    >
                      <option value="">—</option>
                      {draftBrands.map((b) => (
                        <option key={b.id} value={b.id}>
                          {b.name}
                        </option>
                      ))}
                    </Select>
                  </Field>
                  <Field label={t('team.selectProcess')}>
                    <Select
                      value={newProcess}
                      onChange={(e) => setNewProcess(e.target.value ? Number(e.target.value) : '')}
                      disabled={!newBrand}
                    >
                      <option value="">{t('team.wholeBrand')}</option>
                      {draftProcesses.map((p) => (
                        <option key={p.id} value={p.id}>
                          {p.name}
                        </option>
                      ))}
                    </Select>
                  </Field>
                  <Button variant="quiet" onClick={addAssignment} disabled={!newBrand} loading={busy}>
                    <Plus size={14} />
                    {t('actions.add')}
                  </Button>
                </div>
                <label className="checkline">
                  <input
                    type="checkbox"
                    checked={isPrimary}
                    onChange={(e) => setIsPrimary(e.target.checked)}
                  />
                  {t('team.primaryOwner')}
                </label>
              </>
            )}
          </>
        )}
      </Drawer>

      {detail && (
        <p className="muted" style={{ fontSize: 12 }}>
          {t('brands.coverageLine', {
            filled: detail.metrics.filledShifts,
            required: detail.metrics.requiredShifts,
          })}
        </p>
      )}
    </div>
  )
}
