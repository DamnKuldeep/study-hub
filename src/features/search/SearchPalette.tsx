import { useEffect, useRef, useState } from 'react'
import { ipc } from '../../core/ipc'
import { focusFromAnchor, formatClock, KIND_LABEL } from '../../core/format'
import type { SearchHit } from '../../core/types'
import { useLibrary } from '../library/store'
import { buildTree, flatten } from '../library/tree'
import { useSearch } from './store'
import './search.css'

const WHAT: Record<SearchHit['kind'], string> = { item: 'Title', note: 'Note', mark: 'Highlight', canvas: 'Canvas', doc: 'Text' }
const DEBOUNCE_MS = 180

/** What kind of file to look in. */
const TYPES: { label: string; kinds: string[] }[] = [
  { label: 'All file types', kinds: [] },
  { label: 'PDFs', kinds: ['pdf'] },
  { label: 'YouTube videos', kinds: ['video', 'playlist'] },
  { label: 'Audio and video files', kinds: ['media'] },
  { label: 'Text and code', kinds: ['text', 'code'] },
  { label: 'Web pages', kinds: ['html'] },
  { label: 'Images', kinds: ['image'] },
  { label: 'Other files', kinds: ['office', 'other'] },
]

/** Which part of your library to read. */
const PARTS: { label: string; parts: string[] }[] = [
  { label: 'Everything', parts: [] },
  { label: 'Titles only', parts: ['item'] },
  { label: 'My notes only', parts: ['note'] },
  { label: 'Highlights only', parts: ['mark'] },
  { label: 'Canvas names only', parts: ['canvas'] },
  { label: 'Text inside files only', parts: ['doc'] },
]

/** Where in the item a hit is, in words. */
function where(h: SearchHit): string {
  const n = Number(h.anchor?.slice(2))
  if (!h.anchor || !Number.isFinite(n)) return ''
  if (h.anchor.startsWith('p:') && n > 0) return `page ${n}`
  if (h.anchor.startsWith('t:')) return formatClock(n)
  if (h.anchor.startsWith('l:') && n > 0) return `line ${n}`
  return ''
}

/** The snippet with the matched words picked out. The markers come from the database as control characters. */
function Snippet({ text }: { text: string }) {
  const parts = text.split(/(\u0001[^\u0002]*\u0002)/)
  return <>{parts.map((p, i) => (p.startsWith('\u0001') ? <mark key={i}>{p.slice(1, -1)}</mark> : <span key={i}>{p}</span>))}</>
}

/** Ctrl+K: search everything, and jump straight to the page, moment or line. */
export function SearchPalette() {
  const { open, hide } = useSearch()
  const openItem = useLibrary((s) => s.open)
  const folders = useLibrary((s) => s.folders)
  const allTags = useLibrary((s) => s.tags)
  const startFolder = useSearch((s) => s.startFolder)
  const [folder, setFolder] = useState('')
  const [type, setType] = useState(0)
  const [part, setPart] = useState(0)
  const [tag, setTag] = useState('')
  const folderRows = flatten(buildTree(folders))
  const limited = !!folder || type > 0 || part > 0 || !!tag
  const [text, setText] = useState('')
  const [hits, setHits] = useState<SearchHit[]>([])
  const [active, setActive] = useState(0)
  const [busy, setBusy] = useState(false)
  const latest = useRef(0)
  const list = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (!open) return
    setText('')
    setHits([])
    setFolder(startFolder)
    setType(0)
    setPart(0)
    setTag('')
  }, [open, startFolder])

  useEffect(() => {
    if (!open) return
    const mine = ++latest.current
    if (!text.trim()) {
      setHits([])
      setBusy(false)
      return
    }
    setBusy(true)
    const t = setTimeout(() => {
      const filter = { item_kinds: TYPES[type].kinds, folder: folder || undefined, tag: tag || undefined, parts: PARTS[part].parts }
      ipc.search(text, filter).then((h) => {
        if (mine !== latest.current) return // a newer search has started
        setHits(h)
        setActive(0)
        setBusy(false)
      }).catch(() => mine === latest.current && setBusy(false))
    }, DEBOUNCE_MS)
    return () => clearTimeout(t)
  }, [text, open, folder, type, part, tag])

  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' })
  }, [active])

  if (!open) return null

  const go = (h: SearchHit) => {
    hide()
    openItem(h.item_id, focusFromAnchor(h.anchor))
  }

  return (
    <div className="palette-backdrop" onMouseDown={hide}>
      <div className="palette" role="dialog" aria-label="Search" onMouseDown={(e) => e.stopPropagation()}>
        <input
          className="input palette-input" autoFocus placeholder="Search titles, notes, highlights and the text inside your files…"
          value={text} onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Escape') hide()
            else if (e.key === 'ArrowDown') { e.preventDefault(); setActive((a) => Math.min(hits.length - 1, a + 1)) }
            else if (e.key === 'ArrowUp') { e.preventDefault(); setActive((a) => Math.max(0, a - 1)) }
            else if (e.key === 'Enter' && hits[active]) go(hits[active])
          }}
        />
        <div className="palette-filters" aria-label="Narrow the search">
          <select aria-label="Folder" value={folder} onChange={(e) => setFolder(e.target.value)}>
            <option value="">All folders</option>
            <option value="unsorted">Unsorted</option>
            {folderRows.map(({ node, depth }) => <option key={node.id} value={node.id}>{'\u00a0\u00a0'.repeat(depth)}{node.name}</option>)}
          </select>
          <select aria-label="File type" value={type} onChange={(e) => setType(Number(e.target.value))}>
            {TYPES.map((t, i) => <option key={t.label} value={i}>{t.label}</option>)}
          </select>
          <select aria-label="Where to look" value={part} onChange={(e) => setPart(Number(e.target.value))}>
            {PARTS.map((p, i) => <option key={p.label} value={i}>{p.label}</option>)}
          </select>
          {allTags.length > 0 && (
            <select aria-label="Tag" value={tag} onChange={(e) => setTag(e.target.value)}>
              <option value="">Any tag</option>
              {allTags.map((t) => <option key={t.name} value={t.name}>#{t.name}</option>)}
            </select>
          )}
          {limited && <button className="link" onClick={() => { setFolder(''); setType(0); setPart(0); setTag('') }}>Search everything</button>}
        </div>
        <div className="palette-results" ref={list} role="listbox">
          {hits.map((h, i) => (
            <button key={`${h.kind}:${i}`} role="option" aria-selected={i === active} className="palette-hit" onMouseMove={() => setActive(i)} onClick={() => go(h)}>
              <span className="palette-kind">{WHAT[h.kind]}</span>
              <span className="palette-main">
                <span className="palette-title">{h.item_title} <span className="hint">· {KIND_LABEL[h.item_kind] ?? 'File'}{where(h) ? ` · ${where(h)}` : ''}</span></span>
                {h.kind !== 'item' && <span className="palette-snippet"><Snippet text={h.snippet} /></span>}
              </span>
            </button>
          ))}
          {!busy && text.trim() && hits.length === 0 && <p className="hint palette-note">Nothing found{limited ? ' with these limits' : ''}. Text inside a new PDF becomes searchable a moment after it is added.</p>}
          {!text.trim() && <p className="hint palette-note">Type to search. Pick a result to jump straight to it. Esc closes.</p>}
        </div>
      </div>
    </div>
  )
}
