import { useEffect, useRef, useState } from 'react'
import { ipc } from '../../core/ipc'
import { formatBytes, formatDate } from '../../core/format'
import type { BackupManifest } from '../../core/types'
import { Dialog } from '../../core/ui/Dialog'
import { attempt, toast } from '../../core/ui/toast'

interface Props {
  path: string
  /** Where the library goes on a fresh install. Leave out to replace the library that is open now. */
  dataDir?: string
  onClose: () => void
  onDone: () => void
}

/** Shows what is inside a backup and, once the person agrees, loads it. */
export function RestoreDialog({ path, dataDir, onClose, onDone }: Props) {
  const [info, setInfo] = useState<BackupManifest | null>(null)
  const [busy, setBusy] = useState(false)
  const close = useRef(onClose)
  close.current = onClose

  useEffect(() => {
    ipc.backupInspect(path).then(setInfo).catch((e) => { toast.error(e); close.current() })
  }, [path])

  const restore = async () => {
    setBusy(true)
    const done = await attempt(() => ipc.backupRestore(path, dataDir ?? null))
    setBusy(false)
    if (!done) return
    toast.info(done.kept_old ? 'Backup restored. Your previous library was kept in a before-restore folder.' : 'Backup restored.')
    onDone()
  }

  return (
    <Dialog title="Restore this backup?" onClose={busy ? () => {} : onClose}>
      {info ? (
        <>
          <p style={{ margin: '0 0 8px' }}>
            Made {formatDate(info.created)} · {info.items} {info.items === 1 ? 'item' : 'items'} · {formatBytes(info.bytes)} of files
          </p>
          {!dataDir && (
            <p className="hint">This replaces what is in the app now. The current library is moved to a folder named “before-restore…” inside your data folder, so nothing is lost.</p>
          )}
          <p className="hint">Your API keys are not part of a backup. Add them again in Settings.</p>
          <div className="actions" style={{ marginTop: 14 }}>
            <button className="btn" onClick={onClose} disabled={busy}>Cancel</button>
            <button className="btn primary" onClick={restore} disabled={busy} aria-busy={busy}>{busy ? 'Restoring…' : 'Restore'}</button>
          </div>
        </>
      ) : (
        <p className="hint" role="status">Reading the backup…</p>
      )}
    </Dialog>
  )
}
