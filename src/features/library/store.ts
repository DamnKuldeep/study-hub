import { create } from 'zustand'
import { ipc } from '../../core/ipc'
import { attempt, toast } from '../../core/ui/toast'
import type { Focus, FolderNode, Item, ItemStatus, TagCount, TrashEntry } from '../../core/types'
import { indexPending } from '../search/indexer'

export type View =
  | { kind: 'recent' }
  | { kind: 'unsorted' }
  | { kind: 'trash' }
  | { kind: 'tag'; name: string }
  | { kind: 'folder'; id: string }
  | { kind: 'item'; id: string; focus?: Focus }
  | { kind: 'settings' }

interface LibraryState {
  folders: FolderNode[]
  items: Item[]
  trash: TrashEntry[]
  /** Every tag in use, and the tags on each item. */
  tags: TagCount[]
  itemTags: Record<string, string[]>
  view: View
  expanded: Record<string, boolean>
  /** Goes up whenever new thumbnails were saved, so open lists can reload. */
  thumbsVersion: number

  load: () => Promise<void>
  go: (view: View) => Promise<void>
  toggle: (id: string) => void
  open: (id: string, focus?: Omit<Focus, 'nonce'>) => Promise<void>
  fetchThumbnails: () => Promise<void>

  createFolder: (parent: string | null, name: string, color?: string) => Promise<void>
  renameFolder: (id: string, name: string) => Promise<void>
  recolorFolder: (id: string, color: string) => Promise<void>
  moveFolder: (id: string, parent: string | null) => Promise<void>
  trashFolder: (id: string) => Promise<void>

  importYoutube: (folder: string | null, url: string, only?: string[]) => Promise<void>
  createPage: (folder: string | null, title: string, body: string) => Promise<void>
  importPaths: (folder: string | null, paths: string[]) => Promise<void>
  renameItem: (id: string, title: string) => Promise<void>
  moveItem: (id: string, folder: string | null) => Promise<void>
  setStatus: (id: string, status: ItemStatus) => Promise<void>
  trashItem: (id: string) => Promise<void>

  restore: (id: string) => Promise<void>
  emptyTrash: () => Promise<void>
}

async function fetchView(view: View): Promise<{ items: Item[]; trash: TrashEntry[] }> {
  switch (view.kind) {
    case 'recent': return { items: await ipc.recentItems(30), trash: [] }
    case 'unsorted': return { items: await ipc.listItems(null), trash: [] }
    case 'folder': return { items: await ipc.listItems(view.id), trash: [] }
    case 'tag': return { items: await ipc.itemsWithTag(view.name), trash: [] }
    case 'trash': return { items: [], trash: await ipc.listTrash() }
    case 'item':
    case 'settings': return { items: [], trash: [] }
  }
}

let fetchingThumbs = false

export const useLibrary = create<LibraryState>((set, get) => {
  /** Run a change, then refresh what is on screen. */
  const change = async (fn: () => Promise<unknown>, done?: string) => {
    const ok = await attempt(async () => {
      await fn()
      return true
    })
    if (ok) {
      await get().load()
      if (done) toast.info(done)
    }
  }

  return {
    folders: [],
    items: [],
    trash: [],
    tags: [],
    itemTags: {},
    view: { kind: 'recent' },
    expanded: {},
    thumbsVersion: 0,

    fetchThumbnails: async () => {
      if (fetchingThumbs) return
      fetchingThumbs = true
      try {
        // Quiet on purpose: offline or a removed video just means no picture this time.
        const saved = await ipc.fetchThumbnails().catch(() => 0)
        if (saved > 0) {
          set((s) => ({ thumbsVersion: s.thumbsVersion + 1 }))
          await get().load()
        }
      } finally {
        fetchingThumbs = false
      }
    },

    load: async () => {
      const data = await attempt(async () => ({
        folders: await ipc.listFolders(),
        tags: await ipc.tags(),
        itemTags: await ipc.itemTags(),
        ...(await fetchView(get().view)),
      }))
      if (data) set(data)
    },
    go: async (view) => {
      set({ view })
      await get().load()
    },
    open: (id, focus) => get().go({ kind: 'item', id, focus: focus && { ...focus, nonce: Date.now() } }),
    toggle: (id) => set((s) => ({ expanded: { ...s.expanded, [id]: !s.expanded[id] } })),

    createFolder: (parent, name, color) =>
      change(async () => {
        const f = await ipc.createFolder(parent, name, color ?? null)
        if (parent) set((s) => ({ expanded: { ...s.expanded, [parent]: true } }))
        set({ view: { kind: 'folder', id: f.id } })
      }),
    renameFolder: (id, name) => change(() => ipc.renameFolder(id, name)),
    recolorFolder: (id, color) => change(() => ipc.setFolderColor(id, color)),
    moveFolder: (id, parent) => change(() => ipc.moveFolder(id, parent), 'Folder moved'),
    trashFolder: (id) =>
      change(async () => {
        await ipc.trashFolder(id)
        set({ view: { kind: 'recent' } })
      }, 'Moved to trash. You can restore it for 30 days.'),

    createPage: async (folder, title, body) => {
      const item = await attempt(() => ipc.createPage(folder, title, body))
      if (!item) return
      await get().load()
      await get().open(item.id)
    },

    importYoutube: async (folder, url, only) => {
      await change(async () => {
        const item = await ipc.importYoutube(folder, url, only)
        toast.info(item.kind === 'playlist' ? `Added playlist with ${item.child_count} videos` : 'Added video')
      })
      get().fetchThumbnails()
    },
    importPaths: async (folder, paths) => {
      await change(async () => {
        const added = await ipc.importFiles(folder, paths)
        toast.info(added.length === 1 ? 'Added 1 file' : `Added ${added.length} files`)
      })
      indexPending()
    },
    renameItem: (id, title) => change(() => ipc.renameItem(id, title)),
    moveItem: (id, folder) => change(() => ipc.moveItem(id, folder), 'Moved'),
    setStatus: (id, status) => change(() => ipc.setItemStatus(id, status)),
    trashItem: (id) => change(() => ipc.trashItem(id), 'Moved to trash. You can restore it for 30 days.'),

    restore: (id) => change(() => ipc.restore(id), 'Restored'),
    emptyTrash: () => change(() => ipc.emptyTrash(), 'Trash emptied'),
  }
})
