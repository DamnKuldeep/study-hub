import { useState } from 'react'
import { Dialog } from '../../core/ui/Dialog'
import { Menu, type MenuItem } from '../../core/ui/Menu'
import { PromptDialog } from '../../core/ui/PromptDialog'
import { FolderPlusIcon, MoveIcon, PageIcon, PaletteIcon, RenameIcon, TrashIcon } from '../../core/ui/icons'
import { useNewPage } from '../pages/newPage'
import { FOLDER_COLORS } from './colors'
import { MoveDialog } from './MoveDialog'
import { useLibrary } from './store'
import type { Folder } from '../../core/types'

type Modal = 'sub' | 'rename' | 'color' | 'move' | 'trash' | null

/**
 * The "⋯" menu for one folder, with its dialogs. Used in the folder header, on subfolder rows and in the sidebar,
 * so every place offers the same actions in the same order.
 * `withCreate` adds "New page" / "New subfolder" for places that have no "New" button of their own.
 */
export function FolderMenu({ folder, withCreate = false, stop = false }: { folder: Folder; withCreate?: boolean; stop?: boolean }) {
  const { createFolder, renameFolder, recolorFolder, moveFolder, trashFolder } = useLibrary()
  const [modal, setModal] = useState<Modal>(null)
  const close = () => setModal(null)

  const items: MenuItem[] = [
    ...(withCreate ? [
      { label: 'New page here', icon: <PageIcon />, onClick: () => useNewPage.getState().show(folder.id) },
      { label: 'New subfolder', icon: <FolderPlusIcon />, onClick: () => setModal('sub') },
    ] : []),
    { label: 'Rename', icon: <RenameIcon />, onClick: () => setModal('rename'), divider: withCreate },
    { label: 'Change color', icon: <PaletteIcon />, onClick: () => setModal('color') },
    { label: 'Move to…', icon: <MoveIcon />, onClick: () => setModal('move') },
    { label: 'Move to trash', icon: <TrashIcon size={16} />, onClick: () => setModal('trash'), danger: true, divider: true },
  ]

  return (
    <>
      <Menu label={`Actions for ${folder.name}`} items={items} stop={stop} />
      {modal === 'sub' && (
        <PromptDialog title="New subfolder" label="Name" submitLabel="Create" onSubmit={(n) => { createFolder(folder.id, n); close() }} onClose={close} />
      )}
      {modal === 'rename' && (
        <PromptDialog title="Rename folder" label="Name" initial={folder.name} onSubmit={(n) => { renameFolder(folder.id, n); close() }} onClose={close} />
      )}
      {modal === 'color' && (
        <Dialog title="Folder color" onClose={close}>
          <div className="swatches">
            {FOLDER_COLORS.map((c) => (
              <button key={c} className="swatch" aria-label={c} style={{ background: c }} onClick={() => { recolorFolder(folder.id, c); close() }} />
            ))}
          </div>
        </Dialog>
      )}
      {modal === 'move' && (
        <MoveDialog title={`Move "${folder.name}" to…`} excludeFolder={folder.id} onPick={(p) => { moveFolder(folder.id, p); close() }} onClose={close} />
      )}
      {modal === 'trash' && (
        <Dialog title="Move this folder to the trash?" onClose={close}>
          <p style={{ margin: 0 }}>"{folder.name}" and everything inside it goes to the trash. You can restore it for 30 days.</p>
          <div className="actions">
            <button className="btn" onClick={close}>Cancel</button>
            <button className="btn danger" onClick={() => { trashFolder(folder.id); close() }}>Move to trash</button>
          </div>
        </Dialog>
      )}
    </>
  )
}
