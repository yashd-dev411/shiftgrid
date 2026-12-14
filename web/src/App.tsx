import { useEffect, useState } from 'react'
import { NavLink, Outlet, Route, Routes, useLocation } from 'react-router-dom'
import {
  Bell,
  CalendarDays,
  ChevronLeft,
  ChevronRight,
  GitPullRequestArrow,
  Globe2,
  LayoutDashboard,
  Menu,
  Settings2,
  ShieldCheck,
  Tag,
  TriangleAlert,
  UserRound,
  Users,
} from 'lucide-react'
import { LOCALES, useFmt, useLocale, useT } from './i18n'
import { useData } from './data'
import { Avatar, Button, Empty, IconButton, Skeleton } from './ui'
import Overview from './pages/Overview'
import RosterPage from './pages/Roster'
import BrandsPage from './pages/Brands'
import PodsPage from './pages/Pods'
import TeamPage from './pages/Team'
import PersonPage from './pages/Person'
import ConflictsPage from './pages/Conflicts'
import PlansPage from './pages/Plans'
import SetupPage from './pages/Setup'

const OPERATE = [
  { to: '/', key: 'nav.overview', icon: LayoutDashboard, end: true },
  { to: '/roster', key: 'nav.roster', icon: CalendarDays },
  { to: '/brands', key: 'nav.brands', icon: Tag },
  { to: '/pods', key: 'nav.pods', icon: Users },
  { to: '/people', key: 'nav.team', icon: UserRound },
  { to: '/conflicts', key: 'nav.conflicts', icon: TriangleAlert },
]

const CONFIGURE = [
  { to: '/plans', key: 'nav.plans', icon: GitPullRequestArrow },
  { to: '/setup', key: 'nav.setup', icon: Settings2 },
]

