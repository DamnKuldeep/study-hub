import { useCallback, useEffect, useRef, useState } from 'react'
import { ipc } from '../../core/ipc'
import { Menu } from '../../core/ui/Menu'
import { CopyIcon } from '../../core/ui/icons'
import { attempt, toast } from '../../core/ui/toast'
import type { Focus, Item } from '../../core/types'
import { EmptyState, Skeleton } from '../../core/ui/EmptyState'
import { FileFrame } from '../viewer/FileFrame'
import { useLibrary } from '../library/store'
import { exportPage, toMarkdown, type PageFormat } from './exporters'
import { PageEditor, type SaveState } from './PageEditor'

/** A Markdown file opened as a page: edited in place, saved as you type, and exportable. */
export function PageView({ item, focus }: { item: Item; focus?: Focus }) {
  const [text, setText] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [status, setStatus] = useState<SaveState>('saved')
  const latest = useRef<string | null>(null)
  const saved = useRef('')
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  const chain = useRef<Promise<void>>(Promise.resolve())
  const refresh = useLibrary((s) => s.load)
  const open = useLibrary((s) => s.open)

  useEffect(() => {
    let alive = true
    ipc.readPage(item.id).then((t) => { if (alive) { saved.current = t; setText(t) } }).catch((e) => alive && setError(String(e)))
    return () => { alive = false }
  }, [item.id])

  const flush = useCallback((): Promise<void> => {
    clearTimeout(timer.current)
    const md = latest.current
    if (md === null || md === saved.current) return chain.current
    setStatus('saving')
    chain.current = chain.current.then(async () => {
      try {
        await ipc.savePage(item.id, md)
        saved.current = md
        setStatus(latest.current === md ? 'saved' : 'dirty')
      } catch (e) {
        setStatus('error')
        toast.error(e)
      }
    })
    return chain.current
  }, [item.id])

  const onText = useCallback((md: string) => {
    latest.current = md
    if (md === saved.current) { setStatus('saved'); return }
    setStatus('dirty')
    clearTimeout(timer.current)
    timer.current = setTimeout(flush, 700)
  }, [flush])

  // nothing typed is lost when you leave, switch windows or close the app
  useEffect(() => {
    const out = () => { void flush() }
    const hide = () => { if (document.visibilityState === 'hidden') out() }
    window.addEventListener('beforeunload', out)
    window.addEventListener('blur', out)
    document.addEventListener('visibilitychange', hide)
    return () => {
      window.removeEventListener('beforeunload', out)
      window.removeEventListener('blur', out)
      document.removeEventListener('visibilitychange', hide)
      void flush().then(() => refresh())
    }
  }, [flush, refresh])

  const current = async () => {
    await flush()
    const fresh = await ipc.getItem(item.id)
    return { title: fresh.title, body: latest.current ?? text ?? '' }
  }

  const doExport = async (format: PageFormat) => {
    const r = await attempt(current)
    if (!r) return
    const path = await attempt(() => exportPage(format, r.title, r.body))
    if (path) toast.info(`Saved to ${path}`)
  }

  const copy = async () => {
    const r = await attempt(current)
    if (!r) return
    await attempt(() => navigator.clipboard.writeText(toMarkdown(r.title, r.body)))
    toast.info('Markdown copied')
  }

  const duplicate = async () => {
    await flush()
    const copyOf = await attempt(() => ipc.duplicatePage(item.id))
    if (copyOf) { await refresh(); await open(copyOf.id); toast.info('Duplicated') }
  }

  const actions = (
    <>
      <Menu text="Export" label="Export this page" items={[
        { label: 'Markdown file (.md)', onClick: () => doExport('md') },
        { label: 'Web page (.html)', onClick: () => doExport('html') },
        { label: 'PDF document (.pdf)', onClick: () => doExport('pdf') },
        { label: 'Copy as Markdown', onClick: copy },
      ]} />
    </>
  )

  return (
    <FileFrame item={item} page actions={actions} menuItems={[{ label: 'Duplicate page', icon: <CopyIcon />, onClick: duplicate }]}>
      {error ? <EmptyState title="This page could not be opened">{error}</EmptyState>
        : text === null ? <Skeleton lines={4} tall />
        : <PageEditor item={item} text={text} line={focus?.line} status={status} onText={onText} />}
    </FileFrame>
  )
}
