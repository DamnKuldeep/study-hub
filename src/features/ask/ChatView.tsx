import { AnswerWith } from './AnswerWith'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { ipc } from '../../core/ipc'
import { attempt } from '../../core/ui/toast'
import { ArrowUp, CopyIcon, StopSquare } from '../../core/ui/icons'
import { useTranscripts } from '../../core/transcripts'
import type { AiStatus, ChatMessage, MessageExtra } from '../../core/types'
import { useLibrary } from '../library/store'
import { Activity } from './Activity'
import { Answer } from './Answer'
import { useAsk } from './store'
import { Doodle } from '../../core/ui/Doodles'

function parse(extra: string): MessageExtra {
  try { return JSON.parse(extra) as MessageExtra } catch { return {} }
}

function Bubble({ m, previous, last }: { m: ChatMessage; previous: ChatMessage | undefined; last: boolean }) {
  const send = useAsk((s) => s.send)
  const retry = useAsk((s) => s.retry)
  const busy = useAsk((s) => !!s.run)
  if (m.role === 'user') return <div className="msg user"><p>{m.content}</p></div>
  const extra = parse(m.extra)
  const job = useTranscripts((s) => (extra.item ? s.jobs[extra.item] : undefined))
  const transcribe = async () => {
    if (!extra.item || !previous) return
    if (await useTranscripts.getState().make(extra.item, 'speech')) send(previous.content)
  }
  const failedSteps = (extra.steps ?? []).filter((s) => s.state === 'failed').map((s) => s.label.replace(/^./, (c) => c.toLowerCase()))
  const problem = extra.mode === 'stopped'
    ? 'Stopped before an answer was written.'
    : failedSteps.length
      ? `Couldn’t finish: ${failedSteps.join(', ')}. The answer uses what else was found.`
      : ''
  const [copied, setCopied] = useState(false)
  const copy = async () => { await attempt(() => navigator.clipboard.writeText(m.content)); setCopied(true); setTimeout(() => setCopied(false), 1400) }
  return (
    <div className="msg assistant">
      <Activity steps={extra.steps ?? []} secs={extra.secs} />
      {extra.mode === 'general' && <p className="tag-general">Not from your files: nothing in them matched</p>}
      <Answer text={m.content} />
      {last && problem && <p className="hint problem" role="status">{problem}</p>}
      <div className="msg-actions">
        {extra.mode === 'needs_transcript' && last && previous && (
          job
            ? <span className="hint">{job.text}{job.pct != null ? ` ${job.pct}%` : ''}</span>
            : <button className="btn primary" disabled={busy} onClick={transcribe}>Transcribe audio</button>
        )}
        {last && previous && <button className={problem ? 'btn' : 'msg-copy'} disabled={busy} onClick={retry}>↻ Try again</button>}
        <button className="msg-copy" onClick={copy} aria-label="Copy answer" title="Copy answer"><CopyIcon />{copied ? 'Copied' : 'Copy'}</button>
      </div>
    </div>
  )
}

/** Things worth asking first, for the kind of file that is open. */
const STARTERS: Record<string, string[]> = {
  video: ['Summarise this video in key points', 'Explain the hardest part simply', 'Quiz me on this, one question at a time'],
  media: ['Summarise this in key points', 'Explain the hardest part simply', 'Quiz me on this, one question at a time'],
  pdf: ['Summarise this document', 'Teach me the main ideas step by step', 'Quiz me on this, one question at a time'],
  code: ['Explain what this code does', 'Walk me through it step by step', 'What could go wrong in it?'],
  text: ['Summarise this', 'Teach me the main ideas step by step', 'Quiz me on this, one question at a time'],
  playlist: ['What does this playlist cover, in order?', 'Which video should I watch first?', 'Make a study plan from it'],
}
const GENERIC = ['Teach me the main ideas step by step', 'Explain the hardest part simply', 'Quiz me on this, one question at a time']

/** The conversation itself: messages, what the AI is doing, and the box to type in. */
export function ChatView() {
  const { messages, run, draft, setDraft, send, stop, scope, focus, titles } = useAsk()
  const [kind, setKind] = useState('')
  const box = useRef<HTMLTextAreaElement>(null)
  const [status, setStatus] = useState<AiStatus | null>(null)
  const go = useLibrary((s) => s.go)
  const end = useRef<HTMLDivElement>(null)

  useEffect(() => { setKind(''); if (focus) ipc.getItem(focus).then((i) => setKind(i.kind)).catch(() => {}) }, [focus])
  // the box grows with what is typed, up to a limit
  useLayoutEffect(() => { const el = box.current; if (!el) return; el.style.height = 'auto'; el.style.height = `${Math.min(el.scrollHeight, 160)}px` }, [draft])
  useEffect(() => { ipc.aiStatus().then(setStatus).catch(() => {}) }, [run === null])
  useEffect(() => { end.current?.scrollIntoView({ block: 'end' }) }, [messages.length, run?.text, run?.steps.length])

  const missing = !status ? '' : status.mode === 'off' ? 'Choose OpenRouter or NVIDIA NIM in Settings.'
    : !(status.mode === 'nim' ? status.nim_key_saved : status.openrouter_key_saved) ? 'Add your API key in Settings.'
    : !(status.mode === 'nim' ? status.nim_model : status.openrouter_model) ? 'Choose a model in Settings.' : ''
  if (status && missing) {
    return (
      <div className="chat-empty">
        <p><strong>The AI isn't set up yet.</strong></p>
        <p className="hint">{missing}</p>
        <button className="btn primary" onClick={() => go({ kind: 'settings' })}>Open Settings</button>
      </div>
    )
  }

  const submit = () => draft.trim() && send(draft)
  const empty = messages.length === 0 && !run
  return (
    <div className="chat">
      <div className="chat-scroll">
        {empty && (
          <div className="chat-empty">
            <span className="chat-empty-doodle" aria-hidden="true"><Doodle name="spark" size={64} /></span>
            <h2>{focus && titles[focus] ? `Ask about “${titles[focus]}”` : 'Ask about this file'}</h2>
            <p className="hint">{(scope.items?.length ?? 0) + (scope.folders?.length ?? 0) + (scope.tags?.length ?? 0) > 1 ? 'It reads this file and the sources you added' : 'It reads this file'}, looks things up online when that helps, and explains. Pictures, charts and quizzes appear right in the answer.</p>
            <div className="starters">{(STARTERS[kind] ?? GENERIC).map((q) => <button key={q} className="starter" onClick={() => send(q)}>{q}</button>)}</div>
          </div>
        )}
        {messages.map((m, i) => <Bubble key={m.id} m={m} previous={messages[i - 1]} last={i === messages.length - 1} />)}
        {run && (
          <div className="msg assistant live">
            <Activity steps={run.steps} live />
            {run.wait && <p className="hint wait" role="status">{run.wait}</p>}
            {run.text && <Answer text={run.text} />}
          </div>
        )}
        <div ref={end} />
      </div>
      <div className="composer">
        <div className="composer-box">
          <textarea
            ref={box} rows={1} aria-label="Ask a question" placeholder="Ask about this…" value={draft}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); submit() } }}
          />
          {run
            ? <button className="send stop" onClick={stop} aria-label="Stop" title="Stop"><StopSquare size={16} /></button>
            : <button className="send" disabled={!draft.trim()} onClick={submit} aria-label="Send" title="Send (Enter)"><ArrowUp /></button>}
        </div>
        <div className="answer-with"><p className="composer-hint">Enter to send · Shift+Enter for a new line</p><AnswerWith disabled={!!run} /></div>
      </div>
    </div>
  )
}
