import { lazy, Suspense, useEffect, useState } from 'react'
import { ipc } from '../../core/ipc'
import type { Focus, Item } from '../../core/types'
import { PlaylistView } from '../video/PlaylistView'
import { WatchView } from '../video/WatchView'
import { FileFrame } from './FileFrame'
import { HtmlBody } from './HtmlBody'
import { MediaView } from './MediaView'
import { ImageBody } from './ImageBody'
import { OtherBody } from './OtherBody'
import { PageView } from '../pages/PageView'
import { TextBody } from './TextBody'
import { EmptyState, Skeleton } from '../../core/ui/EmptyState'
import { FolderIcon } from '../../core/ui/icons'
import { useLibrary } from '../library/store'

// The PDF reader brings pdf.js with it, so it loads only when a PDF is opened.
const PdfView = lazy(() => import('../pdf/PdfView').then((m) => ({ default: m.PdfView })))

/** Opens an item in the right viewer for its kind. */
export function ItemView({ id, focus }: { id: string; focus?: Focus }) {
  const [item, setItem] = useState<Item | null>(null)
  const [error, setError] = useState<string | null>(null)
  const go = useLibrary((s) => s.go)

  useEffect(() => {
    setItem(null)
    ipc.getItem(id).then(setItem).catch((e) => setError(String(e)))
  }, [id])

  if (error) return <section className="view"><EmptyState icon={<FolderIcon size={26} />} title="This could not be opened" action={<button className="btn" onClick={() => go({ kind: 'recent' })}>Back to Recent</button>}>{error}</EmptyState></section>
  if (!item) return <section className="view"><Skeleton lines={3} tall /></section>
  if (item.kind === 'playlist') return <PlaylistView item={item} />
  if (item.kind === 'video') return <WatchView item={item} />
  if (item.kind === 'pdf') return <Suspense fallback={<section className="view"><Skeleton lines={2} tall /></section>}><PdfView item={item} focus={focus} /></Suspense>

  if (item.kind === 'media') return <MediaView item={item} focus={focus} />
  // Markdown is a page you can write in. Very large files stay read-only, so the editor never struggles.
  if (item.kind === 'text' && (item.ext === 'md' || item.ext === 'markdown') && item.size <= 1_500_000) return <PageView item={item} focus={focus} />

  return (
    <FileFrame item={item}>
      {item.kind === 'image' ? <ImageBody item={item} />
        : item.kind === 'html' ? <HtmlBody item={item} />
        : item.kind === 'text' || item.kind === 'code' ? <TextBody item={item} line={focus?.line} />
        : <OtherBody item={item} />}
    </FileFrame>
  )
}
