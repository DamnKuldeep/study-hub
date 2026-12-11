import { useEffect, useRef, useState } from 'react'
import { ipc } from '../../core/ipc'
import type { FolderNode, Item, Scope, ScopeInfo } from '../../core/types'
import { useLibrary } from '../library/store'
import { scopeLabel } from './scope'
import { TranscriptBar } from './TranscriptBar'
import { extrasOf, useAsk } from './store'

const without = (list: string[] | undefined, id: string) => (list ?? []).filter((x) => x !== id)
const toggled = (list: string[] | undefined, id: string) => ((list ?? []).includes(id) ? without(list, id) : [...(list ?? []), id])

/** The sources the AI reads: the open file or video, which stays, and anything added, as removable chips. */
export function SourceBar() {
  const { scope, focus, addSources, run, titles, loadTitles } = useAsk()
  const { folders } = useLibrary()
  const [open, setOpen] = useState(false)
  const [info, setInfo] = useState<ScopeInfo | null>(null)
  const box = useRef<HTMLDivElement>(null)
  const key = JSON.stringify(scope)
  const extra = extrasOf(scope, focus)
  useEffect(() => { loadTitles(scope.items ?? []) }, [key, loadTitles]) // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { ipc.aiScopeInfo(scope).then(setInfo).catch(() => setInfo(null)) }, [key]) // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    if (!open) return
    const close = (e: MouseEvent) => !box.current?.contains(e.target as Node) && setOpen(false)
    const esc = (e: KeyboardEvent) => e.key === 'Escape' && setOpen(false)
    window.addEventListener('mousedown', close)
    window.addEventListener('keydown', esc)
    return () => { window.removeEventListener('mousedown', close); window.removeEventListener('keydown', esc) }
  }, [open])

  const chips: { id: string; label: string; remove: () => void }[] = [
    ...(extra.items ?? []).map((id) => ({ id: `i${id}`, label: titles[id] ?? 'a file', remove: () => addSources({ ...extra, items: without(extra.items, id) }) })),
    ...(extra.folders ?? []).map((id) => ({ id: `f${id}`, label: scopeLabel({ folders: [id] }, folders), remove: () => addSources({ ...extra, folders: without(extra.folders, id) }) })),
    ...(extra.tags ?? []).map((t) => ({ id: `t${t}`, label: `#${t}`, remove: () => addSources({ ...extra, tags: without(extra.tags, t) }) })),
  ]
  const added = chips.length
  return (
    <div className="sourcebar" ref={box}>
      <div className="chips">
        {focus && <span className="chip-src locked" title="The file or video you have open. It is always read."><span className="trunc">{titles[focus] ?? 'this file'}</span></span>}
        {chips.map((c) => (
          <span key={c.id} className="chip-src">
            <span className="trunc">{c.label}</span>
            <button aria-label={`Stop reading ${c.label}`} disabled={!!run} onClick={c.remove}>✕</button>
          </span>
        ))}
        <button className="chip-add" disabled={!!run} aria-expanded={open} onClick={() => setOpen(!open)}>+ Add sources</button>
      </div>
      <p className="hint source-info">
        {added ? `Plus ${added} added · ` : ''}
        {info ? (info.passages === 0 ? 'No readable text yet' : `${info.items} ${info.items === 1 ? 'file' : 'files'} · ${info.passages} passages`) : ''}
      </p>
      <TranscriptBar scope={scope} />
      {open && (
        <div className="card source-pop" role="dialog" aria-label="Add sources">
          <Picker scope={extra} focus={focus} onChange={addSources} />
        </div>
      )}
    </div>
  )
}

