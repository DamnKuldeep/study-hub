import { useEffect, useState } from 'react'
import { useAppTheme } from '../../../core/theme'
import { attempt, toast } from '../../../core/ui/toast'
import { useAsk } from '../store'

let counter = 0
/** Mermaid draws one diagram at a time; several in one answer wait for their turn. */
let queue: Promise<unknown> = Promise.resolve()
const inTurn = <T,>(job: () => Promise<T>): Promise<T> => {
  const run = queue.then(job, job)
  queue = run.catch(() => {})
  return run
}

/** A Mermaid diagram drawn in the chat. A diagram with a syntax error says so and offers to have it fixed. */
export function MermaidBlock({ code }: { code: string }) {
  const theme = useAppTheme()
  const [svg, setSvg] = useState('')
  const [error, setError] = useState('')
  const busy = useAsk((s) => !!s.run)
  const send = useAsk((s) => s.send)

  useEffect(() => {
    let alive = true
    setSvg(''); setError('')
    const id = `mm-${++counter}`
    inTurn(async () => {
      if (!alive) return
      const mermaid = (await import('mermaid')).default
      mermaid.initialize({ startOnLoad: false, securityLevel: 'strict', theme: theme === 'dark' ? 'dark' : 'default', fontFamily: 'inherit' })
      try {
        await mermaid.parse(code)
        const { svg } = await mermaid.render(id, code)
        if (alive) setSvg(svg)
      } catch (e) {
        document.getElementById(`d${id}`)?.remove()
        if (alive) setError(String((e as Error).message ?? e).split('\n').slice(0, 4).join('\n'))
      }
    })
    return () => { alive = false }
  }, [code, theme])

  const copy = () => attempt(async () => { await navigator.clipboard.writeText(code); toast.info('Mermaid code copied') })

  if (error) {
    return (
      <div className="viz viz-error">
        <p><strong>This diagram has a syntax error.</strong></p>
        <pre>{error}</pre>
        <div className="viz-actions">
          <button className="btn" disabled={busy} onClick={() => send(`The Mermaid diagram you wrote could not be drawn.\nError: ${error}\n\nThe exact block:\n\`\`\`mermaid\n${code}\n\`\`\`\n\nFind the line the error names, fix the cause, and give the complete corrected block.`)}>Ask the AI to fix it</button>
          <button className="link" onClick={copy}>Copy code</button>
        </div>
        <details><summary>Show the code</summary><pre>{code}</pre></details>
      </div>
    )
  }
  return (
    <div className="viz">
      {svg ? <div className="viz-mermaid" dangerouslySetInnerHTML={{ __html: svg }} /> : <p className="hint">Drawing the diagram…</p>}
      <div className="viz-actions"><button className="link" onClick={copy}>Copy code</button><span className="hint">Paste it into the Canvas to edit it.</span></div>
    </div>
  )
}
