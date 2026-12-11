import { create } from 'zustand'

interface Toast { id: number; text: string; error: boolean }
interface ToastStore { toasts: Toast[]; push: (text: string, error?: boolean) => void }

let next = 1
export const useToasts = create<ToastStore>((set) => ({
  toasts: [],
  push: (text, error = false) => {
    const id = next++
    set((s) => ({ toasts: [...s.toasts, { id, text, error }] }))
    setTimeout(() => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })), 4000)
  },
}))

export const toast = {
  info: (text: string) => useToasts.getState().push(text),
  error: (e: unknown) => useToasts.getState().push(String(e), true),
}

/** Run an action; show any error as a toast instead of throwing. */
export async function attempt<T>(fn: () => Promise<T>): Promise<T | undefined> {
  try {
    return await fn()
  } catch (e) {
    toast.error(e)
  }
}
