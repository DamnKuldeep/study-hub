import { useCallback, useEffect, useState } from 'react'
import { open } from '@tauri-apps/plugin-dialog'
import { ipc } from '../../core/ipc'
import { formatBytes } from '../../core/format'
import { pickSavePath } from '../../core/saveFile'
import type { StorageReport } from '../../core/types'
import { attempt, toast } from '../../core/ui/toast'
import { RestoreDialog } from './RestoreDialog'

const today = () => new Date().toISOString().slice(0, 10)

export function DataCard() {
  const [dir, setDir] = useState('')
  const [usage, setUsage] = useState<StorageReport | null>(null)
  const [packing, setPacking] = useState(false)
  const [restoring, setRestoring] = useState<string | null>(null)

  useEffect(() => {
    ipc.bootState().then((b) => setDir(b.data_dir ?? ''))
    ipc.storageReport().then(setUsage).catch(() => {})
  }, [])

  const download = async () => {
    const path = await pickSavePath(`Study Hub backup ${today()}`, { name: 'Study Hub backup', ext: 'zip' })
    if (!path) return
    setPacking(true)
    const made = await attempt(() => ipc.backupCreate(path))
    setPacking(false)
    if (made) toast.info(`Backup saved: ${made.items} items, ${formatBytes(made.bytes)} of files.`)
  }

  const choose = async () => {
    const picked = await open({ multiple: false, filters: [{ name: 'Study Hub backup', extensions: ['zip'] }] })
    if (typeof picked === 'string') setRestoring(picked)
  }

  const onClose = useCallback(() => setRestoring(null), [])

  return (
    <section className="card settings-card" id="settings-data">
      <h2>Your data</h2>
      <p style={{ margin: 0, overflowWrap: 'anywhere' }}>{dir}</p>
      {usage && (
        <dl className="usage" aria-label="Storage used">
          <div><dt>Your files</dt><dd>{formatBytes(usage.files)}</dd></div>
          <div><dt>Notes, drawings, transcripts and search</dt><dd>{formatBytes(usage.library)}</dd></div>
          <div><dt>AI search index (rebuilt if lost)</dt><dd>{formatBytes(usage.index)}</dd></div>
        </dl>
      )}
      <h3>Backup</h3>
      <p className="hint" style={{ marginTop: 0 }}>One .zip with every folder, file, page, note, highlight, drawing, playlist, chat and your settings. Keep it somewhere safe; on a new computer, install Study Hub and choose “Restore from a backup”. API keys are not included.</p>
      <div className="row">
        <button className="btn primary" onClick={download} disabled={packing} aria-busy={packing}>{packing ? 'Packing your library…' : 'Download a backup'}</button>
        <button className="btn" onClick={choose} disabled={packing}>Restore from a backup…</button>
      </div>
      {restoring && <RestoreDialog path={restoring} onClose={onClose} onDone={() => location.reload()} />}
    </section>
  )
}
