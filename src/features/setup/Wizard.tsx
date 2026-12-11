import { useState } from 'react'
import { open } from '@tauri-apps/plugin-dialog'
import { openUrl } from '@tauri-apps/plugin-opener'
import { ipc } from '../../core/ipc'
import type { AiMode } from '../../core/types'
import { Toasts } from '../../core/ui/Toasts'
import { attempt } from '../../core/ui/toast'
import { RestoreDialog } from '../settings/RestoreDialog'
import '../library/library.css'

const AI_NOTES: Record<AiMode, string> = {
  openrouter: 'Many models behind one key, including free ones. Sends only the few passages needed for a question, and only when you press Ask. You choose the model in Settings.',
  nim: 'Models hosted by NVIDIA, with a free developer tier. Sends only the few passages needed for a question. You choose the model in Settings.',
  off: 'Everything else works without AI. You can turn it on any time in Settings.',
}
const KEY_LINK: Record<AiMode, { url: string; text: string } | null> = {
  nim: { url: 'https://build.nvidia.com/settings/api-keys', text: 'Get a free NVIDIA key' },
  openrouter: { url: 'https://openrouter.ai/keys', text: 'Get an OpenRouter key' },
  off: null,
}
const AI_LABEL: Record<AiMode, string> = { nim: 'NVIDIA NIM', openrouter: 'OpenRouter', off: 'Off for now' }

export function Wizard({ suggestedDir, onDone }: { suggestedDir: string; onDone: () => void }) {
  const [dir, setDir] = useState(suggestedDir)
  const [ytKey, setYtKey] = useState('')
  const [mode, setMode] = useState<AiMode>('nim')
  const [aiKey, setAiKey] = useState('')
  const [busy, setBusy] = useState(false)
  const [backup, setBackup] = useState<string | null>(null)

  const choose = async () => {
    const picked = await open({ directory: true, defaultPath: dir })
    if (typeof picked === 'string') setDir(picked)
  }

  const pickBackup = async () => {
    const picked = await open({ multiple: false, filters: [{ name: 'Study Hub backup', extensions: ['zip'] }] })
    if (typeof picked === 'string') setBackup(picked)
  }

  const finish = async () => {
    setBusy(true)
    const ok = await attempt(async () => {
      await ipc.completeSetup(dir) // creates the hub; settings need it
      await ipc.setSetting('ai_mode', mode)
      if (ytKey.trim()) await ipc.secretSet('youtube_api_key', ytKey)
      if (mode !== 'off' && aiKey.trim()) await ipc.secretSet(mode === 'nim' ? 'nvidia_api_key' : 'openrouter_api_key', aiKey)
      return true
    })
    setBusy(false)
    if (ok) onDone()
  }

  return (
    <div className="wizard">
      <div className="wizard-inner">
        <div>
          <h1>Welcome to Study Hub</h1>
          <p className="hint">Your files, videos and notes in one place, with an AI that answers from your own material. Setup takes a minute, and everything except the folder can be changed later in Settings.</p>
        </div>

        <section className="card">
          <h2>1 · Where should your data live?</h2>
          <div className="row">
            <input className="input" aria-label="Data folder" value={dir} onChange={(e) => setDir(e.target.value)} />
            <button className="btn nowrap" onClick={choose}>Choose folder</button>
          </div>
          {/onedrive|dropbox|google drive/i.test(dir) && (
            <p className="hint" style={{ color: 'var(--warn-text)' }}>
              This looks like a cloud-synced folder. Sync apps can corrupt the database while it is open, so a plain folder such as StudyHub in your home folder is safer. Back it up by copying it instead.
            </p>
          )}
          <p className="hint">Your files and one small database go here, nothing hidden. To move to a new computer, copy this folder and point the app at it.</p>
        </section>

        <section className="card">
          <h2>2 · YouTube API key (optional)</h2>
          <input className="input" type="password" aria-label="YouTube API key" placeholder="Paste a key to import playlists" value={ytKey} onChange={(e) => setYtKey(e.target.value)} />
          <p className="hint">
            Only needed to import YouTube playlists. Stored in your system's secure credential store, never uploaded.{' '}
            <button className="link" onClick={() => openUrl('https://console.cloud.google.com/apis/library/youtube.googleapis.com')}>Where do I get one?</button>
          </p>
        </section>

        <section className="card">
          <h2>3 · AI helper (optional)</h2>
          <div className="seg" role="group" aria-label="AI mode">
            {(Object.keys(AI_LABEL) as AiMode[]).map((m) => (
              <button key={m} aria-pressed={mode === m} onClick={() => setMode(m)}>{AI_LABEL[m]}</button>
            ))}
          </div>
          {mode !== 'off' && (
            <input className="input" type="password" aria-label={`${AI_LABEL[mode]} API key`} placeholder={`${AI_LABEL[mode]} key`} value={aiKey} onChange={(e) => setAiKey(e.target.value)} />
          )}
          <p className="hint">
            {AI_NOTES[mode]}
            {KEY_LINK[mode] && <>{' '}<button className="link" onClick={() => openUrl(KEY_LINK[mode]!.url)}>{KEY_LINK[mode]!.text}</button></>}
          </p>
        </section>

        <section className="card">
          <h2>Moving from another computer?</h2>
          <div className="row">
            <p className="hint grow">Restore a backup zip made with "Download a backup" in Settings. It is unpacked into the folder chosen in step 1.</p>
            <button className="btn nowrap" onClick={pickBackup} disabled={busy || !dir.trim()}>Restore from a backup…</button>
          </div>
        </section>

        <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
          <button className="btn primary" disabled={busy || !dir.trim()} onClick={finish}>
            {busy ? 'Setting up…' : 'Finish setup and open Study Hub'}
          </button>
        </div>
      </div>
      {backup && <RestoreDialog path={backup} dataDir={dir.trim()} onClose={() => setBackup(null)} onDone={onDone} />}
      <Toasts />
    </div>
  )
}
