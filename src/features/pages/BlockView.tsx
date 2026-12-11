import { memo, useLayoutEffect, useMemo, useRef, useState, type ClipboardEvent, type KeyboardEvent } from 'react'
import { openUrl } from '@tauri-apps/plugin-opener'
import type { Item } from '../../core/types'
import { kindOf, onEnter, parseBlocks, toggleTodo, turnInto, wrap, type Block, type Turn } from './blocks'
import { filterSlash, type SlashCommand } from './commands'
import { LinkPicker } from './LinkPicker'
import { PageDiagram } from './PageDiagram'
import { renderBlock } from './render'
import { SlashMenu } from './SlashMenu'

export type Caret = number | 'start' | 'end'

/** What a block can ask the page to do. */
export interface BlockApi {
  activate: (id: number, caret?: Caret) => void
  deactivate: (id: number) => void
  change: (id: number, text: string) => void
  split: (id: number, before: string, after: string) => void
  below: (id: number, text?: string, caret?: Caret) => void
  remove: (id: number) => void
  step: (id: number, dir: -1 | 1) => void
  move: (id: number, dir: -1 | 1) => void
  paste: (id: number, texts: string[]) => void
  openItem: (id: string) => void
  pageId: string
}

interface Props {
  block: Block
  active: boolean
  caret?: Caret
  only: boolean
  api: BlockApi
}

const STRIP: [Turn, string, string][] = [['text', 'T', 'Text'], ['h1', 'H1', 'Heading 1'], ['h2', 'H2', 'Heading 2'], ['bullet', '•', 'Bulleted list'], ['number', '1.', 'Numbered list'], ['todo', '☑', 'To-do list'], ['quote', '❝', 'Quote']]
const INLINE: [string, string, string, string?][] = [['**', 'B', 'Bold (Ctrl+B)'], ['*', 'I', 'Italic (Ctrl+I)'], ['`', '</>', 'Code (Ctrl+E)'], ['==', 'H', 'Highlight (Ctrl+Shift+H)'], ['~~', 'S', 'Strikethrough (Ctrl+Shift+X)']]