function Shell() {
  const t = useT()
  const fmt = useFmt()
  const { locale, setLocale } = useLocale()
  const { org, month, setMonth, detail, actor, setActorId, events, loading, error } = useData()
  const [menu, setMenu] = useState(false)
  const [bell, setBell] = useState(false)
  const location = useLocation()

  useEffect(() => {
    setMenu(false)
    setBell(false)
    window.scrollTo({ top: 0 })
  }, [location.pathname, month])

  const issues = detail?.issues.filter((i) => i.severity !== 'info').length ?? 0
  const pending = org?.leaves.filter((l) => l.status === 'pending').length ?? 0
  const monthIndex = org?.months.indexOf(month) ?? -1
  const prevMonth = monthIndex > 0 ? org?.months[monthIndex - 1] : undefined
  const nextMonth =
    org && monthIndex >= 0 && monthIndex < org.months.length - 1
      ? org.months[monthIndex + 1]
      : undefined

  return (
    <div className="app-shell">
      <aside className={menu ? 'sidebar is-open' : 'sidebar'} aria-label={t('top.menu')}>
        <NavLink to="/" className="sidebar__brand">
          <span className="brandmark">
            <span className="wordmark">{t('app.name')}</span>
          </span>
          <span className="brand-sub">{t('app.subtitle')}</span>
        </NavLink>

        <nav className="nav">
          <div className="nav-group">
            <div className="nav-group__title">{t('nav.section.operate')}</div>
            {OPERATE.map((item) => (
              <NavLink
                key={item.to}
                to={item.to}
                end={item.end}
                className={({ isActive }) => `nav-link${isActive ? ' is-active' : ''}`}
              >
                <item.icon size={17} strokeWidth={1.8} />
                <span>{t(item.key)}</span>
                {item.key === 'nav.conflicts' && issues > 0 && (
                  <span className="nav-count">{fmt.num(issues)}</span>
                )}
              </NavLink>
            ))}
          </div>
          <div className="nav-group">
            <div className="nav-group__title">{t('nav.section.configure')}</div>
            {CONFIGURE.map((item) => (
              <NavLink
                key={item.to}
                to={item.to}
                className={({ isActive }) => `nav-link${isActive ? ' is-active' : ''}`}
              >
                <item.icon size={17} strokeWidth={1.8} />
                <span>{t(item.key)}</span>
                {item.key === 'nav.plans' && pending > 0 && (
                  <span className="nav-count">{fmt.num(pending)}</span>
                )}
              </NavLink>
            ))}
          </div>
        </nav>

        <div className="sidebar__foot">
          <span>
            <b>{org ? fmt.num(org.employees.length) : '—'}</b> {t('common.people')} ·{' '}
            <b>{org ? fmt.num(org.brands.length) : '—'}</b> {t('common.brands')}
          </span>
          <span>{t('app.tagline')}</span>
        </div>
      </aside>

      {menu && <button className="scrim" aria-label={t('aria.closeMenu')} onClick={() => setMenu(false)} />}

      <div className="main">
        <header className="topbar">
          <IconButton className="menu-toggle" label={menu ? t('aria.closeMenu') : t('aria.menu')} onClick={() => setMenu((v) => !v)}>
            <Menu size={19} />
          </IconButton>

          <div className="topbar__left">
            <div className="monthpick">
              <IconButton
                label={t('aria.previousMonth')}
                disabled={!prevMonth}
                onClick={() => prevMonth && setMonth(prevMonth)}
              >
                <ChevronLeft size={16} />
              </IconButton>
              <span lang="en" dir="ltr">
                <label className="sr-only" htmlFor="month">
                  {t('top.month')}
                </label>
                <select
                  id="month"
                  className="select select--inline mono"
                  value={month}
                  onChange={(e) => setMonth(e.target.value)}
                  style={{ border: 0, background: 'transparent', minHeight: 32, paddingInline: 4 }}
                >
                  {org?.months.map((m) => (
                    <option key={m} value={m}>
                      {fmt.month(m)}
                    </option>
                  ))}
                </select>
              </span>
              <IconButton
                label={t('aria.nextMonth')}
                disabled={!nextMonth}
                onClick={() => nextMonth && setMonth(nextMonth)}
              >
                <ChevronRight size={16} />
              </IconButton>
            </div>
            <span className="topbar__divider" aria-hidden />
            <span className="badge badge--ghost">
              <ShieldCheck size={13} />
              {detail?.roster.status
                ? t(`roster_status.${detail.roster.status}`)
                : t('overview.noRoster')}
            </span>
          </div>

          <div className="topbar__right">
            <div className="popover-wrap">
              <IconButton
                label={t('aria.notifications')}
                aria-expanded={bell}
                aria-pressed={bell}
                onClick={() => setBell((v) => !v)}
              >
                <Bell size={18} />
              </IconButton>
              {bell && (
                <div className="popover" role="dialog" aria-label={t('notif.title')}>
                  <div className="popover__head">
                    <span>{t('notif.title')}</span>
                    <small>{t('notif.sub')}</small>
                  </div>
                  {events.length === 0 && <div className="popover__empty">{t('notif.empty')}</div>}
                  {events.slice(0, 8).map((e) => (
                    <div key={e.id} className="popover__item">
                      <b>{e.actor}</b> · {e.message}
                      <div className="muted mono" style={{ fontSize: 10, marginTop: 2 }}>
                        {fmt.time(e.createdAt)}
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <span className="topbar__divider" aria-hidden />

            <label className="lang">
              <Globe2 size={16} aria-hidden />
              <span className="sr-only">{t('top.language')}</span>
              <select
                className="select select--inline"
                value={locale}
                onChange={(e) => setLocale(e.target.value as typeof locale)}
              >
                {LOCALES.map((l) => (
                  <option key={l.code} value={l.code}>
                    {t(`lang.${l.code}`)}
                  </option>
                ))}
              </select>
            </label>

            {actor && (
              <label className="persona">
                <Avatar name={actor.name} hue={24} size="sm" />
                <span className="persona__text">
                  <span className="sr-only">{t('top.persona')}</span>
                  <select
                    className="select select--inline"
                    value={actor.id}
                    onChange={(e) => setActorId(Number(e.target.value))}
                    style={{ border: 0, background: 'transparent', paddingInline: 2, minHeight: 30 }}
                  >
                    {org?.personas.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.name} · {t(`role.${p.role}`)}
                      </option>
                    ))}
                  </select>
                  <span className="persona__role">
                    {t('top.signedIn')} · {t(`role.${actor.role}`)}
                  </span>
                </span>
              </label>
            )}
          </div>
        </header>

        <main className="content" id="main">
          {loading ? (
            <div className="stack">
              <Skeleton lines={2} />
              <div className="statgrid">
                <div className="skeleton skeleton--card" />
                <div className="skeleton skeleton--card" />
                <div className="skeleton skeleton--card" />
              </div>
              <Skeleton lines={6} />
            </div>
          ) : error ? (
            <Empty
              title={t('common.error', { message: '' })}
              body={error}
              action={
                <Button variant="primary" onClick={() => window.location.reload()}>
                  {t('actions.retry')}
                </Button>
              }
            />
          ) : (
            <Outlet />
          )}
        </main>
      </div>
    </div>
  )
}

function NotFound() {
  const t = useT()
  return (
    <Empty
      title="404"
      body={t('common.empty')}
      action={
        <Button variant="primary" onClick={() => (window.location.href = '/')}>
          {t('actions.back')}
        </Button>
      }
    />
  )
}

export default function App() {
  return (
    <Routes>
      <Route element={<Shell />}>
        <Route index element={<Overview />} />
        <Route path="roster" element={<RosterPage />} />
        <Route path="brands" element={<BrandsPage />} />
        <Route path="pods" element={<PodsPage />} />
        <Route path="people" element={<TeamPage />} />
        <Route path="person/:id" element={<PersonPage />} />
        <Route path="conflicts" element={<ConflictsPage />} />
        <Route path="plans" element={<PlansPage />} />
        <Route path="setup" element={<SetupPage />} />
        <Route path="*" element={<NotFound />} />
      </Route>
    </Routes>
  )
}
