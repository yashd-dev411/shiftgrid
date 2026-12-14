import { useMemo } from 'react'
import { Link } from 'react-router-dom'
import { Users } from 'lucide-react'
import { useData } from '../data'
import { useFmt, useT } from '../i18n'
import { Avatar, Badge, Card, Empty, Progress } from '../ui'
import { entriesByEmployee, pctTone, useMaps } from '../lib'

export default function PodsPage() {
  const t = useT()
  const fmt = useFmt()
  const { org, detail, month } = useData()
  const maps = useMaps()
  const entries = useMemo(() => entriesByEmployee(detail), [detail])

  const pods = org?.pods ?? []

  return (
    <div className="page">
      <header className="page__head">
        <div>
          <div className="kicker">{t('pods.kicker')}</div>
          <h1 className="page__title">{t('pods.title')}</h1>
          <p className="page__sub">{t('pods.subtitle')}</p>
        </div>
        <div className="page__actions">
          <Badge tone="ghost">{fmt.month(month)}</Badge>
        </div>
      </header>

      {pods.length === 0 ? (
        <Empty icon={<Users size={26} />} title={t('common.empty')} />
      ) : (
        <div className="grid">
          {pods.map((pod) => {
            const members = maps.podEmployees(pod.id).filter((e) => e.active)
            const agents = members.filter((e) => e.role === 'agent')
            const lead = pod.leadId ? maps.empById.get(pod.leadId) : undefined
            const brands = (org?.brands ?? []).filter((b) => b.podId === pod.id)
            const processIds = new Set(
              (org?.processes ?? []).filter((p) => brands.some((b) => b.id === p.brandId)).map((p) => p.id),
            )
            let required = 0
            let filled = 0
            for (const cell of detail?.coverage ?? []) {
              if (!processIds.has(cell.processId)) continue
              required += cell.required
              filled += Math.min(cell.assigned, cell.required)
            }
            const pct = required ? (filled / required) * 100 : 100

            const shifts = agents.map((a) => {
              const rows = entries.get(a.id)
              return rows ? [...rows.values()].filter((e) => e.status === 'working').length : 0
            })
            const avg = shifts.length ? shifts.reduce((s, n) => s + n, 0) / shifts.length : 0

            const leave = (org?.leaves ?? [])
              .filter(
                (l) =>
                  l.status === 'approved' &&
                  members.some((m) => m.id === l.employeeId) &&
                  l.endDate >= month.slice(0, 8) + '01' &&
                  l.startDate <= month.slice(0, 8) + '31',
              )
              .slice(0, 4)

            const offPattern = new Map<number, number>()
            for (const a of agents) {
              const key = a.preferredOffDay ?? a.weeklyOffDays[0] ?? 0
              offPattern.set(key, (offPattern.get(key) ?? 0) + 1)
            }
            const topOff = [...offPattern.entries()].sort((a, b) => b[1] - a[1])[0]

            return (
              <div key={pod.id} className="col-6">
                <Card>
                  <div className="spread" style={{ alignItems: 'flex-start' }}>
                    <div className="row">
                      <span
                        className="avatar avatar--lg"
                        style={{ ['--hue' as string]: lead?.hue ?? 30, background: pod.color, color: '#fff', borderColor: pod.color }}
                      >
                        {members.length}
                      </span>
                      <div>
                        <h2 className="card__title" style={{ fontSize: 'var(--fs-18)' }}>
                          {pod.name}
                        </h2>
                        <div className="muted" style={{ fontSize: 12 }}>
                          {t('pods.lead')}:{' '}
                          {lead ? <Link to={`/person/${lead.id}`}>{lead.name}</Link> : '—'}
                        </div>
                      </div>
                    </div>
                    <Badge tone={pct >= 99.5 ? 'ok' : pct >= 97 ? 'warn' : 'danger'}>
                      {fmt.pct(pct)}
                    </Badge>
                  </div>

                  <div style={{ marginTop: 'var(--s4)' }}>
                    <Progress value={pct} tone={pctTone(pct)} />
                  </div>

                  <div className="statgrid" style={{ gridTemplateColumns: 'repeat(3, 1fr)', gap: 'var(--s2)', marginTop: 'var(--s4)' }}>
                    <div>
                      <div className="stat__label">{t('pods.members')}</div>
                      <div className="num" style={{ fontSize: 'var(--fs-18)' }}>
                        {fmt.num(members.length)}
                      </div>
                    </div>
                    <div>
                      <div className="stat__label">{t('pods.brands')}</div>
                      <div className="num" style={{ fontSize: 'var(--fs-18)' }}>
                        {fmt.num(brands.length)}
                      </div>
                    </div>
                    <div>
                      <div className="stat__label">{t('pods.workload')}</div>
                      <div className="num" style={{ fontSize: 'var(--fs-18)' }}>
                        {fmt.num(Math.round(avg))}
                      </div>
                    </div>
                  </div>

                  <div className="row" style={{ marginTop: 'var(--s4)', gap: 4 }}>
                    {brands.slice(0, 6).map((b) => (
                      <span key={b.id} className="chip chip--brand" style={{ ['--brand' as string]: b.color }}>
                        {b.code}
                      </span>
                    ))}
                    {brands.length > 6 && <span className="chip">+{fmt.num(brands.length - 6)}</span>}
                  </div>

                  <div className="divider" />

                  <div className="spread">
                    <span className="muted">{t('pods.offPattern')}</span>
                    <span className="chip">
                      {topOff ? t(`weekday.${topOff[0]}`) : '—'} · {topOff ? fmt.num(topOff[1]) : 0}
                    </span>
                  </div>

                  <div style={{ marginTop: 'var(--s3)' }}>
                    <div className="stat__label" style={{ marginBottom: 6 }}>
                      {t('pods.leave')}
                    </div>
                    {leave.length === 0 ? (
                      <span className="muted" style={{ fontSize: 12 }}>
                        {t('pods.noLeave')}
                      </span>
                    ) : (
                      <div className="row" style={{ gap: 6 }}>
                        {leave.map((l) => {
                          const e = maps.empById.get(l.employeeId)
                          return (
                            <span key={l.id} className="chip" title={`${fmt.date(l.startDate)} – ${fmt.date(l.endDate)}`}>
                              <Avatar name={e?.name ?? ''} hue={e?.hue} size="sm" />
                              {e?.name.split(' ')[0]} · {t(`leave.${l.kind}`)}
                            </span>
                          )
                        })}
                      </div>
                    )}
                  </div>

                  <div className="row" style={{ marginTop: 'var(--s4)' }}>
                    <div className="avatar-stack">
                      {members.slice(0, 7).map((m) => (
                        <Avatar key={m.id} name={m.name} hue={m.hue} size="sm" />
                      ))}
                    </div>
                    <Link to={`/people?pod=${pod.id}`} className="btn btn--ghost btn--sm" style={{ marginInlineStart: 'auto' }}>
                      {t('team.title')}
                    </Link>
                  </div>
                </Card>
              </div>
            )
          })}
        </div>
      )}

      <p className="muted" style={{ fontSize: 12 }}>
        {t('pods.workloadHint')}
      </p>
    </div>
  )
}
