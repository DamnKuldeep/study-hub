// Remembers the layout choices that should survive a restart (the sidebar, the notes panel),
// and the ones that last for the session (whether the canvas is open).
import { create } from 'zustand'
import { SORT_KEYS, type SortKey } from './sort'

const KEY = 'study-hub-layout'

interface LayoutStore {
  sidebarOpen: boolean
  /** The notes column beside a video or PDF. */
  notesOpen: boolean
  /** The canvas is heavy, so it stays closed until asked for. */
  canvasOpen: boolean
  /** The AI panel. It shares the right-hand side with Notes: one open at a time. */
  askOpen: boolean
  notesBeforeAsk: boolean
  /** Width of the AI panel in pixels. */
  askWidth: number
  /** How lists of files are shown. */
  listView: 'list' | 'grid'
  /** How files in a folder or tag are ordered. */
  sort: SortKey
  setSort: (k: SortKey) => void
  setAskWidth: (w: number) => void
  setListView: (v: 'list' | 'grid') => void
  toggleSidebar: () => void
  toggleNotes: () => void
  toggleCanvas: () => void
  toggleAsk: () => void
  closeAsk: () => void
}

export const ASK_MIN = 340
export const ASK_MAX = 760
export const ASK_DEFAULT = 420

function saved(): { sidebarOpen: boolean; notesOpen: boolean; askWidth: number; listView: 'list' | 'grid'; sort: SortKey } {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? '{}')
    const w = Number(v.askWidth)
    return { sidebarOpen: v.sidebarOpen !== false, notesOpen: v.notesOpen !== false, askWidth: w >= ASK_MIN && w <= ASK_MAX ? w : ASK_DEFAULT, listView: v.listView === 'grid' ? 'grid' : 'list', sort: SORT_KEYS.includes(v.sort) ? v.sort : 'added' }
  } catch {
    return { sidebarOpen: true, notesOpen: true, askWidth: ASK_DEFAULT, listView: 'list', sort: 'added' }
  }
}

function remember(s: LayoutStore) {
  try {
    localStorage.setItem(KEY, JSON.stringify({ sidebarOpen: s.sidebarOpen, notesOpen: s.notesOpen, askWidth: s.askWidth, listView: s.listView, sort: s.sort }))
  } catch {
    /* storage can be unavailable; the choice then lasts for this session only */
  }
}

export const useLayout = create<LayoutStore>((set, get) => ({
  ...saved(),
  canvasOpen: false,
  askOpen: false,
  notesBeforeAsk: false,
  setAskWidth: (w) => { set({ askWidth: Math.round(Math.min(ASK_MAX, Math.max(ASK_MIN, w))) }); remember(get()) },
  setListView: (v) => { set({ listView: v }); remember(get()) },
  setSort: (k) => { set({ sort: k }); remember(get()) },
  toggleSidebar: () => {
    set({ sidebarOpen: !get().sidebarOpen })
    remember(get())
  },
  // Opening Notes while the AI panel is open swaps them, so the page is never squeezed by two panels.
  toggleNotes: () => {
    set({ notesOpen: !get().notesOpen, askOpen: false, notesBeforeAsk: false })
    remember(get())
  },
  toggleAsk: () => {
    const s = get()
    if (s.askOpen) return s.closeAsk()
    set({ askOpen: true, notesBeforeAsk: s.notesOpen, notesOpen: false }) // not remembered: the choice is only for now
  },
  closeAsk: () => {
    const s = get()
    set({ askOpen: false, notesOpen: s.notesBeforeAsk || s.notesOpen, notesBeforeAsk: false })
  },
  toggleCanvas: () => set({ canvasOpen: !get().canvasOpen }),
}))
