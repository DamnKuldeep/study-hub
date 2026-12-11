import { lazy, Suspense, useCallback, useEffect, useRef, useState } from 'react'
import { ipc } from '../../core/ipc'
import { Dialog } from '../../core/ui/Dialog'
import { ErrorBoundary } from '../../core/ui/ErrorBoundary'
import { Menu } from '../../core/ui/Menu'
import { attempt, toast } from '../../core/ui/toast'
import type { CanvasInfo } from '../../core/types'
import { exportCanvas, type ExportKind } from './exporters'
import type { EditorControls } from './ExcalidrawEditor'
import './canvas.css'

// Excalidraw is large, so it loads only when a canvas is first opened.
const Editor = lazy(() => {
  ;(window as unknown as Record<string, string>).EXCALIDRAW_ASSET_PATH = '/excalidraw-assets/'
  return import('./ExcalidrawEditor')
})

type Dialogs = 'delete' | 'discard' | null

const EXPORTS: { kind: ExportKind; label: string }[] = [
  { kind: 'png', label: 'Export as PNG image' },
  { kind: 'pdf', label: 'Export as PDF' },
  { kind: 'svg', label: 'Export as SVG' },
  { kind: 'excalidraw', label: 'Export as Excalidraw file' },
]

export function CanvasPanel({ itemId }: { itemId: string }) {
  const [list, setList] = useState<CanvasInfo[]>([])
  const [active, setActive] = useState<string | null>(null)
  const [titleText, setTitleText] = useState('')
  const [edited, setEdited] = useState(false)
  /** Bumped to reload the editor from the database (after reverting changes). */
  const [reload, setReload] = useState(0)
  const [dialog, setDialog] = useState<Dialogs>(null)
  /** What to do after the user decides what to do with unsaved changes. */
  const [after, setAfter] = useState<(() => Promise<void>) | null>(null)
  const controls = useRef<EditorControls | null>(null)

  const current = list.find((c) => c.id === active)
  const unsavedChanges = !!current && (current.dirty || edited)
  const titleChanged = !!current?.saved && titleText.trim() !== current.title
  const canSave = unsavedChanges || titleChanged

  const label = (c: CanvasInfo) => `${c.saved ? '' : 'Unsaved · '}${c.title || 'Untitled'}${c.saved && c.dirty ? ' •' : ''}`

  const refresh = useCallback(async (select?: string) => {
    const l = await attempt(() => ipc.listCanvases(itemId))
    if (!l) return
    setList(l)
    setActive((cur) => select ?? (cur && l.some((c) => c.id === cur) ? cur : (l.find((c) => !c.saved) ?? l[0])?.id ?? null))
  }, [itemId])
  useEffect(() => { refresh() }, [refresh])

  // Switching canvases starts clean.
  useEffect(() => {
    setEdited(false)
    setTitleText(list.find((c) => c.id === active)?.title ?? '')
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [active])

  const save = async () => {
    if (!current) return false
    await controls.current?.flush()
    const saved = await attempt(() => ipc.commitCanvas(current.id, titleText))
    if (!saved) return false
    controls.current?.markClean()
    setEdited(false)
    toast.info('Canvas saved')
    await refresh(current.id)
    return true
  }

  const discard = async () => {
    if (!current) return
    controls.current?.drop()
    await attempt(() => ipc.discardCanvas(current.id))
    setEdited(false)
    setTitleText(current.title)
    // A saved canvas goes back to its last saved drawing; a never-saved one is gone.
    if (current.saved) setReload((n) => n + 1)
    await refresh()
  }

  /** Run `action`, first asking what to do with unsaved changes. Blank drafts are simply dropped. */
  const guard = async (action: () => Promise<void>) => {
    if (current && (unsavedChanges || titleChanged)) return setAfter(() => action)
    if (current && !current.saved) {
      controls.current?.drop()
      await attempt(() => ipc.discardCanvas(current.id))
    }
    await action()
  }

  const create = () => guard(async () => {
    const c = await attempt(() => ipc.createCanvas(itemId, null, ''))
    if (c) await refresh(c.id)
  })

  const decide = async (choice: 'save' | 'discard' | 'cancel') => {
    const next = after
    setAfter(null)
    if (choice === 'cancel' || !next) return
    if (choice === 'save') {
      if (!(await save())) return
    } else {
      await discard()
    }
    await next()
  }

  const doExport = async (kind: ExportKind) => {
    const scene = controls.current?.getScene()
    if (!scene) return toast.error('The drawing is still loading.')
    try {
      const path = await exportCanvas(kind, scene, titleText || current?.title || '')
      if (path) toast.info(`Exported to ${path}`)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : e)
    }
  }

  return (
    <div
      className="canvas-panel"
      onKeyDownCapture={(e) => {
        if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
          e.preventDefault()
          if (canSave) save()
        }
      }}
    >
      <div className="canvas-bar">
        {list.length > 0 && (
          <select
            className="input canvas-select" aria-label="Canvas" value={active ?? ''}
            onChange={(e) => {
              // Read the choice now: by the time a prompt is answered the select has been reset.
              const id = e.target.value
              guard(() => refresh(id))
            }}
          >
            {list.map((c) => <option key={c.id} value={c.id}>{label(c)}</option>)}
          </select>
        )}
        <button className="btn primary" onClick={create}>New canvas</button>
      </div>

      {current && (
        <div className="canvas-bar">
          <input
            className="input" aria-label="Canvas name" placeholder="Canvas name" maxLength={80} value={titleText}
            onChange={(e) => setTitleText(e.target.value)}
          />
          <span className={`chip ${canSave ? 'reading' : current.saved ? 'done' : ''}`}>
            {canSave ? 'Unsaved changes' : current.saved ? 'Saved' : 'Empty draft'}
          </span>
          <button className="btn primary" disabled={!canSave} title="Save (Ctrl+S)" onClick={save}>Save</button>
          {canSave && <button className="btn" onClick={() => (unsavedChanges ? setDialog('discard') : setTitleText(current.title))}>Discard</button>}
          <Menu label="Canvas actions" items={[
            ...EXPORTS.map((x) => ({ label: x.label, onClick: () => doExport(x.kind) })),
            { label: 'Delete canvas', onClick: () => setDialog('delete'), danger: true },
          ]} />
        </div>
      )}

      {current ? (
        <Suspense fallback={<p className="hint" style={{ padding: 16 }}>Loading the drawing tools…</p>}>
          <ErrorBoundary what="This drawing">
            <Editor key={`${current.id}:${reload}`} canvasId={current.id} controls={controls} onEdited={() => setEdited(true)} />
          </ErrorBoundary>
        </Suspense>
      ) : (
        <p className="empty canvas-empty">
          Draw diagrams and flowcharts of what you understood. Nothing is kept until you press Save.
        </p>
      )}

      {after && (
        <Dialog title="Save your changes first?" onClose={() => decide('cancel')}>
          <p style={{ margin: 0 }}>This canvas has changes that aren't saved yet.</p>
          <div className="actions">
            <button className="btn" onClick={() => decide('cancel')}>Cancel</button>
            <button className="btn danger" onClick={() => decide('discard')}>Discard</button>
            <button className="btn primary" onClick={() => decide('save')}>Save</button>
          </div>
        </Dialog>
      )}
      {dialog === 'discard' && current && (
        <Dialog title="Discard your changes?" onClose={() => setDialog(null)}>
          <p style={{ margin: 0 }}>{current.saved ? 'The canvas goes back to how it was when you last saved it.' : 'This drawing has never been saved, so it will be deleted.'}</p>
          <div className="actions">
            <button className="btn" onClick={() => setDialog(null)}>Keep editing</button>
            <button className="btn danger" onClick={async () => { setDialog(null); await discard() }}>Discard</button>
          </div>
        </Dialog>
      )}
      {dialog === 'delete' && current && (
        <Dialog title="Delete this canvas?" onClose={() => setDialog(null)}>
          <p style={{ margin: 0 }}>The drawing will be removed permanently.</p>
          <div className="actions">
            <button className="btn" onClick={() => setDialog(null)}>Cancel</button>
            <button className="btn danger" onClick={async () => { setDialog(null); controls.current?.drop(); await attempt(() => ipc.deleteCanvas(current.id)); setEdited(false); refresh() }}>Delete</button>
          </div>
        </Dialog>
      )}
    </div>
  )
}
