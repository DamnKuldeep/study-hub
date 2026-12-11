import { ChevronLeft } from './icons'

/** What is left of a collapsed side panel: a slim strip you click to bring it back. */
export function SideRail({ label, onOpen }: { label: string; onOpen: () => void }) {
  return (
    <button className="side-rail" title={`Show ${label.toLowerCase()}`} aria-label={`Show ${label.toLowerCase()}`} onClick={onOpen}>
      <ChevronLeft />
      <span>{label}</span>
    </button>
  )
}
