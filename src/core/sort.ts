import type { Item } from './types'

export type SortKey = 'added' | 'edited' | 'name' | 'type'
export const SORT_LABEL: Record<SortKey, string> = { added: 'Newest added', edited: 'Recently edited', name: 'Name A to Z', type: 'Type' }
export const SORT_KEYS = Object.keys(SORT_LABEL) as SortKey[]

const byName = (a: Item, b: Item) => a.title.localeCompare(b.title, undefined, { numeric: true, sensitivity: 'base' })

/** A sorted copy. Ties fall back to name, so the order never jumps around. */
export function sortItems(items: Item[], key: SortKey): Item[] {
  const out = [...items]
  switch (key) {
    case 'name': return out.sort(byName)
    case 'edited': return out.sort((a, b) => b.updated_at - a.updated_at || byName(a, b))
    case 'type': return out.sort((a, b) => kindRank(a) - kindRank(b) || a.kind.localeCompare(b.kind) || byName(a, b))
    default: return out.sort((a, b) => b.created_at - a.created_at || byName(a, b))
  }
}

/** Pages first among text files, so notes you wrote sit above files you imported. */
function kindRank(i: Item): number {
  return i.kind === 'text' && (i.ext === 'md' || i.ext === 'markdown') ? 0 : 1
}
