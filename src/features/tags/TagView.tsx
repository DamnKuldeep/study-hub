import { ItemRow } from '../library/ItemRow'
import { useLibrary } from '../library/store'
import { EmptyState } from '../../core/ui/EmptyState'
import { Doodle } from '../../core/ui/Doodles'
import { ViewToggle } from '../../core/ui/ViewToggle'
import { SortMenu } from '../../core/ui/SortMenu'
import { sortItems } from '../../core/sort'
import { useLayout } from '../../core/layout'

/** Everything carrying one tag, wherever it is filed. */
export function TagView({ name }: { name: string }) {
  const { items, folders } = useLibrary()
  const listClass = useLayout((s) => (s.listView === 'grid' ? 'list grid' : 'list'))
  const sort = useLayout((s) => s.sort)
  const where = (id: string | null) => folders.find((f) => f.id === id)?.name ?? 'Unsorted'
  return (
    <section className="view">
      <header className="view-head"><h1>#{name}</h1><span className="view-doodle" aria-hidden="true"><Doodle name="tag" size={72} /></span><SortMenu /><ViewToggle /></header>
      {items.length === 0
        ? <EmptyState doodle="tag" title="Nothing has this tag now">Add the tag to a file again, or remove it from the sidebar by clearing it everywhere.</EmptyState>
        : <div className={listClass}>{sortItems(items, sort).map((i) => <ItemRow key={i.id} item={i} where={where(i.folder_id)} />)}</div>}
    </section>
  )
}
