import { ipc } from '../../core/ipc'
import { attempt } from '../../core/ui/toast'
import type { Item } from '../../core/types'

/** Word, slides, books and unknown types open in the app your computer already uses for them. */
export function OtherBody({ item }: { item: Item }) {
  return (
    <div className="card other-body">
      <p>This kind of file opens best in its own app.</p>
      <button className="btn primary" onClick={() => attempt(() => ipc.openExternally(item.id))}>Open in default app</button>
      <p className="hint">Notes and canvases you add here stay with the file.</p>
    </div>
  )
}
