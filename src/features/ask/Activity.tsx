import type { Step } from '../../core/types'

const MARK: Record<Step['state'], string> = { running: '', done: '✓', failed: '!', skipped: '–' }

function Row({ s }: { s: Step }) {
  return (
    <li className={`step ${s.state}`}>
      <span className="step-mark" aria-hidden="true">{s.state === 'running' ? <span className="spinner" /> : MARK[s.state]}</span>
      <span>{s.label}{s.detail ? <span className="hint"> · {s.detail}</span> : null}{s.secs != null && s.secs >= 1 ? <span className="hint step-time"> · {s.secs.toFixed(s.secs < 10 ? 1 : 0)} s</span> : null}</span>
    </li>
  )
}

/** What the AI is doing, as it happens. Folds into a one-line summary once the answer is written. */
export function Activity({ steps, live, secs }: { steps: Step[]; live?: boolean; secs?: number }) {
  if (steps.length === 0) return live ? <p className="hint thinking"><span className="spinner" /> Thinking…</p> : null
  const list = <ul className="steps">{steps.map((s) => <Row key={s.id} s={s} />)}</ul>
  if (live) return list
  return (
    <details className="activity">
      <summary>{steps.length === 1 ? '1 step' : `${steps.length} steps`}{secs && secs >= 5 ? ` · ${secs} s` : ''}: {steps.map((s) => s.label.toLowerCase()).join(' → ')}</summary>
      {list}
    </details>
  )
}
