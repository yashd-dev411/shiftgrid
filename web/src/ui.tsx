import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
} from 'react'
import { createPortal } from 'react-dom'
import type {
  ButtonHTMLAttributes,
  InputHTMLAttributes,
  ReactNode,
  SelectHTMLAttributes,
  TextareaHTMLAttributes,
} from 'react'
import { AlertTriangle, CheckCircle2, Info, Inbox, X } from 'lucide-react'
import { useT } from './i18n'

export function cx(...parts: (string | false | null | undefined)[]) {
  return parts.filter(Boolean).join(' ')
}

/* ------------------------------------------------------------------ buttons */

type Variant = 'primary' | 'accent' | 'ghost' | 'quiet' | 'danger'

export function Button({
  variant,
  size,
  icon,
  loading,
  className,
  children,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: Variant
  size?: 'sm'
  icon?: ReactNode
  loading?: boolean
}) {
  return (
    <button
      type="button"
      className={cx(
        'btn',
        variant && `btn--${variant}`,
        size === 'sm' && 'btn--sm',
        !children && !!icon && 'btn--icon',
        className,
      )}
      disabled={rest.disabled || loading}
      {...rest}
    >
      {loading ? <span className="spinner" aria-hidden /> : icon}
      {children}
    </button>
  )
}

export function IconButton({
  label,
  children,
  className,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { label: string }) {
  return (
    <button type="button" className={cx('iconbtn', className)} aria-label={label} {...rest}>
      {children}
    </button>
  )
}

/* ------------------------------------------------------------------ surfaces */

export function Card({
  title,
  hint,
  actions,
  flush,
  className,
  children,
}: {
  title?: ReactNode
  hint?: ReactNode
  actions?: ReactNode
  flush?: boolean
  className?: string
  children: ReactNode
}) {
  return (
    <section className={cx('card', className)}>
      {(title || actions) && (
        <header className="card__head">
          <div>
            {title && <h2 className="card__title">{title}</h2>}
            {hint && <p className="card__hint">{hint}</p>}
          </div>
          {actions && <div className="row">{actions}</div>}
        </header>
      )}
      <div className={cx('card__body', flush && 'card__body--flush')}>{children}</div>
    </section>
  )
}

export function Stat({
  label,
  value,
  foot,
  tone,
}: {
  label: ReactNode
  value: ReactNode
  foot?: ReactNode
  tone?: 'ok' | 'warn' | 'danger' | 'accent'
}) {
  return (
    <div className="stat" data-tone={tone}>
      <div className="stat__label">{label}</div>
      <div className="stat__value">{value}</div>
      {foot && <div className="stat__foot">{foot}</div>}
    </div>
  )
}

export function Badge({
  tone,
  children,
  ghost,
}: {
  tone?: 'ok' | 'warn' | 'danger' | 'info' | 'accent' | 'violet' | 'ghost'
  ghost?: boolean
  children: ReactNode
}) {
  return <span className={cx('badge', tone && `badge--${tone}`, ghost && 'badge--ghost')}>{children}</span>
}

/* --------------------------------------------------------------- coverage ribbon */

export interface RibbonDay {
  date: string
  tone: 'ok' | 'warn' | 'danger' | 'closed' | 'partial'
  title: string
}

export function Ribbon({ days, today }: { days: RibbonDay[]; today?: string }) {
  return (
    <div className="ribbon" role="list">
      {days.map((d) => (
        <div
          key={d.date}
          role="listitem"
          className={cx('ribbon__cell', d.date === today && 'is-today')}
          data-tone={d.tone}
          title={d.title}
        >
          {Number(d.date.slice(8))}
        </div>
      ))}
    </div>
  )
}

/* ------------------------------------------------------------------ forms */

export function Field({
  label,
  hint,
  children,
  className,
}: {
  label: ReactNode
  hint?: ReactNode
  children: ReactNode
  className?: string
}) {
  return (
    <label className={cx('field', className)}>
      <span className="field__label">{label}</span>
      {children}
      {hint && <span className="field__hint">{hint}</span>}
    </label>
  )
}

export function Input(props: InputHTMLAttributes<HTMLInputElement>) {
  return <input {...props} className={cx('input', props.className)} />
}

export function Select(props: SelectHTMLAttributes<HTMLSelectElement>) {
  return <select {...props} className={cx('select', props.className)} />
}

export function Textarea(props: TextareaHTMLAttributes<HTMLTextAreaElement>) {
  return <textarea {...props} className={cx('textarea', props.className)} />
}

export function Tabs({
  tabs,
  active,
  onChange,
}: {
  tabs: { id: string; label: ReactNode; count?: number }[]
  active: string
  onChange: (id: string) => void
}) {
  return (
    <div className="tabs" role="tablist">
      {tabs.map((tab) => (
        <button
          key={tab.id}
          role="tab"
          aria-selected={tab.id === active}
          className={cx('tab', tab.id === active && 'is-active')}
          onClick={() => onChange(tab.id)}
        >
          {tab.label}
          {typeof tab.count === 'number' && (
            <span className="num" style={{ marginInlineStart: 6, opacity: 0.6 }}>
              {tab.count}
            </span>
          )}
        </button>
      ))}
    </div>
  )
}

/* ------------------------------------------------------------------ overlays */

function useDismiss(open: boolean, onClose?: () => void) {
  const panel = useRef<HTMLDivElement>(null)
  const restore = useRef<HTMLElement | null>(null)

  useEffect(() => {
    if (!open) return
    restore.current = document.activeElement as HTMLElement | null
    const node = panel.current
    const focusable = node?.querySelector<HTMLElement>(
      'input, select, textarea, button:not([data-skip]), [tabindex]:not([tabindex="-1"])',
    )
    focusable?.focus()
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation()
        onClose?.()
      }
    }
    document.addEventListener('keydown', onKey)
    const overflow = document.body.style.overflow
    document.body.style.overflow = 'hidden'
    return () => {
      document.removeEventListener('keydown', onKey)
      document.body.style.overflow = overflow
      restore.current?.focus?.()
    }
  }, [open, onClose])

  return panel
}

