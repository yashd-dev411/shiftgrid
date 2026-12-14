import '@fontsource-variable/inter'
import '@fontsource/instrument-serif/400.css'
import '@fontsource-variable/jetbrains-mono'
import './styles.css'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { BrowserRouter } from 'react-router-dom'
import { I18nProvider } from './i18n'
import { ToastProvider } from './ui'
import { DataProvider } from './data'
import App from './App'

async function boot() {
  try {
    const config = await fetch('/api/config')
    if (config.ok) {
      const { demoReset } = (await config.json()) as { demoReset?: boolean }
      if (demoReset) await fetch('/api/demo/reset', { method: 'POST' })
    }
  } catch {
    // Offline or static preview: render whatever the app can load.
  }
  createRoot(document.getElementById('root')!).render(
    <StrictMode>
      <I18nProvider>
        <ToastProvider>
          <BrowserRouter>
            <DataProvider>
              <App />
            </DataProvider>
          </BrowserRouter>
        </ToastProvider>
      </I18nProvider>
    </StrictMode>,
  )
}

void boot()
