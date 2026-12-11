import { useState } from 'react'
import { Menu, type MenuItem } from '../../core/ui/Menu'
import { MoveIcon, TrashIcon } from '../../core/ui/icons'
import type { Item } from '../../core/types'
import { MoveDialog } from './MoveDialog'
import { useLibrary } from './store'

/** The "⋯" menu on an opened file: its own entries first, then Move and Delete, which every file has. */
export function ItemMenu({ item, extra = [] }: { item: Item; extra?: MenuItem[] }) {
  const { go, moveItem, trashItem } = useLibrary()
  const [moving, setMoving] = useState(false)
  const back = () => go(item.folder_id ? { kind: 'folder', id: item.folder_id } : { kind: 'unsorted' })
  return (
    <>
      <Menu label="More about this item" items={[
        ...extra,
        { label: 'Move to folder…', icon: <MoveIcon />, onClick: () => setMoving(true), divider: extra.length > 0 },
        { label: 'Move to trash', icon: <TrashIcon size={16} />, danger: true, divider: true, onClick: async () => { await trashItem(item.id); back() } },
      ]} />
      {moving && <MoveDialog title="Move to…" onPick={async (f) => { setMoving(false); await moveItem(item.id, f) }} onClose={() => setMoving(false)} />}
    </>
  )
}