function BlockViewBase({ block, active, caret, only, api }: Props) {
  const { id, text } = block
  const area = useRef<HTMLTextAreaElement>(null)
  const sel = useRef<[number, number] | null>(null)
  const [slash, setSlash] = useState<{ index: number } | null>(null)
  const [picker, setPicker] = useState<{ from: number; to: number } | null>(null)
  const kind = kindOf(text)

  const slashItems = useMemo(() => {
    const m = /^\/([^\n]*)$/.exec(text)
    return m ? filterSlash(m[1]) : null
  }, [text])
  const slashOpen = active && !!slashItems && !!slash && !picker

  // Open the "/" menu as soon as the block holds only a slash command; close it when it stops being one.
  useLayoutEffect(() => {
    if (!active) { setSlash(null); return }
    if (slashItems && (slashItems.length > 0 || text.length > 1)) setSlash((s) => s ?? { index: 0 })
    else setSlash(null)
  }, [active, slashItems, text.length])

  // keep the textarea as tall as its text
  useLayoutEffect(() => {
    const el = area.current
    if (!el) return
    el.style.height = '0px'
    el.style.height = `${el.scrollHeight}px`
  }, [text, active])

  // focus and place the caret when the block becomes the one being edited
  useLayoutEffect(() => {
    if (!active) return
    const el = area.current
    if (!el) return
    el.focus({ preventScroll: false })
    const pos = caret === 'start' ? 0 : typeof caret === 'number' ? Math.min(caret, el.value.length) : el.value.length
    el.setSelectionRange(pos, pos)
  }, [active, caret])

  useLayoutEffect(() => {
    if (sel.current && area.current) {
      area.current.setSelectionRange(sel.current[0], sel.current[1])
      sel.current = null
    }
  })

  const set = (t: string, a?: number, b?: number) => {
    if (a !== undefined) sel.current = [a, b ?? a]
    api.change(id, t)
  }

  const apply = (c: SlashCommand) => {
    setSlash(null)
    if (c.picker === 'link') { setPicker({ from: 0, to: text.length }); return }
    const at = c.template.indexOf('|')
    const t = c.template.replace('|', '')
    set(t, at < 0 ? t.length : at)
  }

  const insertLink = (item: Item) => {
    const r = picker
    setPicker(null)
    if (!r) return
    const md = `[${item.title.replace(/[[\]]/g, '')}](#item/${item.id})`
    const next = text.slice(0, r.from) + md + text.slice(r.to)
    set(next, r.from + md.length)
    area.current?.focus()
  }

  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    const el = e.currentTarget
    const s = el.selectionStart
    const en = el.selectionEnd
    const mod = e.ctrlKey || e.metaKey
    const key = e.key

    if (slashOpen && slashItems) {
      if (key === 'ArrowDown') { e.preventDefault(); setSlash({ index: Math.min(slashItems.length - 1, slash!.index + 1) }); return }
      if (key === 'ArrowUp') { e.preventDefault(); setSlash({ index: Math.max(0, slash!.index - 1) }); return }
      if (key === 'Enter' || key === 'Tab') {
        if (slashItems[slash!.index]) { e.preventDefault(); apply(slashItems[slash!.index]); return }
      }
      if (key === 'Escape') { e.preventDefault(); setSlash(null); return }
    }

    if (mod && !e.shiftKey && !e.altKey) {
      const k = key.toLowerCase()
      const marks: Record<string, [string, string?]> = { b: ['**'], i: ['*'], e: ['`'] }
      if (marks[k]) {
        e.preventDefault()
        const w = wrap(el.value, s, en, marks[k][0], marks[k][1])
        set(w.text, w.start, w.end)
        return
      }
      if (key === 'Enter') { e.preventDefault(); api.below(id); return }
    }
    if (mod && e.shiftKey && (key === 'ArrowUp' || key === 'ArrowDown')) { e.preventDefault(); api.move(id, key === 'ArrowUp' ? -1 : 1); return }
    if (mod && e.shiftKey) {
      const k = key.toLowerCase()
      const marks: Record<string, string> = { h: '==', x: '~~' }
      if (marks[k]) {
        e.preventDefault()
        const w = wrap(el.value, s, en, marks[k])
        set(w.text, w.start, w.end)
        return
      }
    }

    if (key === 'Enter' && !e.shiftKey && !mod && !e.altKey) {
      const value = en > s ? el.value.slice(0, s) + el.value.slice(en) : el.value
      const r = onEnter(value, s)
      if (r.act === 'native') return
      e.preventDefault()
      if (r.act === 'edit') set(r.text, r.caret)
      else if (r.act === 'leave') { api.change(id, r.text); api.below(id, '', 'start') }
      else api.split(id, r.before, r.after)
      return
    }

    if (key === 'Backspace' && s === 0 && en === 0 && el.value === '' && !only) {
      e.preventDefault()
      api.remove(id)
      return
    }

    if (key === 'ArrowUp' && !e.shiftKey && !mod && s === en && !el.value.slice(0, s).includes('\n')) { e.preventDefault(); api.step(id, -1); return }
    if (key === 'ArrowDown' && !e.shiftKey && !mod && s === en && !el.value.slice(en).includes('\n')) { e.preventDefault(); api.step(id, 1); return }

    if (key === 'Tab' && !mod && (kind === 'bullet' || kind === 'number' || kind === 'todo' || kind === 'code' || kind === 'quote')) {
      e.preventDefault()
      const v = el.value
      const from = v.lastIndexOf('\n', s - 1) + 1
      const nl = v.indexOf('\n', en)
      const to = nl === -1 ? v.length : nl
      const lines = v.slice(from, to).split('\n')
      if (kind === 'code' && !e.shiftKey && s === en) { set(v.slice(0, s) + '  ' + v.slice(en), s + 2); return }
      const out = lines.map((l) => (e.shiftKey ? l.replace(/^ {1,2}/, '') : '  ' + l))
      const delta = out.join('\n').length - lines.join('\n').length
      set(v.slice(0, from) + out.join('\n') + v.slice(to), Math.max(from, s + (e.shiftKey ? Math.min(0, delta) : 2)), en + delta)
      return
    }

    if (key === 'Escape') { e.preventDefault(); el.blur() }
  }

  const onChange = (v: string, caretAt: number) => {
    // typing [[ opens the file picker
    if (v.slice(caretAt - 2, caretAt) === '[[') {
      api.change(id, v)
      setPicker({ from: caretAt - 2, to: caretAt })
      return
    }
    api.change(id, v)
  }

  const onPaste = (e: ClipboardEvent<HTMLTextAreaElement>) => {
    const el = e.currentTarget
    const clip = e.clipboardData.getData('text/plain')
    if (!clip) return
    if (/^https?:\/\/\S+$/.test(clip.trim()) && el.selectionStart !== el.selectionEnd) {
      e.preventDefault()
      const sel2 = el.value.slice(el.selectionStart, el.selectionEnd)
      const md = `[${sel2}](${clip.trim()})`
      set(el.value.slice(0, el.selectionStart) + md + el.value.slice(el.selectionEnd), el.selectionStart + md.length)
      return
    }
    if (/\n\s*\n/.test(clip) && !/^(`{3}|~{3})/.test(el.value.trim())) {
      e.preventDefault()
      const parts = parseBlocks(clip.replace(/\r\n?/g, '\n')).map((b) => b.text)
      const before = el.value.slice(0, el.selectionStart)
      const after = el.value.slice(el.selectionEnd)
      if (parts.length <= 1) api.change(id, before + (parts[0] ?? '') + after)
      else api.paste(id, [before + parts[0], ...parts.slice(1, -1), parts[parts.length - 1] + after])
    }
  }

  const html = useMemo(() => (active || kind === 'mermaid' || kind === 'empty' ? '' : renderBlock(text)), [active, kind, text])

  const onRenderedClick = (e: React.MouseEvent<HTMLDivElement>) => {
    const t = e.target as HTMLElement
    if (t instanceof HTMLInputElement && t.type === 'checkbox') {
      e.preventDefault(); e.stopPropagation()
      api.change(id, toggleTodo(text, Number(t.dataset.todo ?? 0)))
      return
    }
    const a = t.closest('a')
    if (a) {
      e.preventDefault(); e.stopPropagation()
      const href = a.getAttribute('href') ?? ''
      if (href.startsWith('#item/')) api.openItem(href.slice(6))
      else if (/^https?:\/\//i.test(href)) openUrl(href).catch(() => {})
      return
    }
    if (t.closest('summary')) return // folding a toggle is not editing it
    api.activate(id, 'end')
  }

  const turn = (to: Turn) => api.change(id, turnInto(text, to))
  const inline = (open: string, close?: string) => {
    const el = area.current
    if (!el) return
    const w = wrap(el.value, el.selectionStart, el.selectionEnd, open, close)
    set(w.text, w.start, w.end)
    el.focus()
  }

  return (
    <div className={`blk blk-${kind}${active ? ' editing' : ''}`} data-block={id}>
      <div className="blk-body">
        {active ? (
          <>
            <textarea
              ref={area} className="blk-edit" rows={1} value={text} spellCheck
              placeholder={only || text === '' ? "Type '/' for blocks, or just write" : undefined}
              aria-label="Block text"
              onChange={(e) => onChange(e.target.value, e.target.selectionStart)}
              onKeyDown={onKeyDown}
              onPaste={onPaste}
              onBlur={() => { if (!picker && !slashOpen) api.deactivate(id) }}
            />
            {slashOpen && slashItems && <SlashMenu items={slashItems} index={slash!.index} onPick={apply} onHover={(i) => setSlash({ index: i })} />}
            {picker && <LinkPicker exclude={api.pageId} onPick={insertLink} onClose={() => { setPicker(null); area.current?.focus() }} />}
            {kind !== 'empty' && !slashItems && (
              <div className="blk-strip" onMouseDown={(e) => e.preventDefault()} role="toolbar" aria-label="Format">
                {STRIP.map(([t, label, title]) => <button key={t} className="btn ghost" title={title} aria-label={title} onClick={() => turn(t)}>{label}</button>)}
                <span className="strip-sep" aria-hidden="true" />
                {INLINE.map(([open, label, title, close]) => <button key={title} className="btn ghost" title={title} aria-label={title} onClick={() => inline(open, close)}><span className={`strip-${title.split(' ')[0].toLowerCase()}`}>{label}</span></button>)}
                <button className="btn ghost" title="Link to a file ([[)" aria-label="Link to a file" onClick={() => { const el = area.current; if (el) setPicker({ from: el.selectionStart, to: el.selectionEnd }) }}>↗</button>
              </div>
            )}
          </>
        ) : kind === 'mermaid' ? (
          <div onClick={() => api.activate(id, 'end')} role="button" tabIndex={0} onKeyDown={(e) => e.key === 'Enter' && api.activate(id, 'end')}>
            <PageDiagram code={text.trim().replace(/^(`{3,}|~{3,})\s*mermaid[^\n]*\n/i, '').replace(/\n?(`{3,}|~{3,})\s*$/, '')} />
          </div>
        ) : kind === 'empty' ? (
          <div className="blk-empty" onClick={() => api.activate(id, 'end')} role="button" tabIndex={0} aria-label="Empty line, click to write" onKeyDown={(e) => e.key === 'Enter' && api.activate(id, 'end')}>
            {only && <span className="blk-hint">Click here and start writing, or type / for blocks</span>}
          </div>
        ) : (
          <div className="md" onClick={onRenderedClick} dangerouslySetInnerHTML={{ __html: html }} />
        )}
      </div>
    </div>
  )
}

export const BlockView = memo(BlockViewBase, (a, b) => a.block.text === b.block.text && a.active === b.active && a.caret === b.caret && a.only === b.only && a.api === b.api)
