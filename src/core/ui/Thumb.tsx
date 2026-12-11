import type { ReactNode } from 'react'
import { vaultUrl } from '../vault'

/** A small picture with an optional overlay (e.g. a duration). Shows `fallback` until a picture exists. */
export function Thumb({ hash, fallback, children }: { hash: string | null; fallback: ReactNode; children?: ReactNode }) {
  if (!hash) return <>{fallback}</>
  return (
    <span className="thumb">
      <img src={vaultUrl(hash, 'jpg')} alt="" loading="lazy" draggable={false} />
      {children}
    </span>
  )
}