export function Modal({
  open,
  title,
  subtitle,
  onClose,
  children,
  footer,
}: {
  open: boolean
  title: ReactNode
  subtitle?: ReactNode
  onClose: () => void
  children: ReactNode
  footer?: ReactNode
}) {
  const t = useT()
  const panel = useDismiss(open, onClose)
  if (!open) return null
  return createPortal(
    <div className="modal" role="dialog" aria-modal="true" aria-label={typeof title === 'string' ? title : undefined}>
      <button className="modal__backdrop" data-skip aria-label={t('aria.close')} onClick={onClose} />
      <div className="modal__panel" ref={panel}>
        <header className="modal__head">
          <div>
            <h2>{title}</h2>
            {subtitle && <p>{subtitle}</p>}
          </div>
          <IconButton label={t('aria.close')} onClick={onClose} data-skip>
            <X size={18} />
          </IconButton>
        </header>
        <div className="modal__body">{children}</div>
        {footer && <footer className="modal__foot">{footer}</footer>}
      </div>
    </div>,
    document.body,
  )
}

export function Drawer({
  open,
  title,
  subtitle,
  onClose,
  children,
  footer,
}: {
  open: boolean
  title: ReactNode
  subtitle?: ReactNode
  onClose: () => void
  children: ReactNode
  footer?: ReactNode
}) {
  const t = useT()
  const panel = useDismiss(open, onClose)
  if (!open) return null
  return createPortal(
    <div className="drawer" role="dialog" aria-modal="true">
      <button className="drawer__backdrop" data-skip aria-label={t('aria.close')} onClick={onClose} />
      <div className="drawer__panel" ref={panel}>
        <header className="drawer__head">
          <div>
            <h2>{title}</h2>
            {subtitle && <p>{subtitle}</p>}
          </div>
          <IconButton label={t('aria.close')} onClick={onClose} data-skip>
            <X size={18} />
          </IconButton>
        </header>
        <div className="drawer__body">{children}</div>
        {footer && <footer className="drawer__foot">{footer}</footer>}
      </div>
    </div>,
    document.body,
  )
}

