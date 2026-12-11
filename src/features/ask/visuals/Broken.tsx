import { useAsk } from '../store'

/** What a picture block shows when it can't be drawn: the reason, a one-click request to the AI to fix it, and the code. */
export function Broken({ kind, message, code, what = 'The block you wrote' }: { kind: string; message: string; code: string; what?: string }) {
  const busy = useAsk((s) => !!s.run)
  const send = useAsk((s) => s.send)
  return (
    <div className="viz viz-error">
      <p><strong>This could not be drawn:</strong> {message}</p>
      <div className="viz-actions"><button className="btn" disabled={busy} onClick={() => send(`${what} could not be drawn.\nError: ${message}\n\nThe exact block:\n\`\`\`${kind}\n${code}\n\`\`\`\n\nFind the real cause in this code (the line named in the error, if any), fix it, and give the complete corrected block.`)}>Ask the AI to fix it</button></div>
      <details><summary>Show the code</summary><pre>{code}</pre></details>
    </div>
  )
}
