import { createContext, useContext, useEffect, useMemo, useState } from 'react'
import type { ReactNode } from 'react'
import { IntlProvider, useIntl } from 'react-intl'
import en from './i18n/en.json'
import hi from './i18n/hi.json'
import ar from './i18n/ar.json'
import { getStoredLocale, setStoredLocale } from './api'

export type Locale = 'en' | 'hi' | 'ar'

export const LOCALES: { code: Locale; label: string; dir: 'ltr' | 'rtl' }[] = [
  { code: 'en', label: 'English', dir: 'ltr' },
  { code: 'hi', label: 'हिन्दी', dir: 'ltr' },
  { code: 'ar', label: 'العربية', dir: 'rtl' },
]

const catalogs: Record<Locale, Record<string, string>> = { en, hi, ar }

interface LocaleCtx {
  locale: Locale
  setLocale: (l: Locale) => void
}
const Ctx = createContext<LocaleCtx>({ locale: 'en', setLocale: () => {} })

export function I18nProvider({ children }: { children: ReactNode }) {
  const initial = (getStoredLocale() as Locale) || 'en'
  const [locale, setLocaleState] = useState<Locale>(catalogs[initial] ? initial : 'en')

  useEffect(() => {
    document.documentElement.lang = locale
    document.documentElement.dir = LOCALES.find((l) => l.code === locale)?.dir ?? 'ltr'
  }, [locale])

  const setLocale = (l: Locale) => {
    setLocaleState(l)
    setStoredLocale(l)
  }

  const value = useMemo(() => ({ locale, setLocale }), [locale])
  return (
    <Ctx.Provider value={value}>
      <IntlProvider locale={locale} messages={catalogs[locale]} defaultLocale="en">
        {children}
      </IntlProvider>
    </Ctx.Provider>
  )
}

export function useLocale() {
  return useContext(Ctx)
}

export function useT() {
  const intl = useIntl()
  return (id: string, values?: Record<string, string | number>) =>
    intl.formatMessage({ id }, values as never)
}

export function useFmt() {
  const intl = useIntl()
  return {
    date: (iso: string, opts?: Intl.DateTimeFormatOptions) =>
      intl.formatDate(new Date(`${iso}T00:00:00`), opts ?? { day: 'numeric', month: 'short' }),
    dateLong: (iso: string) =>
      intl.formatDate(new Date(`${iso}T00:00:00`), {
        weekday: 'long',
        day: 'numeric',
        month: 'long',
      }),
    month: (iso: string) =>
      intl.formatDate(new Date(`${iso.slice(0, 7)}-01T00:00:00`), {
        month: 'long',
        year: 'numeric',
      }),
    num: (n: number, opts?: Parameters<typeof intl.formatNumber>[1]) =>
      intl.formatNumber(n, opts),
    pct: (n: number) => intl.formatNumber(n / 100, { style: 'percent', maximumFractionDigits: 1 }),
    time: (iso: string) => intl.formatTime(new Date(iso.replace(' ', 'T') + 'Z'), { hour: '2-digit', minute: '2-digit' }),
  }
}
