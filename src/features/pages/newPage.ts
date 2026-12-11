import { create } from 'zustand'

/** Opens the "New page" dialog from anywhere. `folder` is where the page will go (null = Unsorted). */
export const useNewPage = create<{ open: boolean; folder: string | null; show: (folder: string | null) => void; close: () => void }>((set) => ({
  open: false,
  folder: null,
  show: (folder) => set({ open: true, folder }),
  close: () => set({ open: false }),
}))
