import { useState } from 'react'
import { vaultUrl } from '../../core/vault'
import type { Item } from '../../core/types'

/** Click the picture to switch between fitting the window and full size. */
export function ImageBody({ item }: { item: Item }) {
  const [full, setFull] = useState(false)
  if (!item.blob_hash) return <p className="empty">This image has no file.</p>
  return (
    <div className={`image-body${full ? ' full' : ''}`}>
      <img src={vaultUrl(item.blob_hash, item.ext ?? 'png')} alt={item.title} onClick={() => setFull(!full)} title={full ? 'Fit to window' : 'Show full size'} />
    </div>
  )
}
