import { useState } from 'react'
import { useTheme, type ThemeChoice } from '../../core/theme'
import { currentZoom, setZoom, ZOOM_STEPS } from '../../core/zoom'
import { AiCard } from './AiCard'
import { WebCard } from './WebCard'
import { KeyField } from './KeyField'
import { KnowledgeCard } from './KnowledgeCard'
import { TranscriptionCard } from './TranscriptionCard'
import { DataCard } from './DataCard'
import { NameCard } from './NameCard'
import { Doodle } from '../../core/ui/Doodles'

const THEMES: { id: ThemeChoice; label: string }[] = [
  { id: 'system', label: 'Match my computer' },
  { id: 'light', label: 'Light' },
  { id: 'dark', label: 'Dark' },
  { id: 'sepia', label: 'Sepia' },
  { id: 'midnight', label: 'Midnight' },
]

function AppearanceCard() {
  const choice = useTheme((s) => s.choice)
  const set = useTheme((s) => s.set)
  const [zoom, setZoomState] = useState(currentZoom())
  return (
    <section className="card settings-card" id="settings-look">
      <h2>Appearance</h2>
      <h3 style={{ marginTop: 0 }}>Theme</h3>
      <div className="seg" role="group" aria-label="Theme">
        {THEMES.map((t) => <button key={t.id} aria-pressed={choice === t.id} onClick={() => set(t.id)}>{t.label}</button>)}
      </div>
      <h3>Interface size</h3>
      <div className="seg" role="group" aria-label="Interface size">
        {ZOOM_STEPS.map((z) => (
          <button key={z} aria-pressed={Math.abs(zoom - z) < 0.01} onClick={async () => setZoomState(await setZoom(z))}>{Math.round(z * 100)}%</button>
        ))}
      </div>
      <p className="hint">Shortcut: Ctrl+Shift+Plus, Ctrl+Shift+Minus, and Ctrl+Shift+0 to reset.</p>
    </section>
  )
}

const jump = (id: string) => document.getElementById(id)?.scrollIntoView({ behavior: window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth', block: 'start' })

export function SettingsView() {
  return (
    <section className="view">
      <header className="view-head"><h1>Settings</h1><span className="view-doodle" aria-hidden="true"><Doodle name="bulb" size={72} /></span></header>
      <nav className="settings-nav" aria-label="Jump to">
        {[['settings-ai', 'AI answers'], ['settings-services', 'Search and services'], ['settings-look', 'Appearance'], ['settings-data', 'Your data']].map(([id, label]) => (
          <button key={id} className="btn ghost" onClick={() => jump(id)}>{label}</button>
        ))}
      </nav>
      <NameCard />
      <AiCard />
      <h2 className="settings-group" id="settings-services">Search and services</h2>
      <WebCard />
      <section className="card settings-card">
        <h2>YouTube</h2>
        <KeyField name="youtube_api_key" label="YouTube API key" hint="Used to read playlist titles and lengths and to check playlists for new videos. Kept in your system's credential store." />
      </section>
      <KnowledgeCard />
      <TranscriptionCard />
      <AppearanceCard />
      <DataCard />
    </section>
  )
}
