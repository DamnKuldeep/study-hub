import { useEffect } from 'react'
import { getCurrentWebview } from '@tauri-apps/api/webview'

/** Call `onDrop` with the paths of files dragged onto the window from the desktop. */
export function useFileDrop(onDrop: (paths: string[]) => void) {
  useEffect(() => {
    const pending = getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type === 'drop' && e.payload.paths.length) onDrop(e.payload.paths)
    })
    return () => {
      pending.then((off) => off())
    }
  }, [onDrop])
}
