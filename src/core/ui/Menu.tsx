import { useEffect, useRef, useState, type ReactNode } from 'react'
import { MoreIcon } from './icons'

export interface MenuItem { label: string; onClick: () => void; danger?: boolean; icon?: ReactNode; /** Draws a thin line above this item. */ divider?: boolean }

/** A "⋯" button that opens a small menu. */
export function Menu({ items, label = 'More actions', text, icon, primary, stop, up }: { items: MenuItem[]; label?: string; /** A word on the button instead of "⋯". */ text?: string; icon?: ReactNode; primary?: boolean; /** Keep clicks from reaching a clickable row underneath. */ stop?: boolean; /** Open upwards, for menus near the bottom of a panel. */ up?: boolean }) {
  const [open, setOpen] = useState(false)
  const ref = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (!open) return
    const close = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false)
    const esc = (e: KeyboardEvent) => e.key === 'Escape' && setOpen(false)
    window.addEventListener('mousedown', close)
    window.addEventListener('keydown', esc)
    return () => { window.removeEventListener('mousedown', close); window.removeEventListener('keydown', esc) }
  }, [open])

  return (
    <div ref={ref} className="menu-root" onClick={stop ? (e) => e.stopPropagation() : undefined}>
      {text
        ? <button className={`btn${primary ? ' primary' : ''}`} aria-label={label} aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}>{icon}{text} <span aria-hidden="true">▾</span></button>
        : <button className="btn ghost icon" aria-label={label} title={label} aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}><MoreIcon /></button>}
      {open && (
        <div className={`card menu${up ? ' up' : ''}`} role="menu">
          {items.map((it) => (
            <button
              key={it.label}
              role="menuitem"
              className={`${it.danger ? 'danger' : ''}${it.divider ? ' divider' : ''}`}
              onClick={() => {
                setOpen(false)
                it.onClick()
              }}
            >
              {it.icon && <span className="menu-ico" aria-hidden="true">{it.icon}</span>}
              <span>{it.label}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  )
}
