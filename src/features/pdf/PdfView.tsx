import { ItemMenu } from '../library/ItemMenu'
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { ipc } from '../../core/ipc'
import { useLayout } from '../../core/layout'
import { Check, ChevronRight } from '../../core/ui/icons'
import { EditableTitle } from '../../core/ui/EditableTitle'
import { IconButton } from '../../core/ui/IconButton'
import { SideRail } from '../../core/ui/SideRail'
import { StatusPicker } from '../../core/ui/StatusPicker'
import { attempt, toast } from '../../core/ui/toast'
import { vaultUrl } from '../../core/vault'
import type { Annotation, Focus, HighlightData, InkData, Item, ItemStatus, TextData } from '../../core/types'
import { TagBar } from '../tags/TagBar'
import { CanvasSection } from '../canvas/CanvasSection'
import { useLibrary } from '../library/store'
import { NotesPanel } from '../notes/NotesPanel'
import { Menu } from '../../core/ui/Menu'
import { pickSavePath, saveBlob } from '../../core/saveFile'
import { annotatePdf } from './annotatedPdf'
import { PALETTE, parse, PEN_WIDTHS, textBox } from './geometry'
import { openPdf, type PdfDoc } from './pdfjs'
import { PdfPage, type Tool } from './PdfPage'
import { PdfToolbar } from './PdfToolbar'
import { ScanBanner } from './ScanBanner'
import { MarkPopover, SelectionPopover } from './Popovers'
import { readSelection, type PageSelection } from './selection'
import 'pdfjs-dist/web/pdf_viewer.css'
import './pdf.css'

const MIN_SCALE = 0.4
const MAX_SCALE = 4
const SAVE_PROGRESS_MS = 1500
const clampScale = (s: number) => Math.min(MAX_SCALE, Math.max(MIN_SCALE, Math.round(s * 100) / 100))

type Step = { type: 'add'; ids: string[] } | { type: 'del'; marks: Annotation[] }
interface At { x: number; y: number }

