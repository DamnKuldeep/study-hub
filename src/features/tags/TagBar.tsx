import { useId, useState } from 'react'
import { ipc } from '../../core/ipc'
import { attempt } from '../../core/ui/toast'
import { useLibrary } from '../library/store'
import './tags.css'

/** The tags on one item: click × to remove one, type in the box and press Enter to add. */
export function TagBar({ itemId }: { itemId: string }) {
  const mine = useLibrary((s) => s.itemTags[itemId]) ?? []
  const all = useLibrary((s) => s.tags)
  const load = useLibrary((s) => s.load)
  const [text, setText] = useState('')
  const listId = useId()

  const add = async () => {
    const name = text.trim()
    if (!name) return
    if (await attempt(() => ipc.addTag(itemId, name))) {
      setText('')
      await load()
    }
  }
  const remove = async (name: string) => {
    if (await attempt(() => ipc.removeTag(itemId, name))) await load()
  }

  return (
    <div className="tag-bar">
      {mine.map((t) => (
        <span key={t} className="tag">
          #{t}
          <button aria-label={`Remove tag ${t}`} title="Remove tag" onClick={() => remove(t)}>×</button>
        </span>
      ))}
      <input
        className="tag-input" list={listId} placeholder={mine.length ? 'Add tag' : 'Add a tag'} aria-label="Add a tag" maxLength={40}
        value={text} onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => { if (e.key === 'Enter') add() }}
        onBlur={add}
      />
      <datalist id={listId}>{all.filter((t) => !mine.includes(t.name)).map((t) => <option key={t.name} value={t.name} />)}</datalist>
    </div>
  )
}
