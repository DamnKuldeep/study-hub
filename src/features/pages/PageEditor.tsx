import { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState } from 'react'
import type { Item } from '../../core/types'
import { useLibrary } from '../library/store'
import { BlockView, type BlockApi, type Caret } from './BlockView'
import { countWords, makeBlock, outline, parseBlocks, serialize, turnInto, type Block, type Turn } from './blocks'
import { usePageStyle } from './style'
import './pages.css'

export type SaveState = 'saved' | 'saving' | 'dirty' | 'error'

interface Props {
  item: Item
  text: string
  /** A line number in the file to scroll to (from a search result). */
  line?: number
  status: SaveState
  onText: (md: string) => void
}

const start = (md: string): Block[] => {
  const b = parseBlocks(md)
  return b.length ? b : [makeBlock('')]
}

const TURN_MENU: [Turn, string][] = [['text', 'Text'], ['h1', 'Heading 1'], ['h2', 'Heading 2'], ['h3', 'Heading 3'], ['bullet', 'Bulleted list'], ['number', 'Numbered list'], ['todo', 'To-do list'], ['quote', 'Quote']]

const STATUS: Record<SaveState, string> = { saved: 'Saved', saving: 'Saving…', dirty: 'Unsaved changes…', error: 'Could not save' }

/** The page itself: blocks you click to edit, a "/" menu, links to other files, and autosave. */
export function PageEditor({ item, text, line, status, onText }: Props) {
  const { font, wide, set: setStyle } = usePageStyle()
  const [blocks, setBlocks] = useState<Block[]>(() => start(text))
  const [active, setActive] = useState<{ id: number; caret?: Caret } | null>(null)
  const [mode, setMode] = useState<'edit' | 'source'>('edit')
  const [source, setSource] = useState('')
  const [menu, setMenu] = useState<number | null>(null)
  const [contents, setContents] = useState(false)
  const [flash, setFlash] = useState<number | null>(null)
  const [canUndo, setCanUndo] = useState(false)
  const history = useRef<Block[][]>([])
  const blocksRef = useRef(blocks)
  blocksRef.current = blocks
  const first = useRef(true)
  const box = useRef<HTMLDivElement>(null)

  // tell the page what the text is whenever it changes
  useEffect(() => {
    if (first.current) { first.current = false; return }
    if (mode === 'edit') onText(serialize(blocks))
  }, [blocks, mode, onText])

  const snap = useCallback(() => {
    history.current.push(blocksRef.current)
    if (history.current.length > 50) history.current.shift()
    setCanUndo(true)
  }, [])

  const undo = useCallback(() => {
    const prev = history.current.pop()
    setCanUndo(history.current.length > 0)
    if (prev) { setBlocks(prev); setActive(null) }
  }, [])

  // Ctrl+Z outside a text box undoes the last block-level change (delete, move, turn into…)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.shiftKey || e.key.toLowerCase() !== 'z') return
      const t = e.target as HTMLElement | null
      if (t && (t.tagName === 'TEXTAREA' || t.tagName === 'INPUT')) return
      if (history.current.length) { e.preventDefault(); undo() }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [undo])

  // from a search result: go to the block holding that line
  useEffect(() => {
    if (!line) return
    const at = blocksRef.current.filter((b) => b.line <= line).pop()
    if (!at) return
    setFlash(at.id)
    requestAnimationFrame(() => box.current?.querySelector(`[data-block="${at.id}"]`)?.scrollIntoView({ block: 'center' }))
    const t = setTimeout(() => setFlash(null), 2200)
    return () => clearTimeout(t)
  }, [line])

  const api = useMemo<BlockApi>(() => ({
    pageId: item.id,
    activate: (id, caret) => setActive({ id, caret }),
    deactivate: (id) => {
      setActive((a) => (a?.id === id ? null : a))
      // an empty line that was only a place to type goes away, unless it is the last one
      setBlocks((bs) => {
        const i = bs.findIndex((b) => b.id === id)
        return i >= 0 && bs[i].text.trim() === '' && i < bs.length - 1 && bs.length > 1 ? bs.filter((b) => b.id !== id) : bs
      })
    },
    change: (id, t) => setBlocks((bs) => bs.map((b) => (b.id === id ? { ...b, text: t } : b))),
    split: (id, before, after) => {
      const nb = makeBlock(after)
      setBlocks((bs) => {
        const i = bs.findIndex((b) => b.id === id)
        return i < 0 ? bs : [...bs.slice(0, i), { ...bs[i], text: before }, nb, ...bs.slice(i + 1)]
      })
      setActive({ id: nb.id, caret: 'start' })
    },
    below: (id, t = '', caret: Caret = 'end') => {
      const nb = makeBlock(t)
      setBlocks((bs) => {
        const i = bs.findIndex((b) => b.id === id)
        return i < 0 ? bs : [...bs.slice(0, i + 1), nb, ...bs.slice(i + 1)]
      })
      setActive({ id: nb.id, caret })
    },
    remove: (id) => {
      snap()
      const bs = blocksRef.current
      const i = bs.findIndex((b) => b.id === id)
      const next = bs[i - 1] ?? bs[i + 1]
      setBlocks(bs.length > 1 ? bs.filter((b) => b.id !== id) : [makeBlock('')])
      setActive(next ? { id: next.id, caret: 'end' } : null)
    },
    step: (id, dir) => {
      const bs = blocksRef.current
      const j = bs.findIndex((b) => b.id === id) + dir
      if (bs[j]) setActive({ id: bs[j].id, caret: dir < 0 ? 'end' : 'start' })
    },
    move: (id, dir) => {
      snap()
      setBlocks((bs) => {
        const i = bs.findIndex((b) => b.id === id)
        const j = i + dir
        if (i < 0 || j < 0 || j >= bs.length) return bs
        const out = [...bs]
        ;[out[i], out[j]] = [out[j], out[i]]
        return out
      })
    },
    paste: (id, texts) => {
      const made = texts.slice(1).map((t) => makeBlock(t))
      setBlocks((bs) => {
        const i = bs.findIndex((b) => b.id === id)
        return i < 0 ? bs : [...bs.slice(0, i), { ...bs[i], text: texts[0] }, ...made, ...bs.slice(i + 1)]
      })
      const last = made[made.length - 1]
      if (last) setActive({ id: last.id, caret: 'end' })
    },
    openItem: (target) => { useLibrary.getState().open(target) },
  }), [item.id, snap])

  const blockMenu = (id: number, fn: 'dup' | 'del' | 'up' | 'down' | Turn) => {
    setMenu(null)
    if (fn === 'del') return api.remove(id)
    if (fn === 'up' || fn === 'down') return api.move(id, fn === 'up' ? -1 : 1)
    snap()
    setBlocks((bs) => {
      const i = bs.findIndex((b) => b.id === id)
      if (i < 0) return bs
      if (fn === 'dup') return [...bs.slice(0, i + 1), makeBlock(bs[i].text), ...bs.slice(i + 1)]
      return bs.map((b) => (b.id === id ? { ...b, text: turnInto(b.text, fn) } : b))
    })
  }

  // close the block menu on any outside click
  useEffect(() => {
    if (menu === null) return
    const close = (e: MouseEvent) => { if (!(e.target as HTMLElement).closest('.blk-menu, .blk-grip')) setMenu(null) }
    window.addEventListener('mousedown', close)
    return () => window.removeEventListener('mousedown', close)
  }, [menu])

  const toSource = () => { setSource(serialize(blocks)); setMode('source') }
  const toEdit = () => { setBlocks(start(source)); setMode('edit'); setActive(null) }

  const addAtEnd = () => {
    const last = blocks[blocks.length - 1]
    if (last && last.text.trim() === '') setActive({ id: last.id, caret: 'end' })
    else api.below(last.id)
  }

  const deferred = useDeferredValue(blocks)
  const words = useMemo(() => countWords(mode === 'edit' ? deferred.map((b) => b.text).join('\n\n') : source), [deferred, mode, source])
  const heads = useMemo(() => outline(deferred), [deferred])

  const jump = (index: number) => {
    setContents(false)
    const id = blocks[index]?.id
    if (id !== undefined) box.current?.querySelector(`[data-block="${id}"]`)?.scrollIntoView({ block: 'start', behavior: 'smooth' })
  }

  return (
    <div className={`page-editor font-${font}${wide ? ' wide' : ''}`} ref={box}>
      <div className="page-bar" role="toolbar" aria-label="Page tools">
        <div className="seg" role="group" aria-label="View">
          <button className={mode === 'edit' ? 'on' : ''} aria-pressed={mode === 'edit'} onClick={mode === 'edit' ? undefined : toEdit}>Write</button>
          <button className={mode === 'source' ? 'on' : ''} aria-pressed={mode === 'source'} onClick={mode === 'source' ? undefined : toSource}>Markdown</button>
        </div>
        <div className="menu-root">
          <button className="btn ghost" aria-expanded={contents} onClick={() => setContents(!contents)} disabled={mode === 'source'}>Contents</button>
          {contents && (
            <div className="card menu contents-pop" role="menu" onMouseLeave={() => setContents(false)}>
              {heads.length === 0 && <div className="hint" style={{ padding: 8 }}>Add headings (type /h1) and they list here.</div>}
              {heads.map((h) => <button key={h.block} role="menuitem" style={{ paddingLeft: 10 + (h.level - 1) * 14 }} onClick={() => jump(h.block)}>{h.text}</button>)}
            </div>
          )}
        </div>
        <span className="grow" />
        {canUndo && <button className="btn ghost" onClick={undo} title="Undo the last block change (Ctrl+Z)">Undo</button>}
        <button className="btn ghost" onClick={() => setStyle({ font: font === 'serif' ? 'sans' : 'serif' })} title="Switch between a book-like and an app-like typeface"><span className={font === 'serif' ? 'ico-serif' : ''}>Aa</span> {font === 'serif' ? 'Serif' : 'Sans'}</button>
        <button className="btn ghost" aria-pressed={wide} onClick={() => setStyle({ wide: !wide })} title="Use the full width of the window">{wide ? 'Narrow' : 'Wide'}</button>
        <span className={`save-state ${status}`} role="status">{STATUS[status]}</span>
      </div>

      {mode === 'source' ? (
        <textarea
          className="page-source" aria-label="Markdown source" spellCheck={false} value={source}
          onChange={(e) => { setSource(e.target.value); onText(e.target.value.endsWith('\n') ? e.target.value : e.target.value + '\n') }}
        />
      ) : (
        <div className="page-sheet">
          {blocks.map((b, i) => (
            <div key={b.id} className={`blk-row${flash === b.id ? ' flash' : ''}`}>
              <div className="blk-gutter">
                <button className="blk-add" title="Add a block below" aria-label="Add a block below" onClick={() => api.below(b.id, '/', 'end')}>+</button>
                <button className="blk-grip" title="Block options" aria-label="Block options" aria-expanded={menu === b.id} onClick={() => setMenu(menu === b.id ? null : b.id)}>⋮⋮</button>
                {menu === b.id && (
                  <div className={`card menu blk-menu${i >= blocks.length - 3 && blocks.length > 4 ? ' up' : ''}`} role="menu">
                    <div className="menu-label">Turn into</div>
                    <div className="turn-grid">{TURN_MENU.map(([t, label]) => <button key={t} role="menuitem" onClick={() => blockMenu(b.id, t)}>{label}</button>)}</div>
                    <hr />
                    <button role="menuitem" onClick={() => blockMenu(b.id, 'dup')}>Duplicate</button>
                    <button role="menuitem" disabled={i === 0} onClick={() => blockMenu(b.id, 'up')}>Move up <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>↑</kbd></button>
                    <button role="menuitem" disabled={i === blocks.length - 1} onClick={() => blockMenu(b.id, 'down')}>Move down <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>↓</kbd></button>
                    <button role="menuitem" className="danger" onClick={() => blockMenu(b.id, 'del')}>Delete</button>
                  </div>
                )}
              </div>
              <BlockView block={b} active={active?.id === b.id} caret={active?.id === b.id ? active.caret : undefined} only={blocks.length === 1} api={api} />
            </div>
          ))}
          <div className="page-tail" onClick={addAtEnd} role="button" tabIndex={0} aria-label="Add a block at the end" onKeyDown={(e) => e.key === 'Enter' && addAtEnd()} />
        </div>
      )}
      <div className="page-foot hint">{words.toLocaleString()} {words === 1 ? 'word' : 'words'}{words >= 200 ? ` · ${Math.max(1, Math.round(words / 220))} min read` : ''}</div>
    </div>
  )
}
