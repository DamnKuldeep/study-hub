import { useCallback, useEffect, useRef, useState } from 'react'
import { chat } from '../../core/ai'
import { ipc } from '../../core/ipc'
import { toast } from '../../core/ui/toast'
import type { AiMode, AiStatus } from '../../core/types'
import { KeyField } from './KeyField'
import { ModelPicker } from './ModelPicker'
import './settings.css'

const MODES: { id: AiMode; label: string; line: string; note?: string }[] = [
  { id: 'nim', label: 'NVIDIA NIM', line: 'Models hosted by NVIDIA. Free tier for developers.', note: 'Default' },
  { id: 'openrouter', label: 'OpenRouter', line: 'Many makers behind one key, including free models.' },
  { id: 'off', label: 'Off', line: 'No AI features. Everything else works.' },
]

const KEYS = {
  openrouter: { name: 'openrouter_api_key', label: 'OpenRouter API key', hint: 'Make one at openrouter.ai/keys. It is kept in your system\'s credential store.', model: 'openrouter_model' },
  nim: { name: 'nvidia_api_key', label: 'NVIDIA API key', hint: 'Make one at build.nvidia.com (it starts with nvapi-). It is kept in your system\'s credential store.', model: 'nim_model' },
} as const

export function AiCard() {
  const [s, setS] = useState<AiStatus | null>(null)
  const [question, setQuestion] = useState('Explain in two sentences why the sky is blue.')
  const [reply, setReply] = useState('')
  const [busy, setBusy] = useState(false)
  const stopRef = useRef<(() => void) | null>(null)

  const load = useCallback(() => ipc.aiStatus().then(setS), [])
  useEffect(() => { load() }, [load])

  if (!s) return null
  const setSetting = async (key: string, value: string) => { await ipc.setSetting(key, value); load() }
  const provider = s.mode === 'off' ? null : KEYS[s.mode]
  const keySaved = s.mode === 'openrouter' ? s.openrouter_key_saved : s.nim_key_saved
  const model = s.mode === 'openrouter' ? s.openrouter_model : s.nim_model

  const ask = () => {
    setBusy(true)
    setReply('')
    const { answer, stop } = chat([{ role: 'user', content: question }], setReply, 300)
    stopRef.current = stop
    answer.catch((e: Error) => toast.error(e.message)).finally(() => { setBusy(false); stopRef.current = null })
  }

  const saved = (m: AiMode) => (m === 'nim' ? s.nim_key_saved : m === 'openrouter' ? s.openrouter_key_saved : false)

  return (
    <section className="card settings-card" id="settings-ai">
      <h2>AI answers</h2>
      <p className="hint" style={{ marginTop: 0 }}>Choose who answers your questions. You can keep both keys and switch any time, here or in the Ask panel.</p>
      <div className="tiles" role="radiogroup" aria-label="Who answers">
        {MODES.map((m) => (
          <button key={m.id} role="radio" aria-checked={s.mode === m.id} className={`tile${s.mode === m.id ? ' on' : ''}`} onClick={() => setSetting('ai_mode', m.id)}>
            <span className="tile-name">{m.label}{m.note && <span className="chip">{m.note}</span>}</span>
            <span className="hint">{m.line}</span>
            {m.id !== 'off' && <span className={`chip ${saved(m.id) ? 'done' : ''}`}>{saved(m.id) ? 'Key saved' : 'Needs a key'}</span>}
          </button>
        ))}
      </div>
      {s.mode !== 'off' && <p className="hint">Passages from your files are sent to {s.mode === 'nim' ? 'NVIDIA' : 'OpenRouter'} only when you ask a question. If the chosen model is busy or down, another model from the same provider is tried for that one request. Your data never goes to a provider you didn't choose.</p>}

      {provider && (
        <>
          <h3>Key</h3>
          <KeyField key={provider.name} name={provider.name} label={provider.label} hint={provider.hint} onChange={load} />

          <h3>Model</h3>
          <ModelPicker key={s.mode} provider={s.mode as 'openrouter' | 'nim'} value={model} onChange={(id) => setSetting(provider.model, id)} />
          <p className="hint">Plans the research and writes the answers. A larger, newer model reasons better. “Sees images” models can also read scanned pages.</p>

          <details className="more">
            <summary>Scanned pages and test</summary>
            <h3>Model for scanned pages and figures</h3>
            <ModelPicker key={`${s.mode}-vision`} provider={s.mode as 'openrouter' | 'nim'} value={s.vision_model} visionOnly none="Same as the model above, if it can see images" onChange={(id) => setSetting('vision_model', id)} />
            <p className="hint">Used when a PDF page has no text or a figure needs to be looked at. Only models that can see images are listed.</p>

            <h3>Test the connection</h3>
            <textarea className="input" rows={2} aria-label="Test question" value={question} onChange={(e) => setQuestion(e.target.value)} />
            <div className="row">
              {busy
                ? <button className="btn" onClick={() => stopRef.current?.()}>Stop</button>
                : <button className="btn primary" disabled={!question.trim() || !keySaved || !model} onClick={ask}>Ask</button>}
              {!keySaved && <span className="hint">Save your key first.</span>}
              {keySaved && !model && <span className="hint">Choose a model first.</span>}
              {busy && !reply && <span className="hint">Waiting for the model…</span>}
            </div>
            {reply && <p className="test-reply">{reply}</p>}
          </details>
        </>
      )}
    </section>
  )
}
