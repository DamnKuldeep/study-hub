// The conversation on screen: one at a time, about the file or video that is open, plus any sources added to it.
import { listen } from '@tauri-apps/api/event'
import { create } from 'zustand'
import { ipc } from '../../core/ipc'
import { toast } from '../../core/ui/toast'
import type { Chat, ChatMessage, Scope, Step } from '../../core/types'

interface Run {
  request: string
  steps: Step[]
  text: string
  /** What is being waited for right now, such as a busy server. Empty when nothing is. */
  wait: string
}

interface AskState {
  chat: Chat | null
  messages: ChatMessage[]
  /** The file or video the conversation is about. It is always the first source and cannot be removed. */
  focus: string | null
  /** Everything the AI may read: the focus first, then whatever was added. */
  scope: Scope
  run: Run | null
  draft: string
  chats: Chat[]
  /** File titles, for naming the scope. */
  titles: Record<string, string>
  loadTitles: (ids: string[]) => Promise<void>

  setDraft: (text: string) => void
  /** A different file or video is open: show the latest chat about it (unless an answer is being written). */
  follow: (focus: string | null) => Promise<void>
  /** The sources added besides the focus. */
  addSources: (extra: Scope) => Promise<void>
  newChat: () => void
  openChat: (id: string) => Promise<void>
  deleteChat: (id: string) => Promise<void>
  refreshChats: () => Promise<void>
  send: (question: string) => Promise<void>
  /** Ask the last question again, replacing the last answer. */
  retry: () => Promise<void>
  stop: () => void
}

let counter = 0
let wired: Promise<unknown> | null = null

/** The scope for a focus plus whatever was added: the focus is always first, and never listed twice. */
export const scopeWith = (focus: string, extra: Scope): Scope => ({ ...extra, items: [focus, ...(extra.items ?? []).filter((id) => id !== focus)] })
/** What was added besides the focus. */
export const extrasOf = (scope: Scope, focus: string | null): Scope => ({ ...scope, items: (scope.items ?? []).filter((id) => id !== focus) })
/** The chats that are about this file or video, newest first. */
export const chatsAbout = (chats: Chat[], focus: string | null) => chats.filter((c) => !!focus && c.scope.items?.[0] === focus).sort((a, b) => b.updated_at - a.updated_at)

export const useAsk = create<AskState>((set, get) => {
  const wire = () => {
    wired ??= Promise.all([
      listen<{ request: string; steps: Step[] }>('ai-steps', (e) => {
        const run = get().run
        if (run && run.request === e.payload.request) set({ run: { ...run, steps: e.payload.steps, wait: '' } })
      }),
      listen<{ request: string; text: string }>('ai-token', (e) => {
        const run = get().run
        if (run && run.request === e.payload.request) set({ run: { ...run, text: run.text + e.payload.text, wait: '' } })
      }),
      listen<{ request: string; text: string }>('ai-wait', (e) => {
        const run = get().run
        if (run && run.request === e.payload.request) set({ run: { ...run, wait: e.payload.text } })
      }),
      listen<{ request: string; message: ChatMessage | null; error: string | null }>('ask-done', (e) => {
        const { run, messages, chat } = get()
        if (!run || run.request !== e.payload.request) return
        if (e.payload.message) {
          set({ run: null, messages: [...messages, e.payload.message] })
          get().refreshChats()
        } else {
          // Take the question back so it can be sent again, and say why it failed.
          const last = messages[messages.length - 1]
          if (last?.role === 'user' && chat) {
            ipc.aiMessageDelete(last.id).catch(() => {})
            set({ run: null, messages: messages.slice(0, -1), draft: last.content })
          } else {
            set({ run: null })
          }
          toast.error(e.payload.error ?? 'Something went wrong.')
        }
      }),
    ])
    return wired
  }

  return {
    chat: null,
    messages: [],
    focus: null,
    scope: {},
    run: null,
    draft: '',
    chats: [],
    titles: {},

    loadTitles: async (ids) => {
      const missing = ids.filter((id) => !(id in get().titles))
      const got = await Promise.all(missing.map((id) => ipc.getItem(id).then((i) => [id, i.title] as const).catch(() => null)))
      const add = Object.fromEntries(got.filter((x): x is readonly [string, string] => x !== null))
      if (Object.keys(add).length) set({ titles: { ...get().titles, ...add } })
    },

    setDraft: (draft) => set({ draft }),

    follow: async (focus) => {
      const s = get()
      if (s.run || focus === s.focus) return
      if (!focus) { set({ focus: null, scope: {}, chat: null, messages: [] }); return }
      set({ focus, scope: { items: [focus] }, chat: null, messages: [] })
      const chats = await ipc.aiChatList().catch(() => [] as Chat[])
      set({ chats })
      if (get().focus !== focus) return
      const latest = chatsAbout(chats, focus)[0]
      if (!latest) return
      const found = await ipc.aiChatOpen(latest.id).catch(() => null)
      if (found && get().focus === focus && !get().run) set({ chat: found.chat, messages: found.messages, scope: scopeWith(focus, found.chat.scope) })
    },

    addSources: async (extra) => {
      const { focus, chat } = get()
      if (!focus) return
      const scope = scopeWith(focus, extra)
      set({ scope })
      if (chat) await ipc.aiChatSetScope(chat.id, scope).catch(() => {})
    },

    newChat: () => { const { run, focus } = get(); if (!run) set({ chat: null, messages: [], draft: '', scope: focus ? { items: [focus] } : {} }) },

    openChat: async (id) => {
      if (get().run) return
      const c = await ipc.aiChatOpen(id)
      const focus = get().focus
      set({ chat: c.chat, messages: c.messages, scope: focus ? scopeWith(focus, c.chat.scope) : c.chat.scope })
    },

    deleteChat: async (id) => {
      await ipc.aiChatDelete(id)
      if (get().chat?.id === id) set({ chat: null, messages: [] })
      get().refreshChats()
    },

    refreshChats: async () => { set({ chats: await ipc.aiChatList().catch(() => []) }) },

    send: async (question) => {
      const q = question.trim()
      if (!q || get().run) return
      await wire()
      const request = `ask-${Date.now()}-${++counter}`
      const { chat, scope } = get()
      const temp: ChatMessage = { id: `tmp-${request}`, chat_id: chat?.id ?? '', ord: get().messages.length, role: 'user', content: q, extra: '{}', created_at: Date.now() / 1000 }
      set({ run: { request, steps: [], text: '', wait: '' }, messages: [...get().messages, temp], draft: '' })
      try {
        const asked = await ipc.aiAsk(request, chat?.id ?? null, scope, q)
        set({ chat: asked.chat, messages: get().messages.map((m) => (m.id === temp.id ? asked.message : m)) })
      } catch (e) {
        set({ run: null, messages: get().messages.filter((m) => m.id !== temp.id), draft: q })
        toast.error(e)
      }
    },

    retry: async () => {
      const { messages, run } = get()
      if (run) return
      const answer = messages[messages.length - 1]
      const question = messages[messages.length - 2]
      if (answer?.role !== 'assistant' || question?.role !== 'user') return
      await Promise.all([ipc.aiMessageDelete(answer.id), ipc.aiMessageDelete(question.id)]).catch(() => {})
      set({ messages: messages.slice(0, -2) })
      await get().send(question.content)
    },

    stop: () => { const r = get().run; if (r) ipc.aiStop(r.request) },
  }
})
