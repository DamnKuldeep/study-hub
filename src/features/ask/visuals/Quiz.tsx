import { useMemo, useState } from 'react'
import { renderMarkdown } from '../../../core/markdown'

interface Question { q: string; options: string[]; answer: number; why?: string }
interface QuizSpec { title?: string; questions: Question[] }

/** Read a quiz block. Throws a message that says what is wrong. */
export function parseQuiz(code: string): QuizSpec {
  let raw: unknown
  try { raw = JSON.parse(code) } catch (e) { throw new Error(`The quiz is not valid JSON (${(e as Error).message})`) }
  const spec = raw as QuizSpec
  if (!spec || !Array.isArray(spec.questions) || spec.questions.length === 0) throw new Error('"questions" is missing')
  spec.questions.forEach((q, i) => {
    if (typeof q.q !== 'string' || !Array.isArray(q.options) || q.options.length < 2) throw new Error(`question ${i + 1} needs "q" and at least two "options"`)
    if (!Number.isInteger(q.answer) || q.answer < 0 || q.answer >= q.options.length) throw new Error(`question ${i + 1}: "answer" must be the number of the right option, counting from 0`)
  })
  return spec
}

const md = (t: string) => ({ __html: renderMarkdown(t) })

/** A short multiple-choice quiz, one question at a time, with the reason shown after each answer. */
export function Quiz({ spec }: { spec: QuizSpec }) {
  const [at, setAt] = useState(0)
  const [picked, setPicked] = useState<number | null>(null)
  const [score, setScore] = useState(0)
  const done = at >= spec.questions.length
  const q = spec.questions[Math.min(at, spec.questions.length - 1)]
  const order = useMemo(() => q.options.map((_, i) => i), [q])
  if (done) {
    return (
      <div className="viz quiz">
        <p><strong>{spec.title ?? 'Quiz'} finished: {score} of {spec.questions.length} right.</strong></p>
        <button className="btn" onClick={() => { setAt(0); setPicked(null); setScore(0) }}>Try again</button>
      </div>
    )
  }
  return (
    <div className="viz quiz">
      <div className="hint">{spec.title ?? 'Quiz'} · question {at + 1} of {spec.questions.length}</div>
      <div className="quiz-q" dangerouslySetInnerHTML={md(q.q)} />
      <div className="quiz-options">
        {order.map((i) => {
          const state = picked === null ? '' : i === q.answer ? 'right' : i === picked ? 'wrong' : ''
          return <button key={i} className={`quiz-option ${state}`} disabled={picked !== null} onClick={() => { setPicked(i); if (i === q.answer) setScore((s) => s + 1) }} dangerouslySetInnerHTML={md(q.options[i])} />
        })}
      </div>
      {picked !== null && (
        <div className="quiz-why">
          <strong>{picked === q.answer ? 'Right.' : 'Not quite.'}</strong>
          {q.why && <div dangerouslySetInnerHTML={md(q.why)} />}
          <button className="btn primary" onClick={() => { setAt(at + 1); setPicked(null) }}>{at + 1 < spec.questions.length ? 'Next question' : 'See the result'}</button>
        </div>
      )}
    </div>
  )
}
