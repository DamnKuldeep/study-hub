import { useEffect, useState } from 'react'
import { useAppTheme } from '../../core/theme'
import { drawDiagram } from './mermaid'

/** A Mermaid diagram inside a page. */
export function PageDiagram({ code }: { code: string }) {
  const dark = useAppTheme() === 'dark'
  const [svg, setSvg] = useState('')
  const [error, setError] = useState('')
  useEffect(() => {
    let alive = true
    setSvg(''); setError('')
    drawDiagram(code, dark).then((s) => alive && setSvg(s)).catch((e) => alive && setError(String(e.message ?? e)))
    return () => { alive = false }
  }, [code, dark])
  if (error) return <div className="page-diagram error"><strong>This diagram has a mistake.</strong><pre>{error}</pre><span className="hint">Click the block to edit it.</span></div>
  if (!svg) return <div className="page-diagram hint">Drawing the diagram…</div>
  return <div className="page-diagram" dangerouslySetInnerHTML={{ __html: svg }} />
}
