import { Component, type ReactNode } from 'react'

interface Props { children: ReactNode; what: string }
interface State { error: Error | null }

/** Keeps one broken part of the screen from taking the rest of the app down, and says what went wrong. */
export class ErrorBoundary extends Component<Props, State> {
  state: State = { error: null }
  static getDerivedStateFromError(error: Error): State {
    return { error }
  }
  render() {
    if (!this.state.error) return this.props.children
    return (
      <div className="card" style={{ padding: 16, display: 'flex', flexDirection: 'column', gap: 10 }}>
        <strong>{this.props.what} couldn't be opened.</strong>
        <code style={{ overflowWrap: 'anywhere' }}>{this.state.error.message}</code>
        <div><button className="btn" onClick={() => this.setState({ error: null })}>Try again</button></div>
      </div>
    )
  }
}
