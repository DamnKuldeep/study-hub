import { Component, useEffect, useState, type ReactNode } from 'react'

/** What to show instead of a blank window when the app can't start: the real error, and a way to retry. */
function Failure({ message, detail }: { message: string; detail?: string }) {
  return (
    <div style={{ padding: 24, maxWidth: 760, fontFamily: 'system-ui, sans-serif', color: 'var(--text, #222)' }}>
      <h2 style={{ marginTop: 0 }}>Study Hub couldn't start</h2>
      <p>Something went wrong while opening the app. Please send this text, it says exactly what failed.</p>
      <pre style={{ whiteSpace: 'pre-wrap', overflowWrap: 'anywhere', background: 'rgba(127,127,127,.15)', padding: 12, borderRadius: 8, fontSize: 12 }}>{message}{detail ? `\n\n${detail}` : ''}</pre>
      <button onClick={() => location.reload()} style={{ padding: '6px 14px' }}>Reload</button>
    </div>
  )
}

interface State { error: Error | null }

class Catch extends Component<{ children: ReactNode }, State> {
  state: State = { error: null }
  static getDerivedStateFromError(error: Error): State { return { error } }
  render() {
    const e = this.state.error
    if (!e) return this.props.children
    return <Failure message={e.message || String(e)} detail={(e.stack ?? '').split('\n').slice(0, 8).join('\n')} />
  }
}

/** Wraps the whole app. A crash while drawing, or an error nobody caught while loading, becomes a readable message. */
export function StartupGuard({ children }: { children: ReactNode }) {
  const [late, setLate] = useState<string | null>(null)
  useEffect(() => {
    const onError = (ev: ErrorEvent) => setLate(`${ev.message}${ev.filename ? `\n${ev.filename}:${ev.lineno}` : ''}`)
    const onRejection = (ev: PromiseRejectionEvent) => console.error('Unhandled promise rejection:', ev.reason)
    window.addEventListener('error', onError)
    window.addEventListener('unhandledrejection', onRejection)
    return () => { window.removeEventListener('error', onError); window.removeEventListener('unhandledrejection', onRejection) }
  }, [])
  return <Catch>{late ? <><Banner text={late} onClose={() => setLate(null)} />{children}</> : children}</Catch>
}

function Banner({ text, onClose }: { text: string; onClose: () => void }) {
  return (
    <div role="alert" style={{ position: 'fixed', left: 8, right: 8, bottom: 8, zIndex: 99999, background: '#7a1f1f', color: '#fff', padding: '8px 12px', borderRadius: 8, fontSize: 12, whiteSpace: 'pre-wrap' }}>
      {text} <button onClick={onClose} style={{ marginLeft: 8 }}>Dismiss</button>
    </div>
  )
}
