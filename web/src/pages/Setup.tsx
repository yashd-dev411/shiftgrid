import { useMemo, useState } from 'react'
import { Check, Pencil, Plus, Trash2, X } from 'lucide-react'
import { useData } from '../data'
import { api } from '../api'
import { useFmt, useT } from '../i18n'
import {
  Badge,
  Button,
  Card,
  Drawer,
  Empty,
  Field,
  IconButton,
  Input,
  Select,
  Tabs,
  Textarea,
  useAction,
} from '../ui'
import { useMaps } from '../lib'
import type { Brand, Calendar, Holiday, Leave, Pod, Process } from '../types'

type TabId = 'brands' | 'processes' | 'overrides' | 'holidays' | 'leave' | 'pods'

const CALENDARS: Calendar[] = ['all_days', 'except_holidays', 'weekdays', 'business_days']
const SHIFTS = ['morning', 'general', 'evening'] as const

export default function SetupPage() {
  const t = useT()
  const { org } = useData()
  const [tab, setTab] = useState<TabId>('brands')

  return (
    <div className="page">
      <header className="page__head">
        <div>
          <div className="kicker">{t('setup.kicker')}</div>
          <h1 className="page__title">{t('setup.title')}</h1>
          <p className="page__sub">{t('setup.subtitle')}</p>
        </div>
      </header>

      <Tabs
        active={tab}
        onChange={(id) => setTab(id as TabId)}
        tabs={[
          { id: 'brands', label: t('setup.tab.brands'), count: org?.brands.length },
          { id: 'processes', label: t('setup.tab.processes'), count: org?.processes.length },
          { id: 'overrides', label: t('setup.tab.overrides') },
          { id: 'holidays', label: t('setup.tab.holidays'), count: org?.holidays.length },
          {
            id: 'leave',
            label: t('setup.tab.leave'),
            count: org?.leaves.filter((l) => l.status === 'pending').length,
          },
          { id: 'pods', label: t('setup.tab.pods'), count: org?.pods.length },
        ]}
      />

      {tab === 'brands' && <BrandsTab />}
      {tab === 'processes' && <ProcessesTab />}
      {tab === 'overrides' && <OverridesTab />}
      {tab === 'holidays' && <HolidaysTab />}
      {tab === 'leave' && <LeaveTab />}
      {tab === 'pods' && <PodsTab />}

      {org && (
        <Card title={t('setup.rules')}>
          <p className="muted" style={{ fontSize: 13 }}>
            {t('setup.rulesLine', {
              max: org.rules.maxConsecutiveDays,
              rest: org.rules.minRestDaysPerWeek,
              moves: org.rules.maxOffMovesPerMonth,
            })}
          </p>
        </Card>
      )}
    </div>
  )
}

/* ---------------------------------------------------------------- brands */

const emptyBrand = (podId: number) => ({
  name: '',
  code: '',
  podId,
  color: '#c2410c',
  calendar: 'all_days' as Calendar,
})

