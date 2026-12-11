// Runs the short JavaScript programs the AI writes to calculate things. Each runs in its own Worker with the
// network, storage and file APIs removed, and is stopped if it takes too long. Nothing here can see the app's data.
import { listen } from '@tauri-apps/api/event'
import { ipc } from '../../core/ipc'
import { checkVisual } from './visuals/check'

const TIME_LIMIT_MS = 6000
const MAX_OUTPUT = 6000

/** What runs inside the Worker: take away everything that reaches outside, add a few helpers, run, report. */
const WORKER = `
const strip = (o) => {
  for (const name of ['fetch','XMLHttpRequest','WebSocket','EventSource','WebTransport','importScripts','indexedDB','caches','BroadcastChannel','SharedWorker','Worker','Request','Response','Headers','FileReader','navigator']) {
    for (let p = o; p; p = Object.getPrototypeOf(p)) {
      try { Object.defineProperty(p, name, { value: undefined, configurable: true, writable: true }) } catch (e) {}
    }
  }
}
strip(self)
const post = self.postMessage.bind(self)
const lines = []
let size = 0
const show = (v) => {
  if (typeof v === 'string') return v
  if (typeof v === 'number') return Number.isInteger(v) ? String(v) : String(Math.round(v * 1e9) / 1e9)
  try { return JSON.stringify(v, (k, x) => (typeof x === 'number' && !Number.isInteger(x) ? Math.round(x * 1e9) / 1e9 : x)) ?? String(v) } catch (e) { return String(v) }
}
const log = (...a) => { const t = a.map(show).join(' '); size += t.length + 1; if (size <= ${MAX_OUTPUT}) lines.push(t) }
const console = { log, info: log, warn: log, error: log, table: log, debug: log }
const linspace = (a, b, n) => Array.from({ length: n }, (_, i) => (n === 1 ? a : a + ((b - a) * i) / (n - 1)))
const range = (n) => Array.from({ length: n }, (_, i) => i)
const sum = (a) => a.reduce((s, x) => s + x, 0)
const mean = (a) => (a.length ? sum(a) / a.length : NaN)
const round = (x, d = 0) => Math.round(x * 10 ** d) / 10 ** d
self.onmessage = (e) => {
  try {
    const result = new Function('console', 'linspace', 'range', 'sum', 'mean', 'round', '"use strict";\\n' + e.data)(console, linspace, range, sum, mean, round)
    if (result !== undefined && lines.length === 0) log(result)
    post({ ok: true, out: lines.join('\\n') + (size > ${MAX_OUTPUT} ? '\\n[output cut]' : '') })
  } catch (err) {
    post({ ok: false, out: lines.join('\\n'), error: String(err && err.stack ? String(err.stack).split('\\n')[0] : err) })
  }
}
`

export interface RunResult { ok: boolean; out: string; error?: string }

export function runCode(code: string): Promise<RunResult> {
  return new Promise((resolve) => {
    const url = URL.createObjectURL(new Blob([WORKER], { type: 'text/javascript' }))
    const worker = new Worker(url)
    const done = (r: RunResult) => { clearTimeout(timer); worker.terminate(); URL.revokeObjectURL(url); resolve(r) }
    const timer = setTimeout(() => done({ ok: false, out: '', error: `It ran for more than ${TIME_LIMIT_MS / 1000} seconds and was stopped.` }), TIME_LIMIT_MS)
    worker.onmessage = (e: MessageEvent<RunResult>) => done(e.data)
    worker.onerror = (e) => done({ ok: false, out: '', error: e.message || 'The program could not start.' })
    worker.postMessage(code)
  })
}

let started = false

/** Answer the app's requests to run code. Safe to call more than once. */
export function startCodeRunner() {
  if (started) return
  started = true
  listen<{ id: string; code: string }>('run-code', async (e) => {
    const r = await runCode(e.payload.code).catch((err): RunResult => ({ ok: false, out: '', error: String(err) }))
    await ipc.aiDeliverPage(e.payload.id, JSON.stringify(r)).catch(() => {})
  })
  // Before an answer is shown, each picture in it is tried here, so one that would fail can be repaired first.
  listen<{ id: string; kind: string; code: string }>('check-visual', async (e) => {
    const error = await checkVisual(e.payload.kind, e.payload.code).catch((err) => String(err))
    await ipc.aiDeliverPage(e.payload.id, JSON.stringify({ ok: error === null, error })).catch(() => {})
  })
}
