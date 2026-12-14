import { useMemo, useState } from 'react'
import {
  Archive,
  ArrowRight,
  Check,
  Download,
  GitCompareArrows,
  Plus,
  ShieldCheck,
  Trash2,
} from 'lucide-react'
import { useData } from '../data'
import { api, exportUrl } from '../api'
import { useFmt, useT } from '../i18n'
import {
  Badge,
  Button,
  Card,
  Empty,
  Field,
  Input,
  Modal,
  useAction,
  cx,
} from '../ui'
import type { RosterSummary, Strategy } from '../types'

const STRATEGIES: Strategy[] = ['balanced', 'coverage_first', 'protect_offs']

export default function PlansPage() {
  const t = useT()
  const fmt = useFmt()
  const { rosters, rosterId, selectRoster, detail, month, actor, refresh } = useData()
  const { busy, run } = useAction()
  const [genOpen, setGenOpen] = useState(false)
  const [strategy, setStrategy] = useState<Strategy>('balanced')
  const [name, setName] = useState('')
  const [compare, setCompare] = useState<number[]>([])

  const canManage = actor?.role === 'manager'
  const canSubmit = canManage || actor?.role === 'pod_lead'

  const byId = useMemo(() => new Map(rosters.map((r) => [r.roster.id, r])), [rosters])
  const comparePlans = compare.map((id) => byId.get(id)).filter(Boolean) as RosterSummary[]

  const generate = () =>
    run(async () => {
      const res = await api.generate(month, strategy, name.trim() || undefined)
      await refresh()
      selectRoster(res.rosterId)
      setGenOpen(false)
      setName('')
    }, t('toast.generated'))

  const act = (action: 'submit' | 'approve' | 'publish' | 'archive') =>
    run(async () => {
      if (!rosterId) return
      await api.status(rosterId, action)
      await refresh()
    }, t({ submit: 'toast.submitted', approve: 'toast.approved', publish: 'toast.published', archive: 'toast.archived' }[action]))

  const clonePlan = () =>
    run(async () => {
      if (!rosterId) return
      const res = await api.clone(rosterId)
      await refresh()
      selectRoster(res.rosterId)
    }, t('toast.cloned'))

  const removePlan = () =>
    run(async () => {
      if (!rosterId) return
      if (!window.confirm(t('plans.confirmDelete'))) return
      await api.removeRoster(rosterId)
      await refresh()
    }, t('toast.deleted'))

  const nextAction = useMemo(() => {
    if (!detail) return null
    switch (detail.roster.status) {
      case 'draft':
        return canSubmit ? { action: 'submit' as const, label: t('actions.submit') } : null
      case 'in_review':
        return canManage ? { action: 'approve' as const, label: t('actions.approve') } : null
      case 'approved':
        return canManage ? { action: 'publish' as const, label: t('actions.publish') } : null
      case 'published':
        return canManage ? { action: 'archive' as const, label: t('actions.archive') } : null
      default:
        return null
    }
  }, [detail, canSubmit, canManage, t])

  const toggleCompare = (id: number) =>
    setCompare((prev) => {
      if (prev.includes(id)) return prev.filter((x) => x !== id)
      if (prev.length >= 2) return [prev[1], id]
      return [...prev, id]
    })

  const best = (key: keyof RosterSummary['metrics'], mode: 'max' | 'min') => {
    if (comparePlans.length < 2) return null
    const values = comparePlans.map((p) => p.metrics[key])
    const target = mode === 'max' ? Math.max(...values) : Math.min(...values)
    return target
  }

  const bestCoverage = best('coveragePct', 'max')
  const bestGaps = best('gapCount', 'min')
  const bestMoved = best('offsMoved', 'min')
  const bestSpread = best('workloadSpread', 'min')

  return (
    <div className="page">
      <header className="page__head">
        <div>
          <div className="kicker">{t('plans.kicker')}</div>
          <h1 className="page__title">{t('plans.title')}</h1>
          <p className="page__sub">{t('plans.subtitle')}</p>
        </div>
        <div className="page__actions">
          <Badge tone="ghost">{t('plans.planCount', { count: rosters.length })}</Badge>
          <Button
            variant="primary"
            icon={<Plus size={15} />}
            onClick={() => setGenOpen(true)}
            disabled={!canSubmit}
            title={!canSubmit ? t('plans.roleCant') : undefined}
          >
            {t('plans.generate')}
          </Button>
        </div>
      </header>

      <div className="grid">
        <div className="col-7 stack">
          {rosters.length === 0 ? (
            <Empty title={t('plans.noPlans')} body={t('plans.noPlansHint')} />
          ) : (
            <div className="grid" style={{ gridTemplateColumns: 'repeat(2, minmax(0, 1fr))' }}>
              {rosters.map((plan) => {
                const active = plan.roster.id === rosterId
                const picked = compare.includes(plan.roster.id)
                return (
                  <div
                    key={plan.roster.id}
                    className={cx('plancard', active && 'is-active')}
                    onClick={() => selectRoster(plan.roster.id)}
                    role="button"
                    tabIndex={0}
                    onKeyDown={(e) => e.key === 'Enter' && selectRoster(plan.roster.id)}
                  >
                    <div className="plancard__top">
                      <div>
                        <div className="plancard__name">{plan.roster.name}</div>
                        <div className="plancard__meta">
                          {t(`strategy.${plan.roster.strategy}`)} ·{' '}
                          {t('plans.version', { version: plan.roster.version })}
                        </div>
                      </div>
                      <Badge
                        tone={
                          plan.roster.status === 'published'
                            ? 'ok'
                            : plan.roster.status === 'approved'
                              ? 'info'
                              : plan.roster.status === 'in_review'
                                ? 'warn'
                                : 'ghost'
                        }
                      >
                        {t(`roster_status.${plan.roster.status}`)}
                      </Badge>
                    </div>
                    <div className="plancard__metrics">
                      <div>
                        <span>{t('plans.coverage')}</span>
                        <b>{fmt.pct(plan.metrics.coveragePct)}</b>
                      </div>
                      <div>
                        <span>{t('plans.gaps')}</span>
                        <b style={{ color: plan.metrics.gapCount ? 'var(--danger)' : 'var(--ok)' }}>
                          {fmt.num(plan.metrics.gapCount)}
                        </b>
                      </div>
                      <div>
                        <span>{t('plans.offsMoved')}</span>
                        <b>{fmt.num(plan.metrics.offsMoved)}</b>
                      </div>
                    </div>
                    <div className="row" style={{ justifyContent: 'space-between' }}>
                      <span className="muted" style={{ fontSize: 11 }}>
                        {t('plans.workingDays')} {fmt.num(plan.metrics.workingDays)}
                      </span>
                      <label
                        className="checkline"
                        onClick={(e) => e.stopPropagation()}
                        style={{ fontSize: 11 }}
                      >
                        <input
                          type="checkbox"
                          checked={picked}
                          onChange={() => toggleCompare(plan.roster.id)}
                        />
                        {t('plans.compare')}
                      </label>
                    </div>
                  </div>
                )
              })}
            </div>
          )}

          {comparePlans.length > 0 && (
            <Card
              title={t('plans.compareTitle')}
              hint={comparePlans.length < 2 ? t('plans.pickTwo') : undefined}
              actions={
                <Button variant="ghost" size="sm" onClick={() => setCompare([])}>
                  {t('actions.cancel')}
                </Button>
              }
              flush
            >
              {comparePlans.length < 2 ? (
                <div className="card__body muted">{t('plans.pickTwo')}</div>
              ) : (
                <table className="compare">
                  <thead>
                    <tr>
                      <th>{t('plans.diff')}</th>
                      {comparePlans.map((p) => (
                        <th key={p.roster.id}>{p.roster.name}</th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    <tr>
                      <td>{t('plans.coverage')}</td>
                      {comparePlans.map((p) => (
                        <td
                          key={p.roster.id}
                          className={cx('num', p.metrics.coveragePct === bestCoverage && 'best')}
                        >
                          {fmt.pct(p.metrics.coveragePct)}
                        </td>
                      ))}
                    </tr>
                    <tr>
                      <td>{t('plans.gaps')}</td>
                      {comparePlans.map((p) => (
                        <td
                          key={p.roster.id}
                          className={cx('num', p.metrics.gapCount === bestGaps && 'best')}
                        >
                          {fmt.num(p.metrics.gapCount)}
                        </td>
                      ))}
                    </tr>
                    <tr>
                      <td>{t('plans.offsMoved')}</td>
                      {comparePlans.map((p) => (
                        <td
                          key={p.roster.id}
                          className={cx('num', p.metrics.offsMoved === bestMoved && 'best')}
                        >
                          {fmt.num(p.metrics.offsMoved)}
                        </td>
                      ))}
                    </tr>
                    <tr>
                      <td>{t('plans.spread')}</td>
                      {comparePlans.map((p) => (
                        <td
                          key={p.roster.id}
                          className={cx('num', p.metrics.workloadSpread === bestSpread && 'best')}
                        >
                          {fmt.num(p.metrics.workloadSpread)}
                        </td>
                      ))}
                    </tr>
                    <tr>
                      <td>{t('plans.honored')}</td>
                      {comparePlans.map((p) => (
                        <td key={p.roster.id} className="num">
                          {fmt.pct(p.metrics.offsHonoredPct)}
                        </td>
                      ))}
                    </tr>
                  </tbody>
                </table>
              )}
            </Card>
          )}
        </div>

        <div className="col-5 stack">
          {detail && (
            <>
              <Card title={detail.roster.name} hint={detail.roster.notes ?? undefined}>
                <div className="stack">
                  <div className="workflow">
                    <span className="wfstep is-done">{t('plans.step.draft')}</span>
                    <span className="wfsepline" />
                    <span
                      className={cx(
                        'wfstep',
                        detail.roster.status !== 'draft' && 'is-done',
                        detail.roster.status === 'in_review' && 'is-now',
                      )}
                    >
                      {t('plans.step.review')}
                    </span>
                    <span className="wfsepline" />
                    <span
                      className={cx(
                        'wfstep',
                        ['approved', 'published'].includes(detail.roster.status) && 'is-done',
                        detail.roster.status === 'approved' && 'is-now',
                      )}
                    >
                      {t('plans.step.approved')}
                    </span>
                    <span className="wfsepline" />
                    <span
                      className={cx(
                        'wfstep',
                        detail.roster.status === 'published' && 'is-done',
                        detail.roster.status === 'published' && 'is-now',
                      )}
                    >
                      {t('plans.step.published')}
                    </span>
                  </div>

                  <div className="spread">
                    <span className="muted">{t('plans.coverage')}</span>
                    <b className="num">{fmt.pct(detail.metrics.coveragePct)}</b>
                  </div>
                  <div className="spread">
                    <span className="muted">{t('plans.requirement')}</span>
                    <b className="num">{fmt.num(detail.metrics.requiredShifts)}</b>
                  </div>
                  <div className="spread">
                    <span className="muted">{t('plans.workingDays')}</span>
                    <b className="num">{fmt.num(detail.metrics.workingDays)}</b>
                  </div>
                  <div className="spread">
                    <span className="muted">{t('plans.spread')}</span>
                    <b className="num">
                      {fmt.num(detail.metrics.minWorkDays)}–{fmt.num(detail.metrics.maxWorkDays)}
                    </b>
                  </div>

                  {nextAction ? (
                    <Button
                      variant="accent"
                      icon={
                        nextAction.action === 'archive' ? (
                          <Archive size={15} />
                        ) : nextAction.action === 'publish' ? (
                          <ShieldCheck size={15} />
                        ) : (
                          <ArrowRight size={15} />
                        )
                      }
                      loading={busy}
                      onClick={() => act(nextAction.action)}
                    >
                      {nextAction.label}
                    </Button>
                  ) : (
                    <p className="muted" style={{ fontSize: 12 }}>
                      {t('plans.roleCant')}
                    </p>
                  )}

                  <div className="row" style={{ gap: 6 }}>
                    <a className="btn btn--quiet btn--sm" href={exportUrl(detail.roster.id, 'csv')} download>
                      <Download size={14} />
                      {t('plans.exportCsv')}
                    </a>
                    <a className="btn btn--quiet btn--sm" href={exportUrl(detail.roster.id, 'xlsx')} download>
                      <Download size={14} />
                      {t('plans.exportXlsx')}
                    </a>
                  </div>

                  <div className="row" style={{ gap: 6 }}>
                    <Button variant="ghost" size="sm" icon={<GitCompareArrows size={14} />} loading={busy} onClick={clonePlan}>
                      {t('actions.clone')}
                    </Button>
                    <Button variant="ghost" size="sm" icon={<Trash2 size={14} />} loading={busy} onClick={removePlan}>
                      {t('actions.delete')}
                    </Button>
                  </div>

                  {detail.roster.status === 'archived' && (
                    <Badge tone="ghost">{t('plans.archivedNote')}</Badge>
                  )}
                </div>
              </Card>

              <Card title={t('plans.activity')} flush>
                <div style={{ padding: 'var(--s2) var(--s5)' }}>
                  {detail.events.length === 0 && <div className="card__body muted">{t('notif.empty')}</div>}
                  {detail.events.slice(0, 10).map((e) => (
                    <div key={e.id} className="event">
                      <span className="event__time">{fmt.time(e.createdAt)}</span>
                      <div className="event__body">
                        <b>{e.actor}</b> · {e.message}
                      </div>
                    </div>
                  ))}
                </div>
              </Card>

              <p className="muted" style={{ fontSize: 12 }}>
                {t('plans.strategyNote')}
              </p>
            </>
          )}
        </div>
      </div>

      <Modal
        open={genOpen}
        title={t('plans.generateTitle')}
        subtitle={t('plans.generateBody')}
        onClose={() => setGenOpen(false)}
        footer={
          <>
            <Button variant="ghost" onClick={() => setGenOpen(false)}>
              {t('actions.cancel')}
            </Button>
            <Button variant="primary" loading={busy} onClick={generate}>
              <Check size={15} />
              {t('actions.generate')}
            </Button>
          </>
        }
      >
        <div className="segmented" role="group" aria-label={t('plans.strategy')}>
          {STRATEGIES.map((s) => (
            <button
              key={s}
              type="button"
              className={cx(strategy === s && 'is-active')}
              onClick={() => setStrategy(s)}
            >
              {t(`strategy.${s}`)}
            </button>
          ))}
        </div>
        <p className="muted" style={{ fontSize: 13 }}>
          {t(`strategy.${strategy}.desc`)}
        </p>
        <Field label={t('plans.name')}>
          <Input
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder={t('plans.namePlaceholder')}
          />
        </Field>
      </Modal>
    </div>
  )
}
