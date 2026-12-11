import type { ReactNode } from 'react'

interface Props {
  label: string
  onClick: () => void
  children: ReactNode
  pressed?: boolean
  disabled?: boolean
}

/** A square button with an icon. The label is the tooltip and what screen readers say. */
export function IconButton({ label, onClick, children, pressed, disabled }: Props) {
  return (
    <button className="btn icon-btn" title={label} aria-label={label} aria-pressed={pressed} disabled={disabled} onClick={onClick}>
      {children}
    </button>
  )
}
