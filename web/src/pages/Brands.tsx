import { useMemo, useState } from 'react'
import { Link } from 'react-router-dom'
import { ArrowUpRight, Plus, Search } from 'lucide-react'
import { useData } from '../data'
import { useFmt, useT } from '../i18n'
import { Avatar, Badge, Card, Empty, Input, Progress, cx } from '../ui'
import {
  calendarClosed,
  coverageMap,
  holidayOn,
  isWeekend,
  monthDays,
  pctTone,
  useMaps,
} from '../lib'

export default function BrandsPage() {
  const t = useT()
  const fmt = useFmt()
  const { org, detail, month, today } = useData()
  const maps = useMaps()
  const [selected, setSelected] = useState<number | null>(null)
  const [search, setSearch] = useState('')

  const days = useMemo(() => monthDays(month || `${today.slice(0, 7)}-01`), [month, today])
  const coverage = useMemo(() => coverageMap(detail), [detail])

  const brands = useMemo(
    () =>
      (org?.brands ?? [])
        .filter((b) => (search ? b.name.toLowerCase().includes(search.toLowerCase()) : true))
        .sort((a, b) => a.name.localeCompare(b.name)),
    [org, search],
  )

  const brand = org?.brands.find((b) => b.id === (selected ?? brands[0]?.id))

  const brandCoverage = useMemo(() => {
    if (!brand) return { required: 0, filled: 0, pct: 0 }
    let required = 0
    let filled = 0
    for (const cell of detail?.coverage ?? []) {
      const process = maps.processById.get(cell.processId)
      if (process?.brandId !== brand.id) continue
      required += cell.required
      filled += Math.min(cell.assigned, cell.required)
    }
    return { required, filled, pct: required ? (filled / required) * 100 : 100 }
  }, [brand, detail, maps])

  const brandStaff = useMemo(() => {
    if (!brand || !org) return []
    return org.assignments
      .filter((a) => a.brandId === brand.id)
      .map((a) => ({ assignment: a, employee: maps.empById.get(a.employeeId) }))
      .filter((x) => x.employee)
  }, [brand, org, maps])

  const brandOverrides = useMemo(() => {
    if (!brand || !org) return []
    const ids = new Set(org.processes.filter((p) => p.brandId === brand.id).map((p) => p.id))
    return org.overrides
      .filter((o) => ids.has(o.processId) && o.date.startsWith(month.slice(0, 7)))
      .sort((a, b) => a.date.localeCompare(b.date))
  }, [brand, org, month])

  const brandIssues = useMemo(
    () => (detail?.issues ?? []).filter((i) => i.brandId === brand?.id),
    [detail, brand],
  )

  const closedFor = (date: string, calendar: string) =>
    calendarClosed(calendar, isWeekend(date), Boolean(holidayOn(org, date, brand?.id ?? null, brand?.podId ?? null)))

  return (
    <div className="page">
      <header className="page__head">
        <div>
          <div className="kicker">{t('brands.kicker')}</div>
          <h1 className="page__title">{t('brands.title')}</h1>
          <p className="page__sub">{t('brands.subtitle')}</p>
        </div>
        <div className="page__actions">
          <Link to="/setup" className="btn btn--quiet">
            <Plus size={15} />
            {t('setup.addBrand')}
          </Link>
        </div>
      </header>

      <div className="grid">
        <div className="col-4">
          <Card flush>
            <div style={{ padding: 'var(--s3) var(--s4)', borderBottom: '1px solid var(--line)' }}>
              <div style={{ position: 'relative' }}>
                <Search
                  size={14}
                  aria-hidden
                  style={{ position: 'absolute', insetInlineStart: 10, top: 11, color: 'var(--muted)' }}
                />
                <Input
                  aria-label={t('brands.search')}
                  placeholder={t('brands.search')}
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  style={{ paddingInlineStart: 30 }}
                />
              </div>
            </div>
            <div style={{ maxHeight: 620, overflowY: 'auto' }}>
              {brands.map((b) => {
                const pod = maps.podById.get(b.podId)
                const issues = (detail?.issues ?? []).filter((i) => i.brandId === b.id).length
                const isActive = brand?.id === b.id
                return (
                  <button
                    key={b.id}
                    type="button"
                    onClick={() => setSelected(b.id)}
                    className={cx('plancard')}
                    style={{
                      width: '100%',
                      borderRadius: 0,
                      borderWidth: 0,
                      borderBottomWidth: 1,
                      borderInlineStartWidth: isActive ? 3 : 0,
                      borderInlineStartColor: b.color,
                      boxShadow: 'none',
                      background: isActive ? 'var(--surface-2)' : 'transparent',
                    }}
                  >
                    <div className="plancard__top">
                      <div>
                        <div className="plancard__name">
                          {b.name}{' '}
                          <span className="badge badge--ghost mono" style={{ fontSize: 9 }}>
                            {b.code}
                          </span>
                        </div>
                        <div className="plancard__meta">{pod?.name}</div>
                      </div>
                      {issues > 0 ? (
                        <Badge tone="danger">{fmt.num(issues)}</Badge>
                      ) : (
                        <Badge tone="ok">0</Badge>
                      )}
                    </div>
                    <div className="plancard__meta">{t(`calendar.${b.calendar}`)}</div>
                  </button>
                )
              })}
              {brands.length === 0 && (
                <div className="card__body">
                  <Empty title={t('common.empty')} />
                </div>
              )}
            </div>
          </Card>
        </div>

        <div className="col-8 stack">
          {!brand ? (
            <Empty title={t('brands.select')} />
          ) : (
            <>
              <Card>
                <div className="spread" style={{ alignItems: 'flex-start' }}>
                  <div>
                    <div className="row">
                      <span className="dot" style={{ background: brand.color, width: 10, height: 10 }} />
                      <h2 className="page__title" style={{ fontSize: '1.9rem', marginTop: 0 }}>
                        {brand.name}
                      </h2>
                    </div>
                    <div className="row" style={{ marginTop: 6 }}>
                      <Badge tone="ghost">{brand.code}</Badge>
                      <Badge tone="ghost">{maps.podById.get(brand.podId)?.name}</Badge>
                      <Badge tone="info">{t(`calendar.${brand.calendar}`)}</Badge>
                    </div>
                  </div>
                  <div className="right">
                    <div className="mono" style={{ fontSize: '1.6rem' }}>
                      {fmt.pct(brandCoverage.pct)}
                    </div>
                    <div className="muted" style={{ fontSize: 11 }}>
                      {t('brands.coverageLine', {
                        filled: brandCoverage.filled,
                        required: brandCoverage.required,
                      })}
                    </div>
                    <div style={{ minWidth: 160, marginTop: 6 }}>
                      <Progress value={brandCoverage.pct} tone={pctTone(brandCoverage.pct)} />
                    </div>
                  </div>
                </div>
              </Card>

              <Card
                title={t('brands.processes')}
                hint={t('brands.subtitle')}
                flush
                actions={<Badge tone="ghost">{fmt.num(maps.brandProcesses(brand.id).length)}</Badge>}
              >
                <div className="table-wrap">
                  <table className="table">
                    <thead>
                      <tr>
                        <th>{t('brands.process')}</th>
                        <th>{t('brands.calendar')}</th>
                        <th className="num">{t('brands.minWeekday')}</th>
                        <th className="num">{t('brands.minWeekend')}</th>
                        <th className="num">{t('brands.minHoliday')}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {maps.brandProcesses(brand.id).map((p) => (
                        <tr key={p.id}>
                          <td>
                            <b>{p.name}</b>{' '}
                            <span className="badge badge--ghost mono" style={{ fontSize: 9 }}>
                              {p.code}
                            </span>
                          </td>
                          <td className="muted">
                            {p.calendar ? t(`calendar.${p.calendar}`) : `${t('brands.calendarOverride')}: —`}
                          </td>
                          <td className="num">{fmt.num(p.minWeekday)}</td>
                          <td className="num">{fmt.num(p.minWeekend)}</td>
                          <td className="num">{fmt.num(p.minHoliday)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </Card>

              <Card title={t('brands.coverage')} hint={fmt.month(month)} flush>
                <div style={{ overflowX: 'auto', padding: 'var(--s4) var(--s5)' }}>
                  <div className="heat">
                    <div className="heat__label" />
                    {days.map((d) => (
                      <div
                        key={d}
                        style={{
                          fontSize: 9,
                          textAlign: 'center',
                          color: d === today ? 'var(--accent)' : 'var(--muted)',
                          fontFamily: 'var(--font-mono)',
                        }}
                      >
                        {Number(d.slice(8))}
                      </div>
                    ))}
                    {maps.brandProcesses(brand.id).map((p) => (
                      <FragmentRow
                        key={p.id}
                        label={p.name}
                        brandColor={brand.color}
                        cells={days.map((d) => {
                          const cell = coverage.get(`${p.id}:${d}`)
                          const closed = closedFor(d, p.calendar ?? brand.calendar)
                          const required = cell?.required ?? (closed ? 0 : 1)
                          const assigned = cell?.assigned ?? 0
                          const level = closed || required === 0
                            ? 0
                            : Math.max(1, Math.min(4, Math.ceil((assigned / required) * 4)))
                          return {
                            date: d,
                            level,
                            closed,
                            title: `${p.name} · ${fmt.date(d)} · ${assigned}/${required}`,
                          }
                        })}
                      />
                    ))}
                  </div>
                </div>
                <div className="gridlegend">
                  <span className="legend__item">
                    <span className="swatch" data-tone="ok" /> {t('common.ok')}
                  </span>
                  <span className="legend__item">
                    <span className="swatch" data-tone="closed" /> {t('common.closed')}
                  </span>
                  <span className="legend__item">{t('brands.minWeekday')} / {t('brands.minWeekend')} / {t('brands.minHoliday')}</span>
                </div>
              </Card>

              <div className="grid">
                <div className="col-6">
                  <Card title={t('brands.staff')} flush>
                    {brandStaff.length === 0 ? (
                      <div className="card__body">
                        <Empty title={t('team.noAssignments')} />
                      </div>
                    ) : (
                      <div style={{ padding: 'var(--s2) var(--s4)' }}>
                        {brandStaff.map(({ assignment, employee }) => (
                          <div key={assignment.id} className="event" style={{ alignItems: 'center' }}>
                            <Avatar name={employee!.name} hue={employee!.hue} size="sm" />
                            <div className="event__body" style={{ flex: 1 }}>
                              <Link to={`/person/${employee!.id}`}>{employee!.name}</Link>
                              <div className="muted" style={{ fontSize: 11 }}>
                                {assignment.processId
                                  ? maps.processLabel(assignment.processId)
                                  : t('team.wholeBrand')}
                              </div>
                            </div>
                            {assignment.isPrimary ? (
                              <Badge tone="ok">{t('brands.owner')}</Badge>
                            ) : (
                              <Badge tone="ghost">{t('brands.relief')}</Badge>
                            )}
                          </div>
                        ))}
                      </div>
                    )}
                  </Card>
                </div>
                <div className="col-6">
                  <Card title={t('brands.overrides')} flush>
                    {brandOverrides.length === 0 ? (
                      <div className="card__body muted">{t('brands.noOverrides')}</div>
                    ) : (
                      <div style={{ padding: 'var(--s2) var(--s4)' }}>
                        {brandOverrides.map((o) => (
                          <div key={o.id} className="event">
                            <span className="event__time">{fmt.date(o.date)}</span>
                            <div className="event__body">
                              <b>{maps.processLabel(o.processId)}</b> · {t('setup.minStaff')}{' '}
                              {fmt.num(o.minStaff)}
                              <div className="muted">{o.reason}</div>
                            </div>
                          </div>
                        ))}
                      </div>
                    )}
                  </Card>
                </div>
              </div>

              {brandIssues.length > 0 && (
                <Card
                  title={t('conflicts.title')}
                  actions={
                    <Link to="/conflicts" className="btn btn--ghost btn--sm">
                      {t('actions.view')}
                      <ArrowUpRight size={14} />
                    </Link>
                  }
                  flush
                >
                  <div style={{ padding: 'var(--s2) var(--s4)' }}>
                    {brandIssues.slice(0, 5).map((issue) => (
                      <div key={issue.id} className="event">
                        <span
                          className="dot"
                          style={{
                            marginTop: 6,
                            background: issue.severity === 'critical' ? 'var(--danger)' : 'var(--warn)',
                          }}
                        />
                        <div className="event__body">
                          <b>{issue.title}</b>
                          <div className="muted mono" style={{ fontSize: 10 }}>
                            {issue.date ? fmt.date(issue.date) : ''}
                          </div>
                        </div>
                      </div>
                    ))}
                  </div>
                </Card>
              )}
            </>
          )}
        </div>
      </div>
    </div>
  )
}

function FragmentRow({
  label,
  brandColor,
  cells,
}: {
  label: string
  brandColor: string
  cells: { date: string; level: number; closed: boolean; title: string }[]
}) {
  return (
    <>
      <div className="heat__label" title={label}>
        {label}
      </div>
      {cells.map((cell) => (
        <div
          key={cell.date}
          className="heat__cell"
          data-level={cell.level}
          data-closed={cell.closed}
          style={{ ['--brand' as string]: brandColor }}
          title={cell.title}
        />
      ))}
    </>
  )
}
