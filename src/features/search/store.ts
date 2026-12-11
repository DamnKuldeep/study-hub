import { create } from 'zustand'

interface SearchUi {
  open: boolean
  /** A folder (or "unsorted") to start the search in, when opened from that folder. */
  startFolder: string
  show: (folder?: string) => void
  hide: () => void
}

export const useSearch = create<SearchUi>((set) => ({
  open: false,
  startFolder: '',
  show: (folder = '') => set({ open: true, startFolder: folder }),
  hide: () => set({ open: false }),
}))
