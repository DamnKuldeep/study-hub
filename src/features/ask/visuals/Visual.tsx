import { Component, useMemo, type ReactNode } from 'react'
import { Chart } from './ChartView'
import { parseSpec } from './chartSpec'
import { Descent } from './Descent'
import { MermaidBlock } from './MermaidBlock'
import { parseQuiz, Quiz } from './Quiz'
import { Broken } from './Broken'
import { NetworkView, parseNet } from './NetworkView'
import { SketchView } from './SketchView'

class Safe extends Component<{ kind: string; code: string; children: ReactNode }, { failed: string }> {
  state = { failed: '' }
  static getDerivedStateFromError(e: Error) { return { failed: e.message } }
  render() { return this.state.failed ? <Broken kind={this.props.kind} message={this.state.failed} code={this.props.code} /> : this.props.children }
}

/** What a ```chart, ```mermaid, ```quiz, ```network or ```sketch block in an answer turns into. */
export function Visual({ kind, code }: { kind: 'chart' | 'mermaid' | 'quiz' | 'network' | 'sketch'; code: string }) {
  const body = useMemo(() => {
    try {
      if (kind === 'mermaid') return <MermaidBlock code={code} />
      if (kind === 'network') return <NetworkView spec={parseNet(code)} />
      if (kind === 'sketch') return <SketchView code={code} />
      if (kind === 'quiz') return <Quiz spec={parseQuiz(code)} />
      const spec = parseSpec(code)
      return spec.type === 'descent' ? <Descent spec={spec} /> : <div className="viz"><Chart spec={spec} /></div>
    } catch (e) {
      return <Broken kind={kind} message={(e as Error).message} code={code} />
    }
  }, [kind, code])
  return <Safe kind={kind} code={code}>{body}</Safe>
}
