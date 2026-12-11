import { useEffect, useRef, useState, type MutableRefObject } from 'react'
import { Excalidraw } from '@excalidraw/excalidraw'
import '@excalidraw/excalidraw/index.css'
import { ipc } from '../../core/ipc'
import { useAppTheme } from '../../core/theme'
import { toast } from '../../core/ui/toast'
import { makeMermaidEditable } from './svgToElements'

const SAVE_AFTER_MS = 1000
/** Excalidraw adjusts elements right after loading; changes in this window aren't the user's. */
const SETTLE_MS = 1000

export interface EditorControls {
  /** Write any pending edits to the draft now. */
  flush: () => Promise<void>
  /** Forget pending edits (used before discarding or deleting, so they can't reappear). */
  drop: () => void
  /** The drawing as it is now has been saved: later changes count as new edits. */
  markClean: () => void
  /** The drawing as it is on screen right now (including unsaved edits). */
  getScene: () => Scene
}

interface Props {
  canvasId: string
  controls: MutableRefObject<EditorControls | null>
  /** Called once the user really changes the drawing. */
  onEdited: () => void
}

export interface Scene { elements: readonly unknown[]; files: Record<string, unknown> }
interface El { id: string; version: number }

/** One drawing. Edits autosave as a draft; the Save button (in the panel) makes them permanent. */
export default function ExcalidrawEditor({ canvasId, controls, onEdited }: Props) {
  const [initial, setInitial] = useState<Scene | null>(null)
  const theme = useAppTheme()
  const pending = useRef<string | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const baseline = useRef<string | null>(null)
  const currentSig = useRef('')
  const scene = useRef<Scene>({ elements: [], files: {} })
  const startedAt = useRef(0)
  const edited = useRef(false)
  const api = useRef<Parameters<typeof makeMermaidEditable>[0] | null>(null)

  const flush = async () => {
    clearTimeout(timer.current)
    const data = pending.current
    if (data === null) return
    pending.current = null
    await ipc.saveCanvasDraft(canvasId, data).catch((e) => toast.error(e))
  }

  const drop = () => {
    clearTimeout(timer.current)
    pending.current = null
  }

  useEffect(() => {
    let live = true
    const markClean = () => {
      drop()
      baseline.current = currentSig.current
      edited.current = false
    }
    controls.current = { flush, drop, markClean, getScene: () => scene.current }
    ipc.canvasScene(canvasId).then((raw) => {
      if (!live) return
      let s: Partial<Scene> = {}
      try { s = JSON.parse(raw || '{}') } catch { /* a damaged drawing opens blank rather than failing */ }
      scene.current = { elements: s.elements ?? [], files: s.files ?? {} }
      setInitial(scene.current)
    }).catch((e) => toast.error(e))
    return () => {
      live = false
      flush()
      controls.current = null
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [canvasId])

  if (!initial) return null

  return (
    <div className="excalidraw-host">
      <Excalidraw
        theme={theme}
        excalidrawAPI={(a) => { api.current = a as never }}
        langCode="en"
        initialData={{ elements: initial.elements, files: initial.files, scrollToContent: true } as never}
        UIOptions={{ canvasActions: { loadScene: false, saveToActiveFile: false, toggleTheme: false } }}
        onChange={(elements, _state, files) => {
          // A Mermaid diagram that came in as one picture is rebuilt from parts you can edit.
          if (api.current) makeMermaidEditable(api.current, elements as never, files as never, () => toast.info('Diagram converted: every part can be edited now. Ctrl+Z undoes it.'))
          // Panning, zooming and selecting also fire this; only element or image changes count.
          const sig = (elements as readonly El[]).map((e) => `${e.id}:${e.version}`).join(',') + '|' + Object.keys(files).join(',')
          currentSig.current = sig
          scene.current = { elements, files }
          const now = Date.now()
          if (baseline.current === null) startedAt.current = now
          if (baseline.current === null || (!edited.current && now - startedAt.current < SETTLE_MS)) {
            baseline.current = sig
            return
          }
          if (sig === baseline.current) return
          edited.current = true
          onEdited()
          pending.current = JSON.stringify({ elements, files })
          clearTimeout(timer.current)
          timer.current = setTimeout(flush, SAVE_AFTER_MS)
        }}
      />
    </div>
  )
}
