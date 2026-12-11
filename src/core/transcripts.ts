import { listen } from '@tauri-apps/api/event'
import { create } from 'zustand'
import { ipc } from './ipc'
import { toast } from './ui/toast'

export interface Job { text: string; pct: number | null }

interface Store {
  /** Transcriptions running right now, by item. */
  jobs: Record<string, Job>
  /** Goes up whenever a transcript is added or removed, so lists reload. */
  version: number
  make: (item: string, how: 'captions' | 'speech', quiet?: boolean) => Promise<boolean>
  stop: (item: string) => void
}

export const useTranscripts = create<Store>((set, get) => ({
  jobs: {},
  version: 0,
  make: async (item, how, quiet = false) => {
    if (get().jobs[item]) return false
    set((s) => ({ jobs: { ...s.jobs, [item]: { text: how === 'speech' ? 'Starting…' : 'Looking for captions…', pct: null } } }))
    try {
      const found = await ipc.transcriptMake(item, how)
      if (!found && how === 'captions' && !quiet) toast.info('This video has no captions. You can transcribe its audio instead.')
      return found
    } catch (e) {
      if (!String(e).includes('Cancelled')) toast.error(e)
      return false
    } finally {
      set((s) => { const { [item]: _, ...rest } = s.jobs; return { jobs: rest, version: s.version + 1 } })
    }
  },
  stop: (item) => { ipc.transcriptStop(item) },
}))

let started = false
/** Listen for progress from the Rust side. Call once when the app starts. */
export function startTranscriptEvents() {
  if (started) return
  started = true
  listen<{ item: string; text: string; pct: number | null }>('transcript-progress', (e) => {
    const { item, text, pct } = e.payload
    useTranscripts.setState((s) => (s.jobs[item] ? { jobs: { ...s.jobs, [item]: { text, pct } } } : s))
  })
  listen<string>('transcript-changed', () => useTranscripts.setState((s) => ({ version: s.version + 1 })))
}

export const SOURCE_LABEL: Record<string, string> = { captions: 'Captions', 'auto-captions': 'Auto captions', speech: 'Transcribed here' }
