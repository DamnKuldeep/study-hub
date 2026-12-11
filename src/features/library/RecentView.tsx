import { useEffect, useState } from 'react'
import { ipc } from '../../core/ipc'
import { EmptyState } from '../../core/ui/EmptyState'
import { Doodle } from '../../core/ui/Doodles'
import { ItemRow } from './ItemRow'
import { useLibrary } from './store'
import { ViewToggle } from '../../core/ui/ViewToggle'
import { useLayout } from '../../core/layout'

function greeting(name: string): string {
  const h = new Date().getHours()
  const who = name.trim()
  if (h < 5) return who ? `Still up, ${who}?` : 'Still up?'
  const hello = h < 12 ? 'Good morning' : h < 18 ? 'Good afternoon' : 'Good evening'
  return who ? `${hello}, ${who}` : hello
}

export function RecentView() {
  const { items, folders } = useLibrary()
  const [who, setWho] = useState('')
  useEffect(() => { ipc.getSetting('display_name').then((v) => setWho(v ?? '')).catch(() => {}) }, [])
  const listClass = useLayout((s) => (s.listView === 'grid' ? 'list grid' : 'list'))
  const name = (id: string | null) => folders.find((f) => f.id === id)?.name ?? 'Unsorted'
  return (
    <section className="view">
      <header className="hero">
        <div className="hero-text">
          <h1>{greeting(who)}</h1>
          <p>{items.length === 0 ? 'A fresh notebook. Add something to study and it will show up here.' : 'Pick up where you left off.'}</p>
        </div>
        <div className="hero-doodles" aria-hidden="true">
          <span className="d1"><Doodle name="book" size={100} /></span>
          <span className="d2"><Doodle name="atom" size={72} /></span>
          <span className="d3"><Doodle name="bulb" size={72} /></span>
          <span className="d4"><Doodle name="pencil" size={76} /></span>
        </div>
      </header>
      {items.length === 0 ? (
        <EmptyState doodle="book" title="Your library is empty">Create a folder on the left, then add files or drag them in. What you open lands here, so you can pick up where you left off.</EmptyState>
      ) : (
        <>
          <div className="section-row"><h2 className="section-title">Recently opened</h2><ViewToggle /></div>
          <div className={listClass}>{items.map((i) => <ItemRow key={i.id} item={i} where={name(i.folder_id)} />)}</div>
        </>
      )}
    </section>
  )
}
