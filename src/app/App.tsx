import { useEffect, useState } from 'react'
import { ipc } from '../core/ipc'
import type { BootState } from '../core/types'
import { Wizard } from '../features/setup/Wizard'
import { Shell } from './Shell'

export function App() {
  const [boot, setBoot] = useState<BootState | null>(null)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    ipc.bootState().then(setBoot).catch((e) => setError(String(e)))
  }, [])

  if (error) return <p style={{ padding: 24 }}>Study Hub couldn't start: {error}</p>
  if (!boot) return <p style={{ padding: 24, opacity: 0.6 }}>Starting Study Hub…</p>
  if (!boot.configured) return <Wizard suggestedDir={boot.suggested_dir} onDone={() => setBoot({ ...boot, configured: true })} />
  return <Shell />
}