export function PdfView({ item, focus }: { item: Item; focus?: Focus }) {
  const go = useLibrary((s) => s.go)
  const { notesOpen, toggleNotes } = useLayout()
  const [title, setTitle] = useState(item.title)
  const [readTo, setReadTo] = useState(item.read_to)
  const [readText, setReadText] = useState(String(item.read_to))
  const scroller = useRef<HTMLDivElement>(null)
  const [doc, setDoc] = useState<PdfDoc | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [base, setBase] = useState({ w: 612, h: 792 })
  const [scale, setScale] = useState(1)
  const [page, setPage] = useState(1)
  const [pageText, setPageText] = useState('1')
  const [status, setStatus] = useState<ItemStatus>(item.status)
  const statusRef = useRef(status)
  statusRef.current = status

  const [tool, setTool] = useState<Tool>('none')
  const [hlColor, setHlColor] = useState(PALETTE[0])
  const [penColor, setPenColor] = useState(PALETTE[5])
  const [penWidth, setPenWidth] = useState(PEN_WIDTHS[1].value)
  const [textColor, setTextColor] = useState('#1f2328')

  const [marks, setMarks] = useState<Annotation[]>([])
  const [pending, setPending] = useState<{ pieces: PageSelection[]; at: At } | null>(null)
  const [open, setOpen] = useState<{ id: string; at: At } | null>(null)
  const history = useRef<Step[]>([])
  const [undoable, setUndoable] = useState(0)
  const erasing = useRef(new Set<string>())

  // Load the document and the marks on it.
  useEffect(() => {
    let dead = false
    let loaded: PdfDoc | null = null
    ;(async () => {
      if (!item.blob_hash) throw new Error('This PDF has no file.')
      const d = await openPdf(vaultUrl(item.blob_hash, item.ext ?? 'pdf'))
      loaded = d
      const first = await d.getPage(1)
      const v = first.getViewport({ scale: 1 })
      if (dead) return
      setBase({ w: v.width, h: v.height })
      const width = scroller.current?.clientWidth ?? 800
      setScale(clampScale(Math.min(1.5, (width - 48) / v.width)))
      setDoc(d)
    })().catch((e) => !dead && setError(e instanceof Error ? e.message : String(e)))
    attempt(() => ipc.listAnnotations(item.id)).then((m) => !dead && m && setMarks(m))
    return () => { dead = true; loaded?.loadingTask.destroy() }
  }, [item.id, item.blob_hash, item.ext])

  const scrollToPage = useCallback((n: number, smooth = false) => {
    const el = scroller.current?.querySelector<HTMLElement>(`[data-page="${n}"]`)
    if (el && scroller.current) scroller.current.scrollTo({ top: el.offsetTop - 12, behavior: smooth ? 'smooth' : 'auto' })
  }, [])

  // Pick up where you left off.
  const resumed = useRef(false)
  useEffect(() => {
    if (!doc || resumed.current) return
    resumed.current = true
    const target = focus?.page ?? (item.progress > 1 ? item.progress : 0)
    if (target > 0) requestAnimationFrame(() => scrollToPage(Math.min(target, doc.numPages)))
  }, [doc, item.progress, focus?.page, scrollToPage])

  // Which page is on screen, and remembering it. This never changes the status to Done.
  const saveTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const lastPage = useRef(1)
  const remember = useCallback(() => {
    if (!doc) return
    attempt(() => ipc.saveProgress(item.id, lastPage.current, doc.numPages))
  }, [doc, item.id])
  const onScroll = useCallback(() => {
    const s = scroller.current
    if (!s) return
    const line = s.scrollTop + s.clientHeight * 0.35
    let current = 1
    for (const el of s.querySelectorAll<HTMLElement>('.pdf-page')) {
      if (el.offsetTop > line) break
      current = Number(el.dataset.page)
    }
    lastPage.current = current
    setPage(current)
    setPageText(String(current))
    clearTimeout(saveTimer.current)
    saveTimer.current = setTimeout(remember, SAVE_PROGRESS_MS)
  }, [remember])
  useEffect(() => () => { clearTimeout(saveTimer.current); remember() }, [remember])

  // Zooming keeps roughly the same place in the document.
  const prevScale = useRef(scale)
  useLayoutEffect(() => {
    const s = scroller.current
    if (s && prevScale.current !== scale) s.scrollTop *= scale / prevScale.current
    prevScale.current = scale
  }, [scale])

  // A touchpad pinch (Ctrl + wheel) zooms the document instead of the whole app.
  useEffect(() => {
    const el = scroller.current
    if (!el) return
    const onWheel = (e: WheelEvent) => {
      if (!e.ctrlKey) return
      e.preventDefault()
      const delta = Math.max(-40, Math.min(40, e.deltaY))
      setScale((s) => clampScale(s * Math.exp(-delta * 0.01)))
    }
    el.addEventListener('wheel', onWheel, { passive: false })
    return () => el.removeEventListener('wheel', onWheel)
  }, [doc])

  const fitWidth = () => setScale(clampScale(((scroller.current?.clientWidth ?? 800) - 48) / base.w))
  const fitPage = () => {
    const s = scroller.current
    if (s) setScale(clampScale(Math.min((s.clientWidth - 48) / base.w, (s.clientHeight - 24) / base.h)))
  }

  // ---- marks ----
  const record = (step: Step) => { history.current.push(step); setUndoable(history.current.length) }
  const insert = (a: Annotation) => setMarks((m) => [...m, a].sort((x, y) => x.page - y.page || x.created_at - y.created_at))
  const replace = (a: Annotation) => setMarks((m) => m.map((x) => (x.id === a.id ? a : x)))
  const remove = (id: string) => setMarks((m) => m.filter((x) => x.id !== id))

  const create = async (page: number, kind: Annotation['kind'], color: string, data: object) => {
    const a = await attempt(() => ipc.addAnnotation(item.id, page, kind, color, JSON.stringify(data)))
    if (a) insert(a)
    return a
  }
  const add = async (page: number, kind: Annotation['kind'], color: string, data: object) => {
    const a = await create(page, kind, color, data)
    if (a) record({ type: 'add', ids: [a.id] })
    return a
  }
  const highlight = async (pieces: PageSelection[], color: string) => {
    const made: Annotation[] = []
    for (const p of pieces) {
      const a = await create(p.page, 'highlight', color, { rects: p.rects, text: p.text } satisfies HighlightData)
      if (a) made.push(a)
    }
    if (made.length) record({ type: 'add', ids: made.map((a) => a.id) })
    return made[0]
  }

  const eraseMark = async (m: Annotation) => {
    if (erasing.current.has(m.id)) return
    erasing.current.add(m.id)
    if (await attempt(async () => { await ipc.deleteAnnotation(m.id); return true })) {
      remove(m.id)
      record({ type: 'del', marks: [m] })
    }
  }

  const undo = useCallback(async () => {
    const step = history.current.pop()
    setUndoable(history.current.length)
    if (!step) return
    if (step.type === 'add') {
      for (const id of step.ids) if (await attempt(async () => { await ipc.deleteAnnotation(id); return true })) remove(id)
    } else {
      for (const m of step.marks) {
        let a = await attempt(() => ipc.addAnnotation(item.id, m.page, m.kind, m.color, m.data))
        if (a && m.comment) a = (await attempt(() => ipc.setAnnotationComment(a!.id, m.comment!))) ?? a
        if (a) insert(a)
      }
    }
  }, [item.id])

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement
      if (!(e.ctrlKey || e.metaKey) || e.shiftKey || e.key.toLowerCase() !== 'z') return
      if (t.closest('input, textarea, [contenteditable="true"]')) return
      e.preventDefault()
      undo()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [undo])

  // The eraser is a detour: pressing it again returns to the tool you were using.
  const beforeErase = useRef<Tool>('none')
  const chooseTool = (picked: Tool) => {
    const t: Tool = picked === tool ? (tool === 'erase' ? beforeErase.current : 'none') : picked
    if (picked === 'erase' && tool !== 'erase') beforeErase.current = tool
    setTool(t)
    setPending(null)
    setOpen(null)
    window.getSelection()?.removeAllRanges()
  }

  // Text was selected: highlight it straight away with the Highlight tool, otherwise offer the choice.
  const onSelectionEnd = async (e: React.MouseEvent) => {
    if (tool !== 'none' && tool !== 'highlight') return
    const pieces = scroller.current ? readSelection(scroller.current) : []
    if (!pieces.length) return
    if (tool === 'highlight') {
      window.getSelection()?.removeAllRanges()
      await highlight(pieces, hlColor)
    } else {
      setOpen(null)
      setPending({ pieces, at: { x: e.clientX, y: e.clientY } })
    }
  }

  const openMark = open ? marks.find((m) => m.id === open.id) : undefined
  const byPage = useMemo(() => {
    const map = new Map<number, Annotation[]>()
    for (const m of marks) map.set(m.page, [...(map.get(m.page) ?? []), m])
    return map
  }, [marks])

  const changeStatus = async (s: ItemStatus) => {
    if (await attempt(() => ipc.setItemStatus(item.id, s))) setStatus(s)
  }
  const rename = async (next: string) => {
    const it = await attempt(() => ipc.renameItem(item.id, next))
    if (it) setTitle(it.title)
    return !!it
  }
  /** The app moved a "To read" item to "Reading" because of something you did. Say so. */
  const adopt = (next: ItemStatus) => {
    if (statusRef.current === 'new' && next === 'reading') {
      setStatus('reading')
      toast.info('Marked as Reading. Change it any time at the top.')
    }
  }
  const markRead = async (text: string) => {
    const n = Number(text)
    if (text.trim() === '' || !Number.isInteger(n) || n === readTo) return setReadText(String(readTo))
    const it = await attempt(() => ipc.setReadTo(item.id, n))
    if (it) {
      setReadTo(it.read_to)
      setReadText(String(it.read_to))
      adopt(it.status)
    } else {
      setReadText(String(readTo))
    }
  }
  const download = async (kind: 'marked' | 'original') => {
    if (!item.blob_hash) return
    const name = title
    if (kind === 'original') {
      const path = await pickSavePath(name, { name: 'PDF document', ext: 'pdf' })
      if (path && (await attempt(async () => { await ipc.exportItem(item.id, path); return true }))) toast.info(`Saved to ${path}`)
      return
    }
    toast.info('Preparing your copy…')
    const path = await attempt(async () => {
      const bytes = await fetch(vaultUrl(item.blob_hash!, item.ext ?? 'pdf')).then((r) => r.arrayBuffer())
      const blob = await annotatePdf(bytes, marks)
      return saveBlob(blob, `${name} (marked)`, { name: 'PDF document', ext: 'pdf' })
    })
    if (path) toast.info(`Saved to ${path}`)
  }
  const back = () => go(item.folder_id ? { kind: 'folder', id: item.folder_id } : { kind: 'unsorted' })
  const total = doc?.numPages ?? 0
  const jump = (n: number) => { if (total) scrollToPage(Math.min(total, Math.max(1, n)), true) }

  const saveMarkText = async (m: Annotation, text: string) => {
    let a: Annotation | undefined
    if (m.kind === 'text') {
      const d = parse<TextData>(m)
      a = await attempt(() => ipc.setAnnotationData(m.id, JSON.stringify({ ...d, text: text.trimEnd(), ...textBox(text, d.size, base.h / base.w) })))
    } else {
      a = await attempt(() => ipc.setAnnotationComment(m.id, text))
    }
    if (a) { replace(a); toast.info(m.kind === 'text' ? 'Text saved' : 'Comment saved'); setOpen(null) }
  }

  return (
    <section className="view wide pdf-view">
      <header className="view-head">
        <div>
          <button className="link" onClick={back}>‹ Back</button>
          <EditableTitle className="watch-title" value={title} onSave={rename} />
          <TagBar itemId={item.id} />
        </div>
        <div className="head-actions">
          <div className="read-progress" title="The last page you have finished reading">
            <span className="hint">Read up to page</span>
            <input
              className="input page-input" aria-label="Last page read" inputMode="numeric" value={readText}
              onChange={(e) => setReadText(e.target.value.replace(/\D/g, ''))}
              onKeyDown={(e) => e.key === 'Enter' && markRead(readText)}
              onBlur={() => markRead(readText)}
            />
            <span className="hint">of {total || '–'}</span>
            <IconButton label={`I've read up to the page I'm on (${page})`} onClick={() => markRead(String(page))}><Check /></IconButton>
          </div>
          <Menu text="Download" label="Download this PDF" items={[
            { label: 'With my edits (highlights, drawings, text, comments)', onClick: () => download('marked') },
            { label: 'Original, unchanged', onClick: () => download('original') },
          ]} />
          <StatusPicker value={status} onChange={changeStatus} />
          <ItemMenu item={item} />
        </div>
      </header>

      <div className={`pdf-layout${notesOpen ? '' : ' collapsed'}`}>
        <div className="pdf-main">
          <ScanBanner item={item.id} />
          <PdfToolbar
            tool={tool} onTool={chooseTool}
            highlightColor={hlColor} onHighlightColor={setHlColor}
            penColor={penColor} onPenColor={setPenColor} penWidth={penWidth} onPenWidth={setPenWidth}
            textColor={textColor} onTextColor={setTextColor}
            canUndo={undoable > 0} onUndo={undo}
            page={page} pageText={pageText} onPageText={setPageText} total={total} onJump={jump}
            scale={scale} onZoom={(f) => setScale((s) => clampScale(s * f))} onFitWidth={fitWidth} onFitPage={fitPage}
          />

          <div className="pdf-scroll" ref={scroller} onScroll={onScroll} onMouseUp={onSelectionEnd}>
            {error && <p className="empty" style={{ padding: 24 }}>{error}</p>}
            {!doc && !error && <p className="hint" style={{ padding: 24 }}>Opening the PDF…</p>}
            {doc && Array.from({ length: doc.numPages }, (_, i) => i + 1).map((n) => (
              <PdfPage
                key={n} doc={doc} pageNumber={n} scale={scale} base={base} marks={byPage.get(n) ?? []}
                tool={tool} penColor={penColor} penWidth={penWidth} textColor={textColor} read={n <= readTo}
                onClickMark={(m, at) => { setPending(null); setOpen({ id: m.id, at }) }}
                onDraw={(p, data: InkData) => add(p, 'ink', penColor, data)}
                onErase={eraseMark}
                onAddText={(p, data) => add(p, 'text', textColor, data)}
              />
            ))}
          </div>
        </div>

        {notesOpen ? (
          <aside className="pdf-side">
            <div className="side-head">
              <h2>Notes</h2>
              <IconButton label="Hide notes" onClick={toggleNotes}><ChevronRight /></IconButton>
            </div>
            <div className="side-body">
              <NotesPanel
                itemId={item.id} currentPage={() => lastPage.current} onJumpPage={(p) => jump(p)}
                onAdded={() => { attempt(() => ipc.getItem(item.id)).then((it) => it && adopt(it.status)) }}
              />
            </div>
          </aside>
        ) : (
          <SideRail label="Notes" onOpen={toggleNotes} />
        )}
      </div>

      <CanvasSection itemId={item.id} />

      {pending && (
        <SelectionPopover
          at={pending.at} onClose={() => setPending(null)}
          onPick={(c) => { const p = pending.pieces; setPending(null); window.getSelection()?.removeAllRanges(); highlight(p, c) }}
          onComment={async () => {
            const { pieces, at } = pending
            setPending(null)
            window.getSelection()?.removeAllRanges()
            const first = await highlight(pieces, hlColor)
            if (first) setOpen({ id: first.id, at })
          }}
          onCopy={() => {
            navigator.clipboard.writeText(pending.pieces.map((p) => p.text).join(' ')).then(() => toast.info('Copied')).catch(() => toast.error('Copying isn’t allowed here.'))
            setPending(null)
          }}
        />
      )}
      {open && openMark && (
        <MarkPopover
          key={openMark.id} mark={openMark} at={open.at} onClose={() => setOpen(null)}
          initial={openMark.kind === 'text' ? parse<TextData>(openMark).text : (openMark.comment ?? '')}
          onColor={async (c) => { const a = await attempt(() => ipc.setAnnotationColor(openMark.id, c)); if (a) replace(a) }}
          onSave={(t) => saveMarkText(openMark, t)}
          onDelete={async () => { setOpen(null); await eraseMark(openMark) }}
        />
      )}
    </section>
  )
}
