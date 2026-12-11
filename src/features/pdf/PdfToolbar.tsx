import { ChevronLeft, ChevronRight, Eraser, FitPage, FitWidth, Highlighter, Pen, TextT, Undo, ZoomIn, ZoomOut } from '../../core/ui/icons'
import { IconButton } from '../../core/ui/IconButton'
import { Swatches } from './Popovers'
import { PEN_WIDTHS } from './geometry'
import type { Tool } from './PdfPage'

interface Props {
  tool: Tool
  onTool: (t: Tool) => void
  highlightColor: string
  onHighlightColor: (c: string) => void
  penColor: string
  onPenColor: (c: string) => void
  penWidth: number
  onPenWidth: (w: number) => void
  textColor: string
  onTextColor: (c: string) => void
  canUndo: boolean
  onUndo: () => void
  page: number
  pageText: string
  onPageText: (t: string) => void
  total: number
  onJump: (n: number) => void
  scale: number
  onZoom: (factor: number) => void
  onFitWidth: () => void
  onFitPage: () => void
}

const TOOLS = [
  { id: 'highlight', label: 'Highlight: select text to highlight it', icon: <Highlighter /> },
  { id: 'draw', label: 'Draw freehand', icon: <Pen /> },
  { id: 'erase', label: 'Eraser: click or drag over a mark to remove it. Click again to go back to what you were doing', icon: <Eraser /> },
  { id: 'text', label: 'Add text: click the page and type', icon: <TextT /> },
] as const

/** Modelled on the PDF tools in Microsoft Edge: pick a tool, adjust it, and it stays on until you switch it off. */
export function PdfToolbar(p: Props) {
  return (
    <div className="pdf-toolbar">
      <div className="tool-group" role="group" aria-label="Tools">
        {TOOLS.map((t) => (
          <IconButton key={t.id} label={t.label} pressed={p.tool === t.id} onClick={() => p.onTool(t.id)}>{t.icon}</IconButton>
        ))}
        <IconButton label="Undo (Ctrl+Z)" disabled={!p.canUndo} onClick={p.onUndo}><Undo /></IconButton>
      </div>

      {p.tool === 'highlight' && <Swatches value={p.highlightColor} onPick={p.onHighlightColor} />}
      {p.tool === 'draw' && (
        <>
          <Swatches value={p.penColor} onPick={p.onPenColor} />
          <div className="seg" role="group" aria-label="Pen width">
            {PEN_WIDTHS.map((w) => (
              <button key={w.label} title={`${w.label} pen`} aria-label={`${w.label} pen`} aria-pressed={p.penWidth === w.value} onClick={() => p.onPenWidth(w.value)}>
                <span className="pen-dot" style={{ width: 4 + w.value * 1200, height: 4 + w.value * 1200 }} />
              </button>
            ))}
          </div>
        </>
      )}
      {p.tool === 'text' && <Swatches value={p.textColor} onPick={p.onTextColor} />}

      <span className="spacer" />
      <IconButton label="Previous page" disabled={p.page <= 1} onClick={() => p.onJump(p.page - 1)}><ChevronLeft /></IconButton>
      <input
        className="input page-input" aria-label="Page" inputMode="numeric" value={p.pageText}
        onChange={(e) => p.onPageText(e.target.value.replace(/\D/g, ''))}
        onKeyDown={(e) => e.key === 'Enter' && p.onJump(Number(p.pageText) || 1)}
        onBlur={() => p.onPageText(String(p.page))}
      />
      <span className="hint">/ {p.total || '–'}</span>
      <IconButton label="Next page" disabled={!p.total || p.page >= p.total} onClick={() => p.onJump(p.page + 1)}><ChevronRight /></IconButton>
      <span className="spacer" />
      <IconButton label="Zoom out" onClick={() => p.onZoom(1 / 1.2)}><ZoomOut /></IconButton>
      <span className="zoom-level">{Math.round(p.scale * 100)}%</span>
      <IconButton label="Zoom in" onClick={() => p.onZoom(1.2)}><ZoomIn /></IconButton>
      <IconButton label="Fit to width" onClick={p.onFitWidth}><FitWidth /></IconButton>
      <IconButton label="Fit whole page" onClick={p.onFitPage}><FitPage /></IconButton>
    </div>
  )
}