/* ------------------------------------------------------------------ toasts */

type Toast = { id: number; message: string; tone: 'ok' | 'error' }

const ToastCtx = createContext<{ push: (message: string, tone?: 'ok' | 'error') => void }>({
  push: () => {},
})

export function ToastProvider({ children }: { children: ReactNode }) {
  const [items, setItems] = useState<Toast[]>([])
  const idRef = useRef(0)

  const push = useCallback((message: string, tone: 'ok' | 'error' = 'ok') => {
    const id = ++idRef.current
    setItems((prev) => [...prev.slice(-2), { id, message, tone }])
    window.setTimeout(() => setItems((prev) => prev.filter((x) => x.id !== id)), 3600)
  }, [])

  return (
    <ToastCtx.Provider value={{ push }}>
      {children}
      <div className="toasts" aria-live="polite">
        {items.map((item) => (
          <div key={item.id} className="toast" data-tone={item.tone === 'error' ? 'error' : 'ok'}>
            {item.tone === 'error' ? <AlertTriangle size={15} /> : <CheckCircle2 size={15} />}
            <span>{item.message}</span>
          </div>
        ))}
      </div>
    </ToastCtx.Provider>
  )
}

export function useToast() {
  return useContext(ToastCtx)
}

export function useAction() {
  const toast = useToast()
  const t = useT()
  const [busy, setBusy] = useState(false)

  const run = useCallback(
    async (fn: () => Promise<unknown>, success?: string) => {
      setBusy(true)
      try {
        await fn()
        if (success) toast.push(success)
        return true
      } catch (err) {
        toast.push(t('common.error', { message: (err as Error).message }), 'error')
        return false
      } finally {
        setBusy(false)
      }
    },
    [toast, t],
  )

  return { busy, run }
}

/* ------------------------------------------------------------------ display */

export function Avatar({ name, hue, size }: { name: string; hue?: number; size?: 'sm' | 'lg' }) {
  const initials = name
    .split(/\s+/)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase() ?? '')
    .join('')
  return (
    <span
      className={cx('avatar', size && `avatar--${size}`)}
      style={{ ['--hue' as string]: hue ?? 30 }}
      aria-hidden
    >
      {initials}
    </span>
  )
}

export function Empty({
  title,
  body,
  action,
  icon,
}: {
  title: ReactNode
  body?: ReactNode
  action?: ReactNode
  icon?: ReactNode
}) {
  return (
    <div className="empty">
      {icon ?? <Inbox size={26} />}
      <div className="empty__title">{title}</div>
      {body && <div className="empty__body">{body}</div>}
      {action}
    </div>
  )
}

export function Skeleton({ lines = 3 }: { lines?: number }) {
  return (
    <div className="stack" aria-hidden>
      {Array.from({ length: lines }, (_, i) => (
        <div key={i} className="skeleton" style={{ width: `${88 - i * 12}%` }} />
      ))}
    </div>
  )
}

export function StatusIcon({ tone }: { tone: 'ok' | 'warn' | 'info' }) {
  if (tone === 'ok') return <CheckCircle2 size={14} />
  if (tone === 'warn') return <AlertTriangle size={14} />
  return <Info size={14} />
}

export function Progress({ value, tone }: { value: number; tone?: 'ok' | 'warn' | 'danger' }) {
  const clamped = Math.max(0, Math.min(100, value))
  return (
    <div
      className="meter"
      role="progressbar"
      aria-valuenow={Math.round(clamped)}
      aria-valuemin={0}
      aria-valuemax={100}
    >
      <div className="meter__bar" data-tone={tone} style={{ width: `${clamped}%` }} />
    </div>
  )
}

export function useStableId(prefix: string) {
  const id = useId()
  return `${prefix}-${id.replace(/[^a-zA-Z0-9-]/g, '')}`
}
