import { useCallback, useEffect, useState } from 'react'
import { ipc } from '../../core/ipc'
import { Menu } from '../../core/ui/Menu'
import { useLibrary } from '../library/store'
import type { AiMode, AiStatus } from '../../core/types'

const NAMES: Record<AiMode, string> = { nim: 'NVIDIA NIM', openrouter: 'OpenRouter', off: 'AI off' }

/** Which provider answers the next question. Only providers with a saved key are offered; Settings has the rest. */
export function AnswerWith({ disabled }: { disabled?: boolean }) {
  const [s, setS] = useState<AiStatus | null>(null)
  const go = useLibrary((l) => l.go)
  const load = useCallback(() => { ipc.aiStatus().then(setS).catch(() => setS(null)) }, [])
  useEffect(() => { load() }, [load])
  if (!s) return null

  const set = async (m: AiMode) => { await ipc.setSetting('ai_mode', m); load() }
  const ready = (['nim', 'openrouter'] as const).filter((m) => (m === 'nim' ? s.nim_key_saved : s.openrouter_key_saved))
  const model = s.mode === 'nim' ? s.nim_model : s.mode === 'openrouter' ? s.openrouter_model : ''
  const short = model.includes('/') ? model.split('/').pop()! : model
  const label = s.mode === 'off' ? NAMES.off : `${NAMES[s.mode]}${short ? ` · ${short.length > 14 ? `${short.slice(0, 14)}…` : short}` : ''}`

  return (
    <Menu
      text={label} label="Choose who answers" stop up
      items={[
        ...ready.map((m) => ({ label: `${s.mode === m ? '● ' : ''}${NAMES[m]}`, onClick: () => set(m) })),
        ...(ready.length === 0 ? [{ label: 'No key saved yet', onClick: () => go({ kind: 'settings' }) }] : []),
        { label: 'AI settings…', onClick: () => go({ kind: 'settings' }), divider: true },
      ].map((it) => (disabled ? { ...it, onClick: () => {} } : it))}
    />
  )
}
