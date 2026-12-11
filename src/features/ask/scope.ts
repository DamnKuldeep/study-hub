import type { FolderNode, Scope } from '../../core/types'

/** A short name for a source, for the chip at the top of the chat. */
export function scopeLabel(scope: Scope, folders: FolderNode[], titles: Record<string, string> = {}): string {
  const parts: string[] = []
  for (const id of scope.items ?? []) parts.push(titles[id] ?? 'a file')
  for (const id of scope.folders ?? []) parts.push(id === 'unsorted' ? 'Unsorted' : folders.find((f) => f.id === id)?.name ?? 'a folder')
  for (const t of scope.tags ?? []) parts.push(`#${t}`)
  return parts.length <= 2 ? parts.join(', ') : `${parts.length} sources`
}
