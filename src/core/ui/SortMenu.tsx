import { useLayout } from '../layout'
import { SORT_KEYS, SORT_LABEL, type SortKey } from '../sort'

/** How a list of files is ordered. */
export function SortMenu() {
  const sort = useLayout((s) => s.sort)
  const set = useLayout((s) => s.setSort)
  return (
    <label className="sort-menu">
      <span className="sr-only">Sort files by</span>
      <select className="chip chip-select sort-select" aria-label="Sort files by" value={sort} onChange={(e) => set(e.target.value as SortKey)}>
        {SORT_KEYS.map((k) => <option key={k} value={k}>{SORT_LABEL[k]}</option>)}
      </select>
    </label>
  )
}
