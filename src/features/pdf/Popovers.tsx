import { useEffect, useRef, useState } from 'react'
import type { Annotation } from '../../core/types'
import { PALETTE } from './geometry'

interface At { x: number; y: number }

/** Places a small floating box near a screen point, kept inside the window. */
function Floating({ at, onClose, children }: { at: At; onClose: () => void; children: React.ReactNode }) {
  const ref = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const down = (e: PointerEvent) => !ref.current?.contains(e.target as Node) && onClose()
    const key = (e: KeyboardEvent) => e.key === 'Escape' && onClose()
    // Wait a tick so the click that opened this box doesn't close it.
    const t = setTimeout(() => window.addEventListener('pointerdown', down), 0)
    window.addEventListener('keydown', key)
    return () => { clearTimeout(t); window.removeEventListener('pointerdown', down); window.removeEventListener('keydown', key) }
  }, [onClose])
  const left = Math.max(8, Math.min(at.x - 20, window.innerWidth - 300))
  const top = at.y + 240 > window.innerHeight ? Math.max(8, at.y - 220) : at.y + 14
  return <div ref={ref} className="pdf-pop" style={{ left, top }}>{children}</div>
}

export function Swatches({ value, onPick }: { value?: string; onPick: (c: string) => void }) {
  return (
    <div className="swatch-row">
      {PALETTE.map((c) => (
        <button key={c} className={`swatch-dot${c === value ? ' on' : ''}`} style={{ background: c }} aria-label={`Colour ${c}`} onClick={() => onPick(c)} />
      ))}
    </div>
  )
}

/** Appears after selecting text: pick a colour to highlight, add a comment, or copy. */
export function SelectionPopover({ at, onPick, onComment, onCopy, onClose }: {
  at: At; onPick: (color: string) => void; onComment: () => void; onCopy: () => void; onClose: () => void
}) {
  return (
    <Floating at={at} onClose={onClose}>
      <Swatches onPick={onPick} />
      <div className="row">
        <button className="btn" onClick={onComment}>Add comment</button>
        <button className="btn" onClick={onCopy}>Copy</button>
      </div>
    </Floating>
  )
}

/** An open mark: change its colour, write (or edit) its text, or delete it. */
export function MarkPopover({ mark, initial, at, onColor, onSave, onDelete, onClose }: {
  mark: Annotation
  /** The editable text: a comment for highlights and pen strokes, the words themselves for a text note. */
  initial: string
  at: At
  onColor: (c: string) => void
  onSave: (text: string) => void
  onDelete: () => void
  onClose: () => void
}) {
  const [text, setText] = useState(initial)
  const isText = mark.kind === 'text'
  const changed = text.trim() !== initial
  return (
    <Floating at={at} onClose={onClose}>
      <Swatches value={mark.color} onPick={onColor} />
      <textarea
        className="input" rows={3} autoFocus placeholder={isText ? 'Text' : 'Add a comment'} value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => (e.ctrlKey || e.metaKey) && e.key === 'Enter' && changed && (!isText || text.trim()) && onSave(text)}
      />
      <div className="row" style={{ justifyContent: 'space-between' }}>
        <button className="btn danger" onClick={onDelete}>Delete</button>
        <button className="btn primary" disabled={!changed || (isText && !text.trim())} onClick={() => onSave(text)}>{isText ? 'Save text' : 'Save comment'}</button>
      </div>
    </Floating>
  )
}