function BrandsTab() {
  const t = useT()
  const { org, refresh } = useData()
  const maps = useMaps()
  const { busy, run } = useAction()
  const [draft, setDraft] = useState<(ReturnType<typeof emptyBrand> & { id?: number }) | null>(null)

  const save = () =>
    run(async () => {
      if (!draft) return
      const body = {
        name: draft.name,
        code: draft.code,
        podId: draft.podId,
        color: draft.color,
        calendar: draft.calendar,
      }
      if (draft.id) await api.updateBrand(draft.id, body)
      else await api.createBrand(body)
      await refresh()
      setDraft(null)
    }, t('setup.saved'))

  const remove = (brand: Brand) =>
    run(async () => {
      if (!window.confirm(t('setup.deleteBrandConfirm'))) return
      await api.removeBrand(brand.id)
      await refresh()
    }, t('toast.deleted'))

  return (
    <>
      <Card
        title={t('setup.tab.brands')}
        actions={
          <Button
            variant="primary"
            size="sm"
            icon={<Plus size={14} />}
            onClick={() => setDraft(emptyBrand(org?.pods[0]?.id ?? 0))}
          >
            {t('setup.addBrand')}
          </Button>
        }
        flush
      >
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t('common.name')}</th>
                <th>{t('setup.podScope')}</th>
                <th>{t('brands.calendar')}</th>
                <th className="num">{t('common.processes')}</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {org?.brands.map((b) => (
                <tr key={b.id}>
                  <td>
                    <span className="row" style={{ gap: 6 }}>
                      <span className="dot" style={{ background: b.color }} />
                      <b>{b.name}</b>
                      <span className="badge badge--ghost mono" style={{ fontSize: 9 }}>
                        {b.code}
                      </span>
                    </span>
                  </td>
                  <td className="muted">{maps.podById.get(b.podId)?.name}</td>
                  <td className="muted">{t(`calendar.${b.calendar}`)}</td>
                  <td className="num">{maps.brandProcesses(b.id).length}</td>
                  <td className="right">
                    <div className="row" style={{ justifyContent: 'flex-end' }}>
                      <IconButton
                        label={t('actions.edit')}
                        onClick={() => setDraft({ ...b, calendar: b.calendar })}
                      >
                        <Pencil size={14} />
                      </IconButton>
                      <IconButton label={t('actions.delete')} onClick={() => remove(b)}>
                        <Trash2 size={14} />
                      </IconButton>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Card>

      <Drawer
        open={Boolean(draft)}
        title={draft?.id ? t('actions.edit') : t('setup.addBrand')}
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
          <div className="formgrid">
            <Field label={t('setup.name')} className="col-span-2">
              <Input value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} />
            </Field>
            <Field label={t('setup.code')}>
              <Input
                value={draft.code}
                maxLength={6}
                onChange={(e) => setDraft({ ...draft, code: e.target.value.toUpperCase() })}
              />
            </Field>
            <Field label={t('setup.color')}>
              <Input
                type="color"
                value={draft.color}
                onChange={(e) => setDraft({ ...draft, color: e.target.value })}
                style={{ padding: 4 }}
              />
            </Field>
            <Field label={t('setup.podScope')}>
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
            <Field label={t('brands.calendar')}>
              <Select
                value={draft.calendar}
                onChange={(e) => setDraft({ ...draft, calendar: e.target.value as Calendar })}
              >
                {CALENDARS.map((c) => (
                  <option key={c} value={c}>
                    {t(`calendar.${c}`)}
                  </option>
                ))}
              </Select>
            </Field>
          </div>
        )}
      </Drawer>
    </>
  )
}

/* ------------------------------------------------------------- processes */

const emptyProcess = (brandId: number) => ({
  brandId,
  name: '',
  code: '',
  calendar: '' as Calendar | '',
  shift: null as Process['shift'],
  minWeekday: 1,
  minWeekend: 1,
  minHoliday: 0,
})

