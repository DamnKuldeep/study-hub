import { create } from 'zustand'

// Light, dark or follow the system. Stored locally so it applies before the UI paints.
export type ThemeChoice = 'system' | 'light' | 'dark' | 'sepia' | 'midnight'
export const THEME_CHOICES: ThemeChoice[] = ['system', 'light', 'dark', 'sepia', 'midnight']
const KEY = 'study-hub-theme'
/** What a new install looks like until a choice is made in the theme menu. */
export const DEFAULT_THEME: ThemeChoice = 'sepia'

function stored(): ThemeChoice {
  try {
    const v = localStorage.getItem(KEY)
    if (THEME_CHOICES.includes(v as ThemeChoice)) return v as ThemeChoice
  } catch { /* storage unavailable */ }
  return DEFAULT_THEME
}

/** Light or dark underneath, and an optional palette on top (sepia is a light one, midnight a dark one). */
function resolve(choice: ThemeChoice): 'light' | 'dark' {
  if (choice === 'dark' || choice === 'midnight') return 'dark'
  if (choice === 'light' || choice === 'sepia') return 'light'
  return matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
}

function palette(choice: ThemeChoice): string {
  return choice === 'sepia' || choice === 'midnight' ? choice : ''
}

/**
 * Some pages (a PDF with its drawn pages, for example) keep parts of the window on their own layer, and the
 * browser can leave those parts showing the old colours after the theme changes. Asking each big region to
 * be drawn again, over two frames, makes sure everything follows.
 */
function repaint() {
  const regions = Array.from(document.querySelectorAll<HTMLElement>('.sidebar, .main, .ask-dock, .pdf-side'))
  regions.forEach((el) => { el.style.opacity = '0.999' })
  requestAnimationFrame(() => requestAnimationFrame(() => regions.forEach((el) => { el.style.opacity = '' })))
}

function apply(choice: ThemeChoice, redraw: boolean) {
  const theme = resolve(choice)
  const root = document.documentElement
  if (root.dataset.theme !== theme) root.dataset.theme = theme
  const pal = palette(choice)
  if (pal) root.dataset.palette = pal
  else delete root.dataset.palette
  root.style.colorScheme = theme
  if (redraw) repaint()
}

interface ThemeState {
  choice: ThemeChoice
  /** What is on screen now: the choice, or what the system asks for. */
  shown: 'light' | 'dark'
  set: (choice: ThemeChoice) => void
}

export const useTheme = create<ThemeState>((set) => ({
  choice: stored(),
  shown: resolve(stored()),
  set: (choice) => {
    try { localStorage.setItem(KEY, choice) } catch { /* storage unavailable */ }
    apply(choice, true)
    set({ choice, shown: resolve(choice) })
  },
}))

export function initTheme() {
  const { choice } = useTheme.getState()
  apply(choice, false)
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => {
    const c = useTheme.getState().choice
    apply(c, true)
    useTheme.setState({ shown: resolve(c) })
  })
}

/** The theme the app is showing right now, updating when it changes. */
export function useAppTheme(): 'light' | 'dark' {
  return useTheme((s) => s.shown)
}
