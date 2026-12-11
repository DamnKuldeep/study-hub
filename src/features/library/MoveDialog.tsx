import { Dialog } from '../../core/ui/Dialog'
import { useLibrary } from './store'
import { buildTree, descendantIds, flatten } from './tree'

interface Props {
  title: string
  /** When moving a folder, it and its children can't be targets. */
  excludeFolder?: string
  onPick: (folderId: string | null) => void
  onClose: () => void
}

export function MoveDialog({ title, excludeFolder, onPick, onClose }: Props) {
  const folders = useLibrary((s) => s.folders)
  const blocked = excludeFolder ? descendantIds(folders, excludeFolder) : new Set<string>()
  const rows = flatten(buildTree(folders)).filter((t) => !blocked.has(t.node.id))

  return (
    <Dialog title={title} onClose={onClose}>
      <div style={{ maxHeight: 320, overflow: 'auto', display: 'flex', flexDirection: 'column', gap: 2 }}>
        <button className="btn ghost" style={{ justifyContent: 'flex-start' }} onClick={() => onPick(null)}>Top level (no folder)</button>
        {rows.map((t) => (
          <button key={t.node.id} className="btn ghost" style={{ justifyContent: 'flex-start', paddingLeft: 16 + t.depth * 18 }} onClick={() => onPick(t.node.id)}>
            {t.node.name}
          </button>
        ))}
      </div>
      <div className="actions"><button className="btn" onClick={onClose}>Cancel</button></div>
    </Dialog>
  )
}