function ProcessesTab() {
  const t = useT()
  const { org, refresh } = useData()
  const maps = useMaps()
  const { busy, run } = useAction()
  const [draft, setDraft] = useState<(ReturnType<typeof emptyProcess> & { id?: number }) | null>(null)

  const save = () =>
    run(async () => {
      if (!draft) return
      const body: Partial<Process> = {
        brandId: draft.brandId,
        name: draft.name,
        code: draft.code,
        calendar: draft.calendar === '' ? null : draft.calendar,
        shift: draft.shift,
        minWeekday: draft.minWeekday,
        minWeekend: draft.minWeekend,
        minHoliday: draft.minHoliday,
      }
      if (draft.id) await api.updateProcess(draft.id, body)
      else await api.createProcess(body)
      await refresh()
      setDraft(null)
    }, t('setup.saved'))

  const remove = (p: Process) =>
    run(async () => {
      if (!window.confirm(t('setup.deleteProcessConfirm'))) return
      await api.removeProcess(p.id)
      await refresh()
    }, t('toast.deleted'))

  return (
    <>
      <Card
        title={t('setup.tab.processes')}
        hint={t('setup.overrideHint')}
        actions={
          <Button
            variant="primary"
            size="sm"
            icon={<Plus size={14} />}
            onClick={() => setDraft(emptyProcess(org?.brands[0]?.id ?? 0))}
          >
            {t('setup.addProcess')}
          </Button>
        }
        flush
      >
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t('brands.process')}</th>
                <th>{t('brandScope')}</th>
                <th>{t('brands.calendar')}</th>
                <th>{t('setup.shiftWindow')}</th>
                <th className="num">{t('brands.minWeekday')}</th>
                <th className="num">{t('brands.minWeekend')}</th>
                <th className="num">{t('brands.minHoliday')}</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {org?.processes.map((p) => (
                <tr key={p.id}>
                  <td>
                    <b>{p.name}</b>{' '}
                    <span className="badge badge--ghost mono" style={{ fontSize: 9 }}>
                      {p.code}
                    </span>
                  </td>
                  <td className="muted">{maps.brandLabel(p.brandId)}</td>
                  <td className="muted">{p.calendar ? t(`calendar.${p.calendar}`) : '—'}</td>
                  <td className="muted">{p.shift ? t(`shift.${p.shift}`) : t('setup.shiftAny')}</td>
                  <td className="num">{p.minWeekday}</td>
                  <td className="num">{p.minWeekend}</td>
                  <td className="num">{p.minHoliday}</td>
                  <td className="right">
                    <div className="row" style={{ justifyContent: 'flex-end' }}>
                      <IconButton label={t('actions.edit')} onClick={() => setDraft({ ...p, calendar: p.calendar ?? '' })}>
                        <Pencil size={14} />
                      </IconButton>
                      <IconButton label={t('actions.delete')} onClick={() => remove(p)}>
                        <Trash2 size={14} />
                      </IconButton>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Card>

      <Drawer
        open={Boolean(draft)}
        title={draft?.id ? t('actions.edit') : t('setup.addProcess')}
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
          <div className="formgrid">
            <Field label={t('setup.name')}>
              <Input value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} />
            </Field>
            <Field label={t('setup.code')}>
              <Input
                value={draft.code}
                maxLength={6}
                onChange={(e) => setDraft({ ...draft, code: e.target.value.toUpperCase() })}
              />
            </Field>
            <Field label={t('brandScope')}>
              <Select
                value={draft.brandId}
                onChange={(e) => setDraft({ ...draft, brandId: Number(e.target.value) })}
              >
                {org?.brands.map((b) => (
                  <option key={b.id} value={b.id}>
                    {b.name}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label={t('brands.calendarOverride')}>
              <Select
                value={draft.calendar}
                onChange={(e) =>
                  setDraft({ ...draft, calendar: e.target.value as Calendar | '' })
                }
              >
                <option value="">—</option>
                {CALENDARS.map((c) => (
                  <option key={c} value={c}>
                    {t(`calendar.${c}`)}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label={t('setup.shiftWindow')}>
              <Select
                value={draft.shift ?? ''}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    shift: (e.target.value || null) as Process['shift'],
                  })
                }
              >
                <option value="">{t('setup.shiftAny')}</option>
                {SHIFTS.map((s) => (
                  <option key={s} value={s}>
                    {t(`shift.${s}`)}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label={t('brands.minWeekday')}>
              <Input
                type="number"
                min={0}
                max={9}
                value={draft.minWeekday}
                onChange={(e) => setDraft({ ...draft, minWeekday: Number(e.target.value) })}
              />
            </Field>
            <Field label={t('brands.minWeekend')}>
              <Input
                type="number"
                min={0}
                max={9}
                value={draft.minWeekend}
                onChange={(e) => setDraft({ ...draft, minWeekend: Number(e.target.value) })}
              />
            </Field>
            <Field label={t('brands.minHoliday')}>
              <Input
                type="number"
                min={0}
                max={9}
                value={draft.minHoliday}
                onChange={(e) => setDraft({ ...draft, minHoliday: Number(e.target.value) })}
              />
            </Field>
          </div>
        )}
      </Drawer>
    </>
  )
}

/* --------------------------------------------------------------- overrides */

function OverridesTab() {
  const t = useT()
  const fmt = useFmt()
  const { org, refresh } = useData()
  const maps = useMaps()
  const { busy, run } = useAction()
  const [draft, setDraft] = useState<{ processId: number; date: string; minStaff: number; reason: string } | null>(
    null,
  )

  const save = () =>
    run(async () => {
      if (!draft) return
      await api.createOverride(draft)
      await refresh()
      setDraft(null)
    }, t('setup.saved'))

  const remove = (id: number) =>
    run(async () => {
      await api.removeOverride(id)
      await refresh()
    }, t('toast.deleted'))

  const rows = useMemo(
    () => [...(org?.overrides ?? [])].sort((a, b) => a.date.localeCompare(b.date)),
    [org],
  )

  return (
    <>
      <Card
        title={t('setup.tab.overrides')}
        hint={t('setup.overrideHint')}
        actions={
          <Button
            variant="primary"
            size="sm"
            icon={<Plus size={14} />}
            onClick={() =>
              setDraft({
                processId: org?.processes[0]?.id ?? 0,
                date: new Date().toISOString().slice(0, 10),
                minStaff: 2,
                reason: '',
              })
            }
          >
            {t('setup.addOverride')}
          </Button>
        }
        flush
      >
        {rows.length === 0 ? (
          <div className="card__body">
            <Empty title={t('brands.noOverrides')} />
          </div>
        ) : (
          <table className="table">
            <thead>
              <tr>
                <th>{t('common.date')}</th>
                <th>{t('setup.process')}</th>
                <th className="num">{t('setup.minStaff')}</th>
                <th>{t('setup.reason')}</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {rows.map((o) => (
                <tr key={o.id}>
                  <td className="mono">{fmt.date(o.date)}</td>
                  <td>
                    {maps.processLabel(o.processId)}{' '}
                    <span className="muted">· {maps.brandLabel(maps.processById.get(o.processId)?.brandId ?? null)}</span>
                  </td>
                  <td className="num">{o.minStaff}</td>
                  <td className="muted">{o.reason}</td>
                  <td className="right">
                    <IconButton label={t('actions.delete')} onClick={() => remove(o.id)}>
                      <Trash2 size={14} />
                    </IconButton>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Card>

      <Drawer
        open={Boolean(draft)}
        title={t('setup.addOverride')}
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
          <div className="formgrid">
            <Field label={t('setup.process')} className="col-span-2">
              <Select
                value={draft.processId}
                onChange={(e) => setDraft({ ...draft, processId: Number(e.target.value) })}
              >
                {org?.processes.map((p) => (
                  <option key={p.id} value={p.id}>
                    {maps.brandLabel(p.brandId)} · {p.name}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label={t('setup.date')}>
              <Input type="date" value={draft.date} onChange={(e) => setDraft({ ...draft, date: e.target.value })} />
            </Field>
            <Field label={t('setup.minStaff')}>
              <Input
                type="number"
                min={0}
                max={9}
                value={draft.minStaff}
                onChange={(e) => setDraft({ ...draft, minStaff: Number(e.target.value) })}
              />
            </Field>
            <Field label={t('setup.reason')} className="col-span-2">
              <Textarea value={draft.reason} onChange={(e) => setDraft({ ...draft, reason: e.target.value })} />
            </Field>
          </div>
        )}
      </Drawer>
    </>
  )
}

/* --------------------------------------------------------------- holidays */

function HolidaysTab() {
  const t = useT()
  const fmt = useFmt()
  const { org, refresh } = useData()
  const maps = useMaps()
  const { busy, run } = useAction()
  const [draft, setDraft] = useState<{ date: string; name: string; scope: Holiday['scope']; scopeId: number | null } | null>(
    null,
  )

  const save = () =>
    run(async () => {
      if (!draft) return
      await api.createHoliday({ ...draft, scopeId: draft.scope === 'company' ? null : draft.scopeId })
      await refresh()
      setDraft(null)
    }, t('setup.saved'))

  const remove = (id: number) =>
    run(async () => {
      await api.removeHoliday(id)
      await refresh()
    }, t('toast.deleted'))

  return (
    <>
      <Card
        title={t('setup.tab.holidays')}
        hint={t('setup.holidayHint')}
        actions={
          <Button
            variant="primary"
            size="sm"
            icon={<Plus size={14} />}
            onClick={() =>
              setDraft({ date: new Date().toISOString().slice(0, 10), name: '', scope: 'company', scopeId: null })
            }
          >
            {t('setup.addHoliday')}
          </Button>
        }
        flush
      >
        <table className="table">
          <thead>
            <tr>
              <th>{t('common.date')}</th>
              <th>{t('common.name')}</th>
              <th>{t('setup.scope')}</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {[...(org?.holidays ?? [])]
              .sort((a, b) => a.date.localeCompare(b.date))
              .map((h) => (
                <tr key={h.id}>
                  <td className="mono">{fmt.date(h.date)}</td>
                  <td>{h.name}</td>
                  <td>
                    <Badge tone={h.scope === 'company' ? 'accent' : h.scope === 'brand' ? 'info' : 'violet'}>
                      {h.scope === 'company'
                        ? t('setup.company')
                        : h.scope === 'brand'
                          ? `${t('setup.brandScope')}: ${maps.brandLabel(h.scopeId)}`
                          : `${t('setup.podScope')}: ${maps.podById.get(h.scopeId ?? 0)?.name ?? '—'}`}
                    </Badge>
                  </td>
                  <td className="right">
                    <IconButton label={t('actions.delete')} onClick={() => remove(h.id)}>
                      <Trash2 size={14} />
                    </IconButton>
                  </td>
                </tr>
              ))}
          </tbody>
        </table>
      </Card>

      <Drawer
        open={Boolean(draft)}
        title={t('setup.addHoliday')}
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
          <div className="formgrid">
            <Field label={t('common.name')} className="col-span-2">
              <Input value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} />
            </Field>
            <Field label={t('setup.date')}>
              <Input type="date" value={draft.date} onChange={(e) => setDraft({ ...draft, date: e.target.value })} />
            </Field>
            <Field label={t('setup.scope')}>
              <Select
                value={draft.scope}
                onChange={(e) => setDraft({ ...draft, scope: e.target.value as Holiday['scope'], scopeId: null })}
              >
                <option value="company">{t('setup.company')}</option>
                <option value="brand">{t('setup.brandScope')}</option>
                <option value="pod">{t('setup.podScope')}</option>
              </Select>
            </Field>
            {draft.scope !== 'company' && (
              <Field label={draft.scope === 'brand' ? t('setup.brandScope') : t('setup.podScope')} className="col-span-2">
                <Select
                  value={draft.scopeId ?? ''}
                  onChange={(e) =>
                    setDraft({ ...draft, scopeId: e.target.value ? Number(e.target.value) : null })
                  }
                >
                  <option value="">—</option>
                  {(draft.scope === 'brand' ? org?.brands : org?.pods)?.map((item) => (
                    <option key={item.id} value={item.id}>
                      {item.name}
                    </option>
                  ))}
                </Select>
              </Field>
            )}
          </div>
        )}
      </Drawer>
    </>
  )
}

/* ------------------------------------------------------------------ leave */

const emptyLeave = () => ({
  employeeId: 0,
  kind: 'planned_leave' as Leave['kind'],
  startDate: new Date().toISOString().slice(0, 10),
  endDate: new Date().toISOString().slice(0, 10),
  status: 'approved' as Leave['status'],
  note: '',
})

function LeaveTab() {
  const t = useT()
  const fmt = useFmt()
  const { org, refresh } = useData()
  const maps = useMaps()
  const { busy, run } = useAction()
  const [draft, setDraft] = useState<(ReturnType<typeof emptyLeave>) | null>(null)

  const rows = useMemo(() => {
    const rank = { pending: 0, approved: 1, rejected: 2 }
    return [...(org?.leaves ?? [])].sort(
      (a, b) => rank[a.status] - rank[b.status] || a.startDate.localeCompare(b.startDate),
    )
  }, [org])

  const save = () =>
    run(async () => {
      if (!draft) return
      await api.createLeave({
        ...draft,
        employeeId: draft.employeeId || (org?.employees[0]?.id ?? 0),
      })
      await refresh()
      setDraft(null)
    }, t('toast.leaveAdded'))

  const decide = (leave: Leave, status: 'approved' | 'rejected') =>
    run(async () => {
      await api.updateLeave(leave.id, { status })
      await refresh()
    }, t('toast.leaveUpdated'))

  const remove = (id: number) =>
    run(async () => {
      if (!window.confirm(t('setup.deleteLeaveConfirm'))) return
      await api.removeLeave(id)
      await refresh()
    }, t('toast.deleted'))

  return (
    <>
      <Card
        title={t('setup.leaveQueue')}
        hint={t('setup.leaveApproved')}
        actions={
          <Button
            variant="primary"
            size="sm"
            icon={<Plus size={14} />}
            onClick={() => setDraft({ ...emptyLeave(), employeeId: org?.employees[0]?.id ?? 0 })}
          >
            {t('setup.addLeave')}
          </Button>
        }
        flush
      >
        {rows.length === 0 ? (
          <div className="card__body">
            <Empty title={t('setup.noLeave')} />
          </div>
        ) : (
          <table className="table">
            <thead>
              <tr>
                <th>{t('setup.employee')}</th>
                <th>{t('setup.kind')}</th>
                <th>{t('setup.start')}</th>
                <th>{t('setup.end')}</th>
                <th>{t('common.status')}</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {rows.map((l) => (
                <tr key={l.id}>
                  <td>
                    <div className="cell-person">
                      <span className="avatar avatar--sm" style={{ ['--hue' as string]: maps.empById.get(l.employeeId)?.hue }}>
                        {maps.employeeLabel(l.employeeId).split(' ').map((p) => p[0]).slice(0, 2).join('')}
                      </span>
                      <div>
                        {maps.employeeLabel(l.employeeId)}
                        {l.note && <small>{l.note}</small>}
                      </div>
                    </div>
                  </td>
                  <td>{t(`leave.${l.kind}`)}</td>
                  <td className="mono">{fmt.date(l.startDate)}</td>
                  <td className="mono">{fmt.date(l.endDate)}</td>
                  <td>
                    <Badge
                      tone={l.status === 'approved' ? 'ok' : l.status === 'pending' ? 'warn' : 'danger'}
                    >
                      {t(`leave.status.${l.status}`)}
                    </Badge>
                  </td>
                  <td className="right">
                    <div className="row" style={{ justifyContent: 'flex-end' }}>
                      {l.status === 'pending' && (
                        <>
                          <IconButton label={t('setup.approveLeave')} onClick={() => decide(l, 'approved')}>
                            <Check size={15} color="var(--ok)" />
                          </IconButton>
                          <IconButton label={t('setup.rejectLeave')} onClick={() => decide(l, 'rejected')}>
                            <X size={15} color="var(--danger)" />
                          </IconButton>
                        </>
                      )}
                      <IconButton label={t('actions.delete')} onClick={() => remove(l.id)}>
                        <Trash2 size={14} />
                      </IconButton>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Card>

      <Drawer
        open={Boolean(draft)}
        title={t('setup.addLeave')}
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
          <div className="formgrid">
            <Field label={t('setup.employee')} className="col-span-2">
              <Select
                value={draft.employeeId}
                onChange={(e) => setDraft({ ...draft, employeeId: Number(e.target.value) })}
              >
                {org?.employees.map((e) => (
                  <option key={e.id} value={e.id}>
                    {e.name}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label={t('setup.kind')}>
              <Select
                value={draft.kind}
                onChange={(e) => setDraft({ ...draft, kind: e.target.value as Leave['kind'] })}
              >
                {(['planned_leave', 'comp_off', 'sick_leave', 'unavailable'] as Leave['kind'][]).map((k) => (
                  <option key={k} value={k}>
                    {t(`leave.${k}`)}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label={t('common.status')}>
              <Select
                value={draft.status}
                onChange={(e) => setDraft({ ...draft, status: e.target.value as Leave['status'] })}
              >
                {(['pending', 'approved', 'rejected'] as Leave['status'][]).map((s) => (
                  <option key={s} value={s}>
                    {t(`leave.status.${s}`)}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label={t('setup.start')}>
              <Input
                type="date"
                value={draft.startDate}
                onChange={(e) => setDraft({ ...draft, startDate: e.target.value })}
              />
            </Field>
            <Field label={t('setup.end')}>
              <Input
                type="date"
                value={draft.endDate}
                onChange={(e) => setDraft({ ...draft, endDate: e.target.value })}
              />
            </Field>
            <Field label={t('common.notes')} className="col-span-2">
              <Textarea value={draft.note} onChange={(e) => setDraft({ ...draft, note: e.target.value })} />
            </Field>
          </div>
        )}
      </Drawer>
    </>
  )
}

/* ------------------------------------------------------------------- pods */

function PodsTab() {
  const t = useT()
  const { org, refresh } = useData()
  const maps = useMaps()
  const { busy, run } = useAction()
  const [draft, setDraft] = useState<(Pod & { leadId: number | null }) | null>(null)

  const save = () =>
    run(async () => {
      if (!draft) return
      if (draft.id === 0) {
        await api.createPod({ name: draft.name, leadId: draft.leadId, color: draft.color })
      } else {
        await api.updatePod(draft.id, { name: draft.name, leadId: draft.leadId, color: draft.color })
      }
      await refresh()
      setDraft(null)
    }, t('setup.saved'))

  return (
    <>
      <Card
        title={t('setup.tab.pods')}
        flush
        actions={
          <Button
            size="sm"
            variant="quiet"
            icon={<Plus size={14} />}
            onClick={() => setDraft({ id: 0, name: '', leadId: null, color: '#8a8175' })}
          >
            {t('setup.addPod')}
          </Button>
        }
      >
        <table className="table">
          <thead>
            <tr>
              <th>{t('common.name')}</th>
              <th>{t('setup.podLead')}</th>
              <th className="num">{t('pods.members')}</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {org?.pods.map((p) => (
              <tr key={p.id}>
                <td>
                  <span className="row" style={{ gap: 6 }}>
                    <span className="dot" style={{ background: p.color }} />
                    <b>{p.name}</b>
                  </span>
                </td>
                <td>{maps.employeeLabel(p.leadId)}</td>
                <td className="num">{maps.podEmployees(p.id).length}</td>
                <td className="right">
                  <IconButton label={t('actions.edit')} onClick={() => setDraft({ ...p })}>
                    <Pencil size={14} />
                  </IconButton>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </Card>

      <Drawer
        open={Boolean(draft)}
        title={draft?.id === 0 ? t('setup.addPod') : t('actions.edit')}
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
          <div className="formgrid">
            <Field label={t('common.name')}>
              <Input value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} />
            </Field>
            <Field label={t('setup.color')}>
              <Input
                type="color"
                value={draft.color}
                onChange={(e) => setDraft({ ...draft, color: e.target.value })}
                style={{ padding: 4 }}
              />
            </Field>
            <Field label={t('setup.podLead')} className="col-span-2">
              <Select
                value={draft.leadId ?? ''}
                onChange={(e) =>
                  setDraft({ ...draft, leadId: e.target.value ? Number(e.target.value) : null })
                }
              >
                <option value="">—</option>
                {maps.podEmployees(draft.id).map((e) => (
                  <option key={e.id} value={e.id}>
                    {e.name}
                  </option>
                ))}
              </Select>
            </Field>
          </div>
        )}
      </Drawer>
    </>
  )
}
