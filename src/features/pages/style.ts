import { create } from 'zustand'

const KEY = 'study-hub-page-style'

interface PageStyle {
  /** Serif reads like a book; sans like an app. */
  font: 'serif' | 'sans'
  wide: boolean
  set: (p: Partial<Pick<PageStyle, 'font' | 'wide'>>) => void
}

function load(): Pick<PageStyle, 'font' | 'wide'> {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? '{}')
    return { font: v.font === 'sans' ? 'sans' : 'serif', wide: v.wide === true }
  } catch {
    return { font: 'serif', wide: false }
  }
}

export const usePageStyle = create<PageStyle>((set, get) => ({
  ...load(),
  set: (p) => {
    set(p)
    try { localStorage.setItem(KEY, JSON.stringify({ font: get().font, wide: get().wide })) } catch { /* storage unavailable */ }
  },
}))
