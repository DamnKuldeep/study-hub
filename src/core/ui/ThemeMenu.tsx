import { useEffect, useRef, useState } from 'react'
import { THEME_CHOICES, useTheme, type ThemeChoice } from '../theme'
import { Moon, Sun } from './icons'

const LABEL: Record<ThemeChoice, string> = { system: 'Match my computer', light: 'Light', dark: 'Dark', sepia: 'Sepia', midnight: 'Midnight' }
/** Two colours per theme for the little preview dot: paper and ink. */
const SWATCH: Record<ThemeChoice, [string, string]> = {
  system: ['#f6f5f1', '#0f1412'], light: ['#f6f5f1', '#2a6b5a'], dark: ['#0f1412', '#6fdcb8'], sepia: ['#f3ead9', '#9a4f1d'], midnight: ['#0b1020', '#8ab4ff'],
}

/** A small button for the corner of every page: pick how the app looks. */
export function ThemeMenu() {
  const { choice, shown, set } = useTheme()
  const [open, setOpen] = useState(false)
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!open) return
    const close = (e: MouseEvent) => !box.current?.contains(e.target as Node) && setOpen(false)
    const esc = (e: KeyboardEvent) => e.key === 'Escape' && setOpen(false)
    window.addEventListener('mousedown', close)
    window.addEventListener('keydown', esc)
    return () => { window.removeEventListener('mousedown', close); window.removeEventListener('keydown', esc) }
  }, [open])
  return (
    <div className="theme-menu" ref={box}>
      <button className="btn ghost icon" aria-label="Change theme" aria-expanded={open} title="Change theme" onClick={() => setOpen(!open)}>
        {shown === 'dark' ? <Moon /> : <Sun />}
      </button>
      {open && (
        <div className="card theme-pop" role="menu" aria-label="Theme">
          {THEME_CHOICES.map((t) => (
            <button key={t} role="menuitemradio" aria-checked={choice === t} className={choice === t ? 'on' : ''} onClick={() => { set(t); setOpen(false) }}>
              <span className="swatch-pair" aria-hidden="true" style={{ background: `linear-gradient(135deg, ${SWATCH[t][0]} 50%, ${SWATCH[t][1]} 50%)` }} />
              <span>{LABEL[t]}</span>
              {choice === t && <span className="theme-check" aria-hidden="true">✓</span>}
            </button>
          ))}
        </div>
      )}
    </div>
  )
}
