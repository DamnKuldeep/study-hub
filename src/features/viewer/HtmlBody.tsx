import { useState } from 'react'
import { vaultUrl } from '../../core/vault'
import type { Item } from '../../core/types'

/** Web pages open in a sandbox. Scripts stay off unless you turn them on for this page. */
export function HtmlBody({ item }: { item: Item }) {
  const [scripts, setScripts] = useState(false)
  if (!item.blob_hash) return <p className="empty">This page has no file.</p>
  return (
    <div className="html-body">
      <label className="hint html-toggle" title="Pages made only of text and pictures don't need this. Turn it on for interactive pages (charts, games, apps). Their code then runs, but stays walled off from your library.">
        <input type="checkbox" checked={scripts} onChange={(e) => setScripts(e.target.checked)} /> Run the page's interactive code
      </label>
      <iframe key={String(scripts)} title={item.title} src={vaultUrl(item.blob_hash, item.ext ?? 'html')} sandbox={scripts ? 'allow-scripts' : ''} />
    </div>
  )
}