/** Choose more sources to read alongside the open file. `scope` is only what was added. */
function Picker({ scope, focus, onChange }: { scope: Scope; focus: string | null; onChange: (s: Scope) => void }) {
  const { folders, tags } = useLibrary()
  const [q, setQ] = useState('')
  const [found, setFound] = useState<Item[] | null>(null)
  const [openIds, setOpenIds] = useState<Record<string, boolean>>({})
  const [files, setFiles] = useState<Record<string, Item[]>>({})
  const byId = new Map(folders.map((f) => [f.id, f]))

  useEffect(() => {
    const text = q.trim()
    if (!text) { setFound(null); return }
    const t = setTimeout(() => {
      ipc.search(text, { parts: ['item'] }).then((hits) => Promise.all(hits.filter((h) => h.kind === 'item').slice(0, 25).map((h) => ipc.getItem(h.item_id).catch(() => null)))).then((l) => setFound(l.filter((x): x is Item => !!x)))
    }, 200)
    return () => clearTimeout(t)
  }, [q])

  const folderOn = (id: string | null): boolean => {
    for (let cur = id ? byId.get(id) : undefined; cur; cur = cur.parent_id ? byId.get(cur.parent_id) : undefined) if (scope.folders?.includes(cur.id)) return true
    return id === null && !!scope.folders?.includes('unsorted')
  }
  const itemCovered = (i: Item) => !!(i.parent_id && scope.items?.includes(i.parent_id)) || folderOn(i.folder_id)
  const itemOn = (i: Item) => i.id === focus || !!scope.items?.includes(i.id) || itemCovered(i)

  const expand = async (key: string, load: () => Promise<Item[]>) => {
    const next = !openIds[key]
    setOpenIds({ ...openIds, [key]: next })
    if (next && !files[key]) setFiles({ ...files, [key]: await load().catch(() => []) })
  }

  const fileRow = (i: Item, depth: number) => {
    const isList = i.kind === 'playlist'
    const key = `p${i.id}`
    return (
      <div key={i.id}>
        <div className="pick-row" style={{ paddingLeft: depth * 16 }}>
          {isList ? <button className="chev" aria-label="Show videos" onClick={() => expand(key, () => ipc.playlistVideos(i.id))}>{openIds[key] ? '▾' : '▸'}</button> : <span className="chev" />}
          <label><input type="checkbox" checked={itemOn(i)} disabled={i.id === focus || itemCovered(i)} onChange={() => onChange({ ...scope, items: toggled(scope.items, i.id) })} /><span className="trunc">{i.title}</span></label>
          {isList && <span className="hint">{i.child_count}</span>}
        </div>
        {isList && openIds[key] && (files[key] ?? []).map((v) => fileRow(v, depth + 1))}
      </div>
    )
  }

  const folderRow = (f: FolderNode, depth: number): React.ReactNode => {
    const key = `f${f.id}`
    return (
      <div key={f.id}>
        <div className="pick-row" style={{ paddingLeft: depth * 16 }}>
          <button className="chev" aria-label="Show contents" onClick={() => expand(key, () => ipc.listItems(f.id))}>{openIds[key] ? '▾' : '▸'}</button>
          <label><input type="checkbox" checked={folderOn(f.id)} disabled={folderOn(f.parent_id) } onChange={() => onChange({ ...scope, folders: toggled(scope.folders, f.id) })} /><strong className="trunc">{f.name}</strong></label>
          <span className="hint">{f.item_count || ''}</span>
        </div>
        {openIds[key] && (
          <>
            {folders.filter((c) => c.parent_id === f.id).map((c) => folderRow(c, depth + 1))}
            {(files[key] ?? []).map((i) => fileRow(i, depth + 1))}
          </>
        )}
      </div>
    )
  }

  return (
    <div className="picker">
      <input className="input" placeholder="Find a file to add…" aria-label="Find a file" value={q} onChange={(e) => setQ(e.target.value)} autoFocus />
      {found ? (
        found.length === 0 ? <p className="hint">No file matches.</p> : found.map((i) => fileRow(i, 0))
      ) : (
        <>
          {folders.filter((f) => !f.parent_id).map((f) => folderRow(f, 0))}
          <div>
            <div className="pick-row">
              <button className="chev" aria-label="Show contents" onClick={() => expand('unsorted', () => ipc.listItems(null))}>{openIds.unsorted ? '▾' : '▸'}</button>
              <label><input type="checkbox" checked={!!scope.folders?.includes('unsorted')} onChange={() => onChange({ ...scope, folders: toggled(scope.folders, 'unsorted') })} /><strong>Unsorted files</strong></label>
            </div>
            {openIds.unsorted && (files.unsorted ?? []).map((i) => fileRow(i, 1))}
          </div>
          {tags.length > 0 && <p className="nav-label">Tags</p>}
          {tags.map((t) => (
            <div key={t.name} className="pick-row"><span className="chev" /><label><input type="checkbox" checked={!!scope.tags?.includes(t.name)} onChange={() => onChange({ ...scope, tags: toggled(scope.tags, t.name) })} /><span className="trunc">#{t.name}</span></label><span className="hint">{t.count}</span></div>
          ))}
        </>
      )}
    </div>
  )
}
