import { useMemo } from 'react'
import { Link } from 'react-router-dom'
import { ArrowRight, CalendarDays, Sparkles, TriangleAlert } from 'lucide-react'
import { useData } from '../data'
import { useFmt, useT } from '../i18n'
import { Badge, Card, Empty, Progress, Ribbon, Stat, cx } from '../ui'
import { coverageTone, pctTone, useMaps } from '../lib'
import type { RibbonDay } from '../ui'

export default function Overview() {
  const t = useT()
  const fmt = useFmt()
  const { org, detail, month, today, rosters, events, rosterId } = useData()
  const maps = useMaps()

  const days = useMemo<RibbonDay[]>(() => {
    if (!detail) return []
    const totals = new Map<string, { required: number; assigned: number }>()
    for (const cell of detail.coverage) {
      const row = totals.get(cell.date) ?? { required: 0, assigned: 0 }
      row.required += cell.required
      row.assigned += Math.min(cell.assigned, cell.required)
      totals.set(cell.date, row)
    }
    return [...totals.entries()]
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([date, row]) => ({
        date,
        tone: coverageTone(row.assigned, row.required),
        title: `${fmt.date(date)} · ${row.assigned}/${row.required}`,
      }))
  }, [detail, fmt])

  const scheduled = useMemo(() => {
    const ids = new Set(detail?.entries.filter((e) => e.status === 'working').map((e) => e.employeeId))
    return ids.size
  }, [detail])

  const duty = useMemo(() => {
    if (!detail) return []
    return detail.entries
      .filter((e) => e.date === today && e.status === 'working')
      .sort((a, b) => maps.employeeLabel(a.employeeId).localeCompare(maps.employeeLabel(b.employeeId)))
  }, [detail, today, maps])

  const attention = useMemo(
    () => (detail?.issues ?? []).filter((i) => i.severity !== 'info').slice(0, 4),
    [detail],
  )

  const published = rosters.find((r) => r.roster.status === 'published')

  if (!detail) {
    return (
      <div className="page">
        <header className="page__head">
          <div>
            <div className="kicker">{t('overview.kicker', { month: fmt.month(month) })}</div>
            <h1 className="page__title">{t('overview.title')}</h1>
            <p className="page__sub">{t('overview.subtitle')}</p>
          </div>
        </header>
        <Empty
          icon={<CalendarDays size={26} />}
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

  const { metrics, roster } = detail
  const coverageToneValue = pctTone(metrics.coveragePct)

  return (
    <div className="page">
      <header className="page__head">
        <div>
          <div className="kicker">{t('overview.kicker', { month: fmt.month(month) })}</div>
          <h1 className="page__title">{t('overview.title')}</h1>
          <p className="page__sub">{t('overview.subtitle')}</p>
        </div>
        <div className="page__actions">
          <Link to="/conflicts" className="btn btn--quiet">
            {t('overview.viewConflicts')}
            {metrics.gapCount > 0 && <Badge tone="danger">{fmt.num(metrics.gapCount)}</Badge>}
          </Link>
          <Link to="/roster" className="btn btn--primary">
            {t('overview.viewRoster')}
            <ArrowRight size={15} />
          </Link>
        </div>
      </header>

      <div className="statgrid">
        <Stat
          label={t('overview.coverage')}
          value={fmt.pct(metrics.coveragePct)}
          tone={coverageToneValue}
          foot={
            <div className="stack" style={{ gap: 6 }}>
              <Progress value={metrics.coveragePct} tone={coverageToneValue} />
              <span>{t('overview.requiredShifts', { count: metrics.requiredShifts })}</span>
            </div>
          }
        />
        <Stat
          label={t('overview.gaps')}
          value={fmt.num(metrics.gapCount)}
          tone={metrics.gapCount ? 'danger' : 'ok'}
          foot={t('overview.gapDays', { count: metrics.gapDays })}
        />
        <Stat
          label={t('overview.agents')}
          value={fmt.num(scheduled)}
          foot={t('overview.todayOff', {
            count: Math.max(0, (org?.employees.filter((e) => e.active).length ?? 0) - scheduled),
          })}
        />
        <Stat
          label={t('overview.offsMoved')}
          value={`${fmt.num(metrics.offsMoved)} / ${fmt.num(metrics.compOffsEarned)}`}
          tone={metrics.offsMoved > 0 ? 'warn' : 'ok'}
          foot={`${t('plans.spread')} ${fmt.num(metrics.workloadSpread)} · ${t('plans.honored')} ${fmt.pct(metrics.offsHonoredPct)}`}
        />
      </div>

      <Card
        title={t('overview.ribbon')}
        hint={t('overview.ribbonHint')}
        actions={
          <Badge tone="ghost">
            {t('plans.version', { version: roster.version })} · {t(`roster_status.${roster.status}`)}
          </Badge>
        }
      >
        <div className="stack">
          <Ribbon days={days} today={today} />
          <div className="legend">
            <span className="legend__item">
              <span className="swatch" data-tone="ok" /> {t('common.ok')}
            </span>
            <span className="legend__item">
              <span className="swatch" data-tone="warn" /> ≥75%
            </span>
            <span className="legend__item">
              <span className="swatch" data-tone="danger" /> {t('common.short')}
            </span>
            <span className="legend__item">
              <span className="swatch" data-tone="closed" /> {t('common.closed')}
            </span>
          </div>
        </div>
      </Card>

      <div className="grid">
        <div className="col-7 stack">
          <Card
            title={t('overview.attention')}
            hint={t('overview.moreIssues', { count: Math.max(0, detail.issues.length - attention.length) })}
            actions={
              <Link to="/conflicts" className="btn btn--ghost btn--sm">
                {t('nav.conflicts')}
                <ArrowRight size={14} />
              </Link>
            }
            flush
          >
            {attention.length === 0 ? (
              <div className="card__body">
                <Empty title={t('conflicts.empty')} />
              </div>
            ) : (
              <div style={{ padding: 'var(--s3) var(--s5)' }}>
                {attention.map((issue) => (
                  <div key={issue.id} className="event" style={{ alignItems: 'flex-start' }}>
                    <span
                      className="dot"
                      style={{
                        marginTop: 6,
                        background:
                          issue.severity === 'critical' ? 'var(--danger)' : 'var(--warn)',
                      }}
                    />
                    <div className="event__body">
                      <b>{issue.title}</b>
                      <div className="muted" style={{ marginTop: 2 }}>
                        {issue.brandId ? `${maps.brandLabel(issue.brandId)} · ` : ''}
                        {issue.date ? fmt.date(issue.date) : ''}
                      </div>
                    </div>
                    <Badge tone={issue.severity === 'critical' ? 'danger' : 'warn'}>
                      {t(`severity.${issue.severity}`)}
                    </Badge>
                  </div>
                ))}
              </div>
            )}
          </Card>

          <Card title={t('overview.today')} hint={fmt.dateLong(today)} flush>
            {duty.length === 0 ? (
              <div className="card__body muted">{t('overview.todayEmpty')}</div>
            ) : (
              <table className="table">
                <tbody>
                  {duty.slice(0, 8).map((entry) => {
                    const emp = maps.empById.get(entry.employeeId)
                    const brand = entry.brandId ? maps.brandById.get(entry.brandId) : undefined
                    return (
                      <tr key={entry.employeeId}>
                        <td>
                          <div className="cell-person">
                            <span className="avatar" style={{ ['--hue' as string]: emp?.hue ?? 30 }}>
                              {emp?.name.split(' ').map((p) => p[0]).slice(0, 2).join('')}
                            </span>
                            <div>
                              <Link to={`/person/${entry.employeeId}`}>{emp?.name}</Link>
                              <small>{emp ? t(`shift.${emp.shift}`) : ''}</small>
                            </div>
                          </div>
                        </td>
                        <td className="right">
                          {brand && (
                            <span
                              className="chip chip--brand"
                              style={{ ['--brand' as string]: brand.color }}
                            >
                              {brand.name}
                            </span>
                          )}
                          <div className="muted mono" style={{ fontSize: 10, marginTop: 2 }}>
                            {maps.processLabel(entry.processId)}
                          </div>
                        </td>
                      </tr>
                    )
                  })}
                </tbody>
              </table>
            )}
          </Card>
        </div>

        <div className="col-5 stack">
          <Card title={t('overview.planStatus')} hint={roster.name}>
            <div className="stack">
              <div className="workflow">
                <span className={cx('wfstep', 'is-done')}>{t('plans.step.draft')}</span>
                <span className="wfsepline" />
                <span className={cx('wfstep', roster.status !== 'draft' && 'is-done')}>
                  {t('plans.step.review')}
                </span>
                <span className="wfsepline" />
                <span
                  className={cx(
                    'wfstep',
                    ['approved', 'published'].includes(roster.status) && 'is-done',
                    roster.status === 'approved' && 'is-now',
                  )}
                >
                  {t('plans.step.approved')}
                </span>
                <span className="wfsepline" />
                <span className={cx('wfstep', roster.status === 'published' && 'is-done')}>
                  {t('plans.step.published')}
                </span>
              </div>
              <div className="spread">
                <span className="muted">{t('plans.coverage')}</span>
                <b className="num">{fmt.pct(metrics.coveragePct)}</b>
              </div>
              <div className="spread">
                <span className="muted">{t('plans.workingDays')}</span>
                <b className="num">{fmt.num(metrics.workingDays)}</b>
              </div>
              <div className="spread">
                <span className="muted">{t('pods.workload')}</span>
                <b className="num">
                  {fmt.num(metrics.minWorkDays)}–{fmt.num(metrics.maxWorkDays)}
                </b>
              </div>
              <Progress value={metrics.coveragePct} tone={coverageToneValue} />
              <Link to="/plans" className="btn btn--quiet btn--block">
                <Sparkles size={15} />
                {t('nav.plans')}
              </Link>
            </div>
          </Card>

          <Card title={t('overview.activity')} hint={published ? published.roster.name : undefined} flush>
            <div style={{ padding: 'var(--s3) var(--s5)' }}>
              {(detail.events.length ? detail.events : events).slice(0, 6).map((e) => (
                <div key={e.id} className="event">
                  <span className="event__time">{fmt.time(e.createdAt)}</span>
                  <div className="event__body">
                    <b>{e.actor}</b> · {e.message}
                  </div>
                </div>
              ))}
              {detail.events.length === 0 && events.length === 0 && (
                <div className="muted" style={{ padding: 'var(--s4) 0' }}>
                  {t('notif.empty')}
                </div>
              )}
            </div>
          </Card>

          {rosterId && (
            <div className="row" style={{ justifyContent: 'flex-end' }}>
              <Link to="/conflicts" className="btn btn--ghost btn--sm">
                <TriangleAlert size={14} />
                {t('conflicts.title')}
              </Link>
            </div>
          )}
        </div>
      </div>
    </div>
  )
}
