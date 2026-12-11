import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { ipc } from './ipc'
import type { AiMessage } from './types'

interface Done { request: string; text: string; error: string | null }
interface Token { request: string; text: string }

let counter = 0

/** Ask the model and receive the answer piece by piece. Resolves with the full text; rejects with a readable message. */
export function chat(messages: AiMessage[], onText: (soFar: string) => void, maxTokens?: number): { answer: Promise<string>; stop: () => void } {
  const id = `chat-${Date.now()}-${++counter}`
  let text = ''
  const offs: UnlistenFn[] = []
  const answer = new Promise<string>(async (resolve, reject) => {
    const cleanup = () => offs.forEach((off) => off())
    offs.push(await listen<Token>('ai-token', (e) => {
      if (e.payload.request !== id) return
      text += e.payload.text
      onText(text)
    }))
    offs.push(await listen<Done>('ai-done', (e) => {
      if (e.payload.request !== id) return
      cleanup()
      e.payload.error ? reject(new Error(e.payload.error)) : resolve(e.payload.text)
    }))
    ipc.aiChat(id, messages, maxTokens).catch((err) => { cleanup(); reject(err) })
  })
  return { answer, stop: () => { ipc.aiStop(id) } }
}
