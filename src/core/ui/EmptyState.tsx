import type { ReactNode } from 'react'
import { Doodle, type DoodleName } from './Doodles'

/** What a screen shows when it has nothing yet: what goes here, and the one thing to do about it. */
export function EmptyState({ icon, doodle, title, children, action }: { icon?: ReactNode; doodle?: DoodleName; title: string; children?: ReactNode; action?: ReactNode }) {
  return (
    <div className="empty-state" role="status">
      {doodle ? <span className="empty-doodle" aria-hidden="true"><Doodle name={doodle} size={104} /></span> : <span className="empty-icon" aria-hidden="true">{icon}</span>}
      <h2>{title}</h2>
      {children && <p>{children}</p>}
      {action && <div className="empty-action">{action}</div>}
    </div>
  )
}

/** A grey shape that shimmers while the real thing loads, so the page doesn't jump when it arrives. */
export function Skeleton({ lines = 3, tall = false }: { lines?: number; tall?: boolean }) {
  return (
    <div className="skeleton-block" aria-busy="true" aria-label="Loading">
      {tall && <div className="skeleton skeleton-tall" />}
      {Array.from({ length: lines }, (_, i) => <div key={i} className="skeleton skeleton-line" style={{ width: `${92 - i * 14}%` }} />)}
    </div>
  )
}
