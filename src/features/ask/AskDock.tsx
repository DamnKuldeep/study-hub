import { useEffect, type PointerEvent } from 'react'
import { ASK_DEFAULT, useLayout } from '../../core/layout'
import { IconButton } from '../../core/ui/IconButton'
import { ChevronRight, Sparkle } from '../../core/ui/icons'
import { Menu } from '../../core/ui/Menu'
import { useLibrary } from '../library/store'
import { ChatView } from './ChatView'
import { SourceBar } from './SourceBar'
import { chatsAbout, useAsk } from './store'

/** The id of the file or video that is open, if one is. The AI is only offered there. */
export const useOpenItem = () => useLibrary((s) => (s.view.kind === 'item' ? s.view.id : null))

/** Header of the panel: the sources, earlier chats about this file, new chat. */
function ChatHeader({ onClose }: { onClose: () => void }) {
  const { chat, chats, run, focus, newChat, openChat, deleteChat, refreshChats } = useAsk()
  useEffect(() => { refreshChats() }, [refreshChats])
  const here = chatsAbout(chats, focus)
  return (
    <div className="ask-head">
      <div className="ask-title">
        <Sparkle /> <strong>Ask about this</strong>
        <span className="ask-head-actions">
          <button className="btn ghost icon" aria-label="New chat" title="New chat" disabled={!!run} onClick={newChat}>+</button>
          <Menu label="Chats about this file" items={[
            ...(chat ? [{ label: 'Delete this chat', danger: true, onClick: () => deleteChat(chat.id) }] : []),
            ...here.slice(0, 10).map((c) => ({ label: `${c.id === chat?.id ? '● ' : ''}${c.title.length > 36 ? `${c.title.slice(0, 36)}…` : c.title}`, onClick: () => openChat(c.id) })),
            ...(here.length === 0 && !chat ? [{ label: 'No chats about this yet', onClick: () => {} }] : []),
          ]} />
          <IconButton label="Close" onClick={onClose}><ChevronRight /></IconButton>
        </span>
      </div>
      <SourceBar />
    </div>
  )
}

/** The AI panel beside the file or video you have open. It reads that file, and whatever you add. */
export function AskDock() {
  const closeAsk = useLayout((s) => s.closeAsk)
  const setWidth = useLayout((s) => s.setAskWidth)
  const open = useOpenItem()
  const follow = useAsk((s) => s.follow)
  const loadTitles = useAsk((s) => s.loadTitles)
  const running = useAsk((s) => !!s.run)
  // An answer in progress stays with the chat it belongs to; afterwards the panel catches up with the open file.
  useEffect(() => { if (open) { loadTitles([open]); follow(open) } }, [open, running, follow, loadTitles])
  if (!open) return null
  // Drag the left edge to make the panel wider or narrower; double-click puts it back.
  const drag = (e: PointerEvent<HTMLDivElement>) => {
    const el = e.currentTarget
    el.setPointerCapture(e.pointerId)
    const move = (ev: globalThis.PointerEvent) => setWidth(window.innerWidth - ev.clientX)
    const up = () => { el.removeEventListener('pointermove', move); el.removeEventListener('pointerup', up) }
    el.addEventListener('pointermove', move)
    el.addEventListener('pointerup', up)
  }
  return (
    <aside className="ask-dock" aria-label="Ask AI about this file">
      <div className="dock-resizer" role="separator" aria-orientation="vertical" aria-label="Resize the AI panel" title="Drag to resize, double-click to reset" onPointerDown={drag} onDoubleClick={() => setWidth(ASK_DEFAULT)} />
      <ChatHeader onClose={closeAsk} />
      <ChatView />
    </aside>
  )
}

/** Open or close the panel. It only exists while a file or video is open. */
export function toggleDock() {
  if (useLibrary.getState().view.kind !== 'item') return
  useLayout.getState().toggleAsk()
}

/** A round button in the corner that opens the panel. */
export function CornerButton() {
  const askOpen = useLayout((s) => s.askOpen)
  const open = useOpenItem()
  if (askOpen || !open) return null
  return <button className="ask-fab" aria-label="Ask AI about this" title="Ask AI about this (Ctrl+J)" onClick={toggleDock}><Sparkle /></button>
}
