import { useEffect, useState } from 'react'
import { ipc } from '../../core/ipc'
import { attempt, toast } from '../../core/ui/toast'

/** Where an API key is typed. It goes to the system's credential store and is never shown again. */
export function KeyField({ name, label, hint, onChange }: { name: string; label: string; hint?: string; onChange?: () => void }) {
  const [saved, setSaved] = useState(false)
  const [value, setValue] = useState('')
  const refresh = () => ipc.secretExists(name).then(setSaved).catch(() => setSaved(false))
  useEffect(() => { refresh() }, [name])

  return (
    <div className="key-field">
      <label className="hint" htmlFor={`key-${name}`}>{label} {saved && <span className="chip done">Saved</span>}</label>
      <div className="row">
        <input id={`key-${name}`} className="input" type="password" autoComplete="off" placeholder={saved ? 'Paste a new key to replace it' : 'Paste your key'} value={value} onChange={(e) => setValue(e.target.value)} />
        <button className="btn primary" disabled={!value.trim()} onClick={async () => {
          if (await attempt(() => ipc.secretSet(name, value))) { setValue(''); toast.info('Key saved'); refresh(); onChange?.() }
        }}>Save</button>
        {saved && <button className="btn" onClick={async () => { await attempt(() => ipc.secretClear(name)); refresh(); onChange?.() }}>Remove</button>}
      </div>
      {hint && <p className="hint">{hint}</p>}
    </div>
  )
}
