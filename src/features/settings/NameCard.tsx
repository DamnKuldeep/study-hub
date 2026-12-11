import { useEffect, useState } from 'react'
import { ipc } from '../../core/ipc'
import { attempt } from '../../core/ui/toast'

export function NameCard() {
  const [name, setName] = useState('')
  const [saved, setSaved] = useState('')

  useEffect(() => {
    ipc.getSetting('display_name').then((v) => { setName(v ?? ''); setSaved(v ?? '') })
  }, [])

  const save = async () => {
    const next = name.trim().slice(0, 40)
    setName(next)
    if (next === saved) return
    if (await attempt(() => ipc.setSetting('display_name', next).then(() => true))) setSaved(next)
  }

  return (
    <section className="card settings-card" id="settings-you">
      <h2>What should we call you?</h2>
      <input
        className="input"
        aria-label="Your name"
        placeholder="Your first name"
        maxLength={40}
        autoComplete="given-name"
        value={name}
        onChange={(e) => setName(e.target.value)}
        onBlur={save}
        onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
      />
      <p className="hint">Used for the greeting on your home page. It stays on this computer, and in your backups.</p>
    </section>
  )
}
