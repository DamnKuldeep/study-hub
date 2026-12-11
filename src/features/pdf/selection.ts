import { rectsFromRange, type Rect } from './geometry'

export interface PageSelection {
  page: number
  rects: Rect[]
  text: string
}

/**
 * What the user has selected, split per page (a selection can run across a page break).
 * Returns nothing when the selection is empty or isn't inside `root`.
 */
export function readSelection(root: HTMLElement): PageSelection[] {
  const sel = window.getSelection()
  if (!sel || sel.isCollapsed || sel.rangeCount === 0) return []
  const range = sel.getRangeAt(0)
  if (!root.contains(range.commonAncestorContainer)) return []
  const bounds = range.getBoundingClientRect()
  const out: PageSelection[] = []
  for (const el of root.querySelectorAll<HTMLElement>('.pdf-page')) {
    const r = el.getBoundingClientRect()
    if (r.bottom < bounds.top) continue
    if (r.top > bounds.bottom) break
    const layer = el.querySelector('.textLayer')
    if (!layer) continue
    // Cut the selection down to the part that lies on this page.
    const whole = document.createRange()
    whole.selectNodeContents(layer)
    const part = range.cloneRange()
    if (part.compareBoundaryPoints(Range.START_TO_START, whole) < 0) part.setStart(whole.startContainer, whole.startOffset)
    if (part.compareBoundaryPoints(Range.END_TO_END, whole) > 0) part.setEnd(whole.endContainer, whole.endOffset)
    if (part.collapsed) continue
    const rects = rectsFromRange(part, r)
    const text = part.toString().replace(/\s+/g, ' ').trim()
    if (rects.length && text) out.push({ page: Number(el.dataset.page), rects, text })
  }
  return out
}
