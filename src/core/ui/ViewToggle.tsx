import { useLayout } from '../layout'

/** Switch a list of files between rows and cards. */
export function ViewToggle() {
  const view = useLayout((s) => s.listView)
  const set = useLayout((s) => s.setListView)
  return (
    <div className="seg view-toggle" role="group" aria-label="Show files as">
      <button aria-pressed={view === 'list'} title="List" aria-label="List" onClick={() => set('list')}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true"><path d="M8 6h13M8 12h13M8 18h13M3 6h.01M3 12h.01M3 18h.01" /></svg>
      </button>
      <button aria-pressed={view === 'grid'} title="Cards" aria-label="Cards" onClick={() => set('grid')}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round" aria-hidden="true"><rect x="3" y="3" width="7" height="7" rx="1.5" /><rect x="14" y="3" width="7" height="7" rx="1.5" /><rect x="3" y="14" width="7" height="7" rx="1.5" /><rect x="14" y="14" width="7" height="7" rx="1.5" /></svg>
      </button>
    </div>
  )
}
