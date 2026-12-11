import { listen } from '@tauri-apps/api/event'
import { useCallback, useEffect, useState } from 'react'
import { formatBytes } from '../../core/format'
import { ipc } from '../../core/ipc'
import { toast } from '../../core/ui/toast'
import type { ToolState } from '../../core/types'
import './settings.css'

interface Progress { what: string; done: number; total: number }

/** The helper programs and models for getting transcripts. Everything downloads only when you press the button. */
export function TranscriptionCard() {
  const [tools, setTools] = useState<ToolState[]>([])
  const [model, setModel] = useState('base.en')
  const [progress, setProgress] = useState<Record<string, Progress>>({})
  const load = useCallback(() => { ipc.toolsStatus().then(setTools); ipc.getSetting('whisper_model').then((m) => m && setModel(m)) }, [])
  useEffect(() => {
    load()
    const off = listen<Progress>('tool-progress', (e) => setProgress((p) => ({ ...p, [e.payload.what]: e.payload })))
    return () => { off.then((f) => f()) }
  }, [load])

  const install = async (id: string) => {
    setProgress((p) => ({ ...p, [id]: { what: id, done: 0, total: 0 } }))
    try { await ipc.toolsInstall(id) } catch (e) { if (!String(e).includes('cancelled')) toast.error(e) }
    setProgress(({ [id]: _, ...rest }) => rest)
    load()
  }
  const remove = async (id: string) => { try { await ipc.toolsRemove(id) } catch (e) { toast.error(e) } load() }

  const programs = tools.filter((t) => !t.id.includes('.'))
  const models = tools.filter((t) => t.id.includes('.'))
  const row = (t: ToolState, extra?: React.ReactNode) => {
    const p = progress[t.id]
    const pct = p?.total ? Math.min(100, Math.round((p.done / p.total) * 100)) : 0
    return (
      <li key={t.id} className="model-row">
        <span>{extra}<strong>{t.name}</strong> <span className="hint">{t.installed ? (t.system ? 'Found on this computer' : 'Installed') : t.supported ? formatBytes(t.size) : ''}</span><br /><span className="hint">{t.supported ? t.note : 'Not available on this computer yet. Install it yourself and it will be found automatically.'}</span></span>
        {p ? (
          <div className="dl">
            <div className="dl-bar" role="progressbar" aria-valuenow={pct}><div style={{ width: `${pct}%` }} /><span>{formatBytes(p.done)}{p.total ? ` of ${formatBytes(p.total)}` : ''}</span></div>
            <button className="btn" onClick={() => ipc.toolsCancel(t.id)}>Cancel</button>
          </div>
        ) : t.installed ? (
          !t.system && <button className="btn" onClick={() => remove(t.id)}>Remove</button>
        ) : t.supported ? (
          <button className="btn" onClick={() => install(t.id)}>Download</button>
        ) : null}
      </li>
    )
  }

  return (
    <section className="card settings-card">
      <h2>Transcription</h2>
      <p className="hint">Video captions are fetched when there are any. For videos without captions, and for recordings you add, the audio is listened to on this computer. The audio and every temporary file are deleted as soon as the text is saved.</p>
      <h3>Programs</h3>
      <ul className="model-list">{programs.map((t) => row(t))}</ul>
      <h3>Speech model</h3>
      <ul className="model-list">
        {models.map((t) => row(t, <input type="radio" name="whisper" style={{ marginRight: 8 }} checked={model === t.id} onChange={async () => { setModel(t.id); await ipc.setSetting('whisper_model', t.id) }} />))}
      </ul>
    </section>
  )
}
