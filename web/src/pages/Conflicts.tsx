import { useMemo, useState } from 'react'
import { Link } from 'react-router-dom'
import { CheckCircle2, Sparkles, TriangleAlert, UserPlus, Wrench } from 'lucide-react'
import { useData } from '../data'
import { api } from '../api'
import { useFmt, useT } from '../i18n'
import { Avatar, Badge, Button, Card, Empty, Select, useAction, cx } from '../ui'
import { useMaps } from '../lib'
import type { Insight, Issue } from '../types'

const SEVERITIES = ['all', 'critical', 'warning', 'info'] as const

export default function ConflictsPage() {
  const t = useT()
  const fmt = useFmt()
  const { detail, rosterId, month, refreshDetail, org } = useData()
  const maps = useMaps()
  const { busy, run } = useAction()
  const [severity, setSeverity] = useState<(typeof SEVERITIES)[number]>('all')
  const [date, setDate] = useState('all')
  const [openId, setOpenId] = useState<string | null>(null)
  const [insights, setInsights] = useState<Record<string, Insight>>({})
  const [loadingInsight, setLoadingInsight] = useState<string | null>(null)

  const issues = useMemo(() => {
    const all = (detail?.issues ?? []).filter(
      (i) => (severity === 'all' ? true : i.severity === severity) && (date === 'all' ? true : i.date === date),
    )
    const rank = { critical: 0, warning: 1, info: 2 }
    return all.sort(
      (a, b) => rank[a.severity] - rank[b.severity] || (a.date ?? '').localeCompare(b.date ?? ''),
    )
  }, [detail, severity, date])

  const dates = useMemo(() => {
    const set = new Set((detail?.issues ?? []).map((i) => i.date).filter(Boolean) as string[])
    return [...set].sort()
  }, [detail])

  const counts = useMemo(() => {
    const base = { critical: 0, warning: 0, info: 0 }
    for (const issue of detail?.issues ?? []) base[issue.severity] += 1
    return base
  }, [detail])

  const explain = (issue: Issue) => {
    setOpenId((current) => (current === issue.id ? null : issue.id))
    if (insights[issue.id] || !rosterId) return
    setLoadingInsight(issue.id)
    api
      .insight(rosterId, issue.id)
      .then((data) => setInsights((prev) => ({ ...prev, [issue.id]: data })))
      .catch(() => {})
      .finally(() => setLoadingInsight(null))
  }

  const assignBackup = (issue: Issue, employeeId: number) =>
    run(async () => {
      if (!rosterId || !issue.date || !issue.brandId) return
      await api.patchEntry(rosterId, {
        employeeId,
        date: issue.date,
        status: 'working',
        brandId: issue.brandId,
        processId: issue.processId,
      })
      await refreshDetail()
    }, t('toast.saved'))

  // Only surface backups the API can actually apply: the employee must already be
  // assigned to this brand/process and must be free on that day.
  const coverableBackups = (issue: Issue) =>
    issue.suggestedEmployeeIds.filter((empId) => {
      if (!maps.empById.has(empId)) return false
      const assigned = (org?.assignments ?? []).some(
        (a) =>
          a.employeeId === empId &&
          a.brandId === issue.brandId &&
          (issue.processId == null || a.processId == null || a.processId === issue.processId),
      )
      if (!assigned) return false
      return !(detail?.entries ?? []).some(
        (e) => e.employeeId === empId && e.date === issue.date && e.status === 'working',
      )
    })

  const repair = () =>
    run(async () => {
      if (!rosterId) return
      await api.repair(rosterId)
      await refreshDetail()
    }, t('toast.repaired'))

  if (!detail) {
    return (
      <div className="page">
        <header className="page__head">
          <div>
            <div className="kicker">{t('conflicts.kicker')}</div>
            <h1 className="page__title">{t('conflicts.title')}</h1>
            <p className="page__sub">{t('conflicts.subtitle')}</p>
          </div>
        </header>
        <Empty
          icon={<TriangleAlert size={26} />}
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

  return (
    <div className="page">
      <header className="page__head">
        <div>
          <div className="kicker">{t('conflicts.kicker')}</div>
          <h1 className="page__title">{t('conflicts.title')}</h1>
          <p className="page__sub">{t('conflicts.subtitle')}</p>
        </div>
        <div className="page__actions">
          <Badge tone="danger">
            {t('severity.critical')} {fmt.num(counts.critical)}
          </Badge>
          <Badge tone="warn">
            {t('severity.warning')} {fmt.num(counts.warning)}
          </Badge>
          <Button variant="primary" icon={<Wrench size={15} />} loading={busy} onClick={repair}>
            {t('actions.repair')}
          </Button>
        </div>
      </header>

      <Card flush>
        <div className="rostertools">
          <div className="segmented" role="group" aria-label={t('conflicts.severity')}>
            {SEVERITIES.map((s) => (
              <button
                key={s}
                type="button"
                className={cx(severity === s && 'is-active')}
                onClick={() => setSeverity(s)}
              >
                {s === 'all' ? t('conflicts.all') : t(`severity.${s}`)}
              </button>
            ))}
          </div>
          <Select
            aria-label={t('conflicts.filterDate')}
            className="select--inline"
            value={date}
            onChange={(e) => setDate(e.target.value)}
            style={{ marginInlineStart: 'auto' }}
          >
            <option value="all">{t('conflicts.filterDate')}</option>
            {dates.map((d) => (
              <option key={d} value={d}>
                {fmt.date(d)}
              </option>
            ))}
          </Select>
          <span className="muted">{t('conflicts.count', { count: issues.length })}</span>
        </div>

        <div className="stack" style={{ padding: 'var(--s4) var(--s5)' }}>
          {issues.length === 0 && (
            <Empty icon={<CheckCircle2 size={26} />} title={t('conflicts.empty')} />
          )}
          {issues.map((issue) => {
            const open = openId === issue.id
            const insight = insights[issue.id]
            const backups = coverableBackups(issue)
            return (
              <article
                key={issue.id}
                className={cx('conflict', open && 'is-open')}
                data-sev={issue.severity}
                onClick={() => explain(issue)}
                role="button"
                tabIndex={0}
                onKeyDown={(e) => {
                  if (e.key === 'Enter' || e.key === ' ') {
                    e.preventDefault()
                    explain(issue)
                  }
                }}
                aria-expanded={open}
              >
                <div>
                  <div className="row" style={{ gap: 8 }}>
                    <Badge tone={issue.severity === 'critical' ? 'danger' : issue.severity === 'warning' ? 'warn' : 'info'}>
                      {t(`severity.${issue.severity}`)}
                    </Badge>
                    {issue.brandId && (
                      <span
                        className="chip chip--brand"
                        style={{ ['--brand' as string]: maps.brandById.get(issue.brandId)?.color }}
                      >
                        {maps.brandLabel(issue.brandId)}
                      </span>
                    )}
                  </div>
                  <h3 className="conflict__title" style={{ marginTop: 6 }}>
                    {issue.title}
                  </h3>
                  <p className="conflict__detail">{issue.detail}</p>
                  <div className="conflict__meta">
                    {issue.processId && (
                      <span className="chip">
                        {t('setup.process')}: {maps.processLabel(issue.processId)}
                      </span>
                    )}
                    {issue.employeeId && (
                      <span className="chip">
                        <Avatar name={maps.employeeLabel(issue.employeeId)} hue={maps.empById.get(issue.employeeId)?.hue} size="sm" />
                        {maps.employeeLabel(issue.employeeId)}
                      </span>
                    )}
                  </div>

                  {open && (
                    <div style={{ marginTop: 'var(--s4)' }} onClick={(e) => e.stopPropagation()}>
                      <div className="insight">
                        <div className="insight__head">
                          <Sparkles size={13} />
                          {t('conflicts.explained')}
                          {insight && (
                            <span style={{ marginInlineStart: 'auto' }}>
                              {t('conflicts.confidence')} {insight.confidence}
                            </span>
                          )}
                        </div>
                        {loadingInsight === issue.id && !insight && (
                          <p className="muted">{t('common.loading')}</p>
                        )}
                        {insight ? (
                          <>
                            <p>
                              <b>{insight.headline}</b>
                            </p>
                            {insight.paragraphs.map((p, idx) => (
                              <p key={idx}>{p}</p>
                            ))}
                            {insight.actions.length > 0 && (
                              <div className="suggest">
                                <div className="stat__label">{t('conflicts.suggestions')}</div>
                                {insight.actions.map((s, idx) => (
                                  <div key={idx} className="suggest__item">
                                    <CheckCircle2 size={14} />
                                    <span>{s}</span>
                                  </div>
                                ))}
                              </div>
                            )}
                          </>
                        ) : (
                          !loadingInsight && <p className="muted">{t('conflicts.insightFallback')}</p>
                        )}
                      </div>

                      {backups.length > 0 && (
                        <div style={{ marginTop: 'var(--s4)' }}>
                          <div className="stat__label" style={{ marginBottom: 6 }}>
                            {t('conflicts.assignBackup')}
                          </div>
                          <div className="row" style={{ gap: 6 }}>
                            {backups.map((empId) => {
                              const emp = maps.empById.get(empId)
                              if (!emp) return null
                              return (
                                <Button
                                  key={empId}
                                  size="sm"
                                  variant="quiet"
                                  icon={<UserPlus size={13} />}
                                  loading={busy}
                                  onClick={() => assignBackup(issue, empId)}
                                >
                                  {emp.name}
                                </Button>
                              )
                            })}
                          </div>
                        </div>
                      )}
                      {backups.length === 0 && issue.code === 'coverage_gap' && (
                        <p className="muted" style={{ fontSize: 12, marginTop: 'var(--s3)' }}>
                          {t('conflicts.noBackup')}
                        </p>
                      )}
                    </div>
                  )}
                </div>
                <div className="conflict__side">
                  <span>{issue.date ? fmt.date(issue.date) : fmt.month(month)}</span>
                  <span>{issue.code}</span>
                  <span className="badge badge--ghost">{open ? t('actions.close') : t('actions.explain')}</span>
                </div>
              </article>
            )
          })}
        </div>
      </Card>
    </div>
  )
}
