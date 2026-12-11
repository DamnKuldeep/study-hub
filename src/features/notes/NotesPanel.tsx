import { useCallback, useEffect, useState } from 'react'
import { ipc } from '../../core/ipc'
import { anchorToTime, formatClock, timeToAnchor } from '../../core/format'
import { PageField } from '../../core/ui/PageField'
import { TimeField } from '../../core/ui/TimeField'
import { attempt, toast } from '../../core/ui/toast'
import type { Note } from '../../core/types'
import './notes.css'
import { Doodle } from '../../core/ui/Doodles'

interface Props {
  itemId: string
  /** For videos: returns the current second, so a note can be pinned to it. */
  currentSecond?: () => number
  /** Called when a pinned note's time is clicked. */
  onJump?: (seconds: number) => void
  /** For documents: returns the page on screen, so a note can be pinned to it. */
  currentPage?: () => number
  /** Called when a pinned note's page is clicked. */
  onJumpPage?: (page: number) => void
  /** Called after a note has been added. */
  onAdded?: () => void
}

export function NotesPanel({ itemId, currentSecond, onJump, currentPage, onJumpPage, onAdded }: Props) {
  const paged = !!currentPage
  const [notes, setNotes] = useState<Note[]>([])
  const [draft, setDraft] = useState('')
  /** null = untouched (the time is captured when you start typing); '' = deliberately no time. */
  const [pin, setPin] = useState<string | null>(null)
  const [editing, setEditing] = useState<string | null>(null)
  const [editText, setEditText] = useState('')
  const [editTime, setEditTime] = useState('')

  const now = () => (paged ? String(currentPage!()) : formatClock(currentSecond?.() ?? 0))
  /** Turn what's typed in the pin field into a stored anchor (undefined = not valid). */
  const toAnchor = (text: string): string | null | undefined => {
    if (!paged) return timeToAnchor(text)
    const t = text.trim()
    if (!t) return null
    return /^\d{1,6}$/.test(t) && Number(t) >= 1 ? `p:${Number(t)}` : undefined
  }
  const pinned = currentSecond || paged
  const refresh = useCallback(async () => {
    const list = await attempt(() => ipc.listNotes(itemId))
    if (list) setNotes(list)
  }, [itemId])
  useEffect(() => { refresh() }, [refresh])

  const add = async () => {
    if (!draft.trim()) return
    const anchor = toAnchor(pin ?? '')
    if (anchor === undefined) return toast.error(paged ? 'That page number is not valid.' : 'That time is not valid. Use mm:ss.')
    if (await attempt(() => ipc.addNote(itemId, anchor, draft))) {
      setDraft('')
      setPin(null)
      refresh()
      onAdded?.()
    }
  }

  const startEdit = (n: Note) => {
    setEditing(n.id)
    setEditText(n.body)
    setEditTime(paged ? (n.anchor?.startsWith('p:') ? n.anchor.slice(2) : '') : anchorToTime(n.anchor))
  }

  const saveEdit = async (n: Note) => {
    const anchor = pinned ? toAnchor(editTime) : n.anchor
    if (anchor === undefined) return toast.error(paged ? 'That page number is not valid.' : 'That time is not valid. Use mm:ss.')
    const ok = await attempt(async () => {
      await ipc.updateNote(n.id, editText)
      if (anchor !== n.anchor) await ipc.setNoteAnchor(n.id, anchor)
      return true
    })
    if (ok) {
      setEditing(null)
      refresh()
    }
  }

  return (
    <aside className="notes">
      <div className="note-form">
        <textarea
          className="input" rows={3} placeholder={currentSecond ? 'Write a note. It pins to the time you start typing.' : paged ? 'Write a note. It pins to the page you are on.' : 'Write a note'}
          value={draft}
          onFocus={() => pinned && pin === null && setPin(now())}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => (e.ctrlKey || e.metaKey) && e.key === 'Enter' && add()}
        />
        {pinned && (
          <div className="pin-row">
            <span className="hint">{paged ? 'Page' : 'Time'}</span>
            {paged ? <PageField value={pin ?? ''} onChange={setPin} now={now} /> : <TimeField value={pin ?? ''} onChange={setPin} now={now} />}
          </div>
        )}
        <div className="row" style={{ alignItems: 'center', justifyContent: 'space-between' }}>
          <span className="hint">Ctrl+Enter to save</span>
          <button className="btn primary" disabled={!draft.trim()} onClick={add}>Add note</button>
        </div>
      </div>

      <div className="note-list">
        {notes.length === 0 && <div className="mini-empty"><Doodle name="pencil" size={64} /><p className="hint">No notes yet. Write one, and it stays with this file.</p></div>}
        {notes.map((n) => {
          const t = n.anchor?.startsWith('t:') ? Number(n.anchor.slice(2)) : null
          const pg = n.anchor?.startsWith('p:') ? Number(n.anchor.slice(2)) : null
          return (
            <div key={n.id} className="note">
              {editing === n.id ? (
                <>
                  <textarea className="input" rows={3} value={editText} onChange={(e) => setEditText(e.target.value)} />
                  {pinned && (paged ? <PageField value={editTime} onChange={setEditTime} now={now} /> : <TimeField value={editTime} onChange={setEditTime} now={now} />)}
                  <div className="row">
                    <button className="btn primary" onClick={() => saveEdit(n)}>Save</button>
                    <button className="btn" onClick={() => setEditing(null)}>Cancel</button>
                  </div>
                </>
              ) : (
                <>
                  {pg !== null && <button className="chip stamp" title="Go to this page" onClick={() => onJumpPage?.(pg)}>p. {pg}</button>}
                  {t !== null && <button className="chip stamp" title="Jump to this moment" onClick={() => onJump?.(t)}>{formatClock(t)}</button>}
                  <p className="note-body">{n.body}</p>
                  <div className="note-actions">
                    <button className="link" onClick={() => startEdit(n)}>Edit</button>
                    <button className="link" onClick={async () => { await attempt(() => ipc.deleteNote(n.id)); refresh() }}>Delete</button>
                  </div>
                </>
              )}
            </div>
          )
        })}
      </div>
    </aside>
  )
}
