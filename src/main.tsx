import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { App } from './app/App'
import { StartupGuard } from './core/ui/StartupGuard'
import { initTheme } from './core/theme'
import { initZoom } from './core/zoom'
import './styles/tokens.css'
import './styles/base.css'
import './styles/components.css'

initTheme()
initZoom()

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <StartupGuard><App /></StartupGuard>
  </StrictMode>,
)
