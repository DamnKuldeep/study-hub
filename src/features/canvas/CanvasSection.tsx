import { useLayout } from '../../core/layout'
import { CanvasPanel } from './CanvasPanel'

/** A collapsible area for drawings, shown below a viewer. */
export function CanvasSection({ itemId }: { itemId: string }) {
  const { canvasOpen, toggleCanvas } = useLayout()
  return (
    <section className="canvas-section">
      <header className="canvas-head">
        <h2>Canvas</h2>
        <button className="btn" onClick={toggleCanvas}>{canvasOpen ? 'Hide canvas' : 'Open canvas'}</button>
      </header>
      {canvasOpen ? <CanvasPanel itemId={itemId} /> : <p className="hint">Draw diagrams and flowcharts of what you understood. Opens below.</p>}
    </section>
  )
}
