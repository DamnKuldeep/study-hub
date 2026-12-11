import { listen } from '@tauri-apps/api/event'
import { useCallback, useEffect, useState } from 'react'
import { ipc } from '../../core/ipc'
import { toast } from '../../core/ui/toast'
import type { ScanInfo } from '../../core/types'

interface Progress { request: string; item: string; done: number; total: number }
interface Done { request: string; item: string; read: number; left: number; error: string | null }

/**
 * Pages that are pictures of text have nothing to search or for the AI to read. This offers to have a model that can see
 * read them once; what it reads is kept, so the pages become searchable.
 */
export function ScanBanner({ item }: { item: string }) {
  const [info, setInfo] = useState<ScanInfo | null>(null)
  const [run, setRun] = useState<{ request: string; done: number; total: number } | null>(null)

  const load = useCallback(() => { ipc.aiScanInfo(item).then(setInfo).catch(() => {}) }, [item])
  useEffect(() => {
    load()
    const onIndexed = (e: Event) => { if ((e as CustomEvent<string>).detail === item) load() }
    window.addEventListener('study-hub:indexed', onIndexed)
    const offs = [
      listen<Progress>('scan-progress', (e) => { if (e.payload.item === item) setRun({ request: e.payload.request, done: e.payload.done, total: e.payload.total }) }),
      listen<Done>('scan-done', (e) => {
        if (e.payload.item !== item) return
        setRun(null)
        load()
        if (e.payload.error) toast.error(e.payload.error)
        else toast.info(e.payload.left > 0 ? `Read ${e.payload.read} pages. ${e.payload.left} still have no text.` : `Read ${e.payload.read} pages. They are searchable now.`)
      }),
    ]
    return () => { window.removeEventListener('study-hub:indexed', onIndexed); offs.forEach((o) => o.then((f) => f())) }
  }, [item, load])

  const blank = info?.blank.length ?? 0
  if (!info || (blank === 0 && !run)) return null

  const start = async () => {
    const request = `scan-${Date.now()}`
    setRun({ request, done: 0, total: Math.min(blank, 60) })
    try { await ipc.aiReadScans(request, item) } catch (e) { setRun(null); toast.error(e) }
  }

  return (
    <div className="scan-banner" role="status">
      {run ? (
        <>
          <span>Reading page {Math.min(run.done + 1, run.total)} of {run.total}…</span>
          <button className="btn" onClick={() => ipc.aiStop(run.request)}>Stop</button>
        </>
      ) : (
        <>
          <span>{blank} of {info.total || blank} pages have no text (scans or pictures), so search and the AI can't read them.</span>
          <button className="btn" onClick={start}>Read scanned pages with AI</button>
        </>
      )}
    </div>
  )
}
