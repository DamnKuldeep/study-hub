export const LINE_OFFSET = 3

/** Source of the Worker. LINE_OFFSET is how many lines `new Function` puts before the first line of the program. */
export const WORKER = `
const LINE_OFFSET = ${LINE_OFFSET}
const strip = (o) => {
  for (const name of ['fetch','XMLHttpRequest','WebSocket','EventSource','WebTransport','importScripts','indexedDB','caches','BroadcastChannel','SharedWorker','Worker','Request','Response','Headers','FileReader','navigator']) {
    for (let p = o; p; p = Object.getPrototypeOf(p)) {
      try { Object.defineProperty(p, name, { value: undefined, configurable: true, writable: true }) } catch (e) {}
    }
  }
}
const raf = self.requestAnimationFrame ? self.requestAnimationFrame.bind(self) : (f) => setTimeout(() => f(performance.now()), 16)
const post = self.postMessage.bind(self)
strip(self)
let paused = false, frame = null, started = 0, last = 0
const mouse = { x: -1, y: -1, down: false }
self.onmessage = (e) => {
  const m = e.data
  if (m.type === 'mouse') { mouse.x = m.x; mouse.y = m.y; mouse.down = m.down; return }
  if (m.type === 'pause') { paused = true; return }
  if (m.type === 'resume') { if (paused) { paused = false; last = performance.now(); loop() } return }
  if (m.type !== 'start') return
  const { canvas, W, H, dpr, code, ink, dry } = m
  const ctx = canvas.getContext('2d')
  canvas.width = Math.round(W * dpr); canvas.height = Math.round(H * dpr)
  ctx.scale(dpr, dpr)
  const palette = { blue: '#4f6df5', orange: '#f26a0f', green: '#2f9e5b', red: '#d64545', purple: '#8a5cf6', gray: '#8a8f98', ink }
  const num = (v, d) => (Number.isFinite(v) ? v : d)
  const obj = (o) => (o && typeof o === 'object' ? o : {})
  // dash may be written as true, a number or a list: anything else means a solid line
  const dashOf = (d) => (Array.isArray(d) ? d.map(Number).filter((v) => Number.isFinite(v) && v >= 0) : d === true ? [6, 4] : typeof d === 'number' && d > 0 ? [d, d] : [])
  const style = (o) => { const s = obj(o); ctx.setLineDash(dashOf(s.dash)); return s }
  const clear = () => { ctx.setTransform(dpr, 0, 0, dpr, 0, 0); ctx.clearRect(0, 0, W, H) }
  const circle = (x, y, r, o) => { const s = style(o); ctx.beginPath(); ctx.arc(x, y, Math.max(0, num(r, 1)), 0, Math.PI * 2); if (s.fill) { ctx.fillStyle = s.fill; ctx.fill() } if (s.stroke || !s.fill) { ctx.strokeStyle = s.stroke || ink; ctx.lineWidth = num(s.width, 1.5); ctx.stroke() } }
  const line = (x1, y1, x2, y2, o) => { const s = style(o); ctx.beginPath(); ctx.moveTo(x1, y1); ctx.lineTo(x2, y2); ctx.strokeStyle = s.color || ink; ctx.lineWidth = num(s.width, 1.5); ctx.stroke() }
  const arrow = (x1, y1, x2, y2, o) => { const s = style(o); line(x1, y1, x2, y2, s); const a = Math.atan2(y2 - y1, x2 - x1), h = num(s.head, 9); ctx.setLineDash([]); ctx.beginPath(); ctx.moveTo(x2, y2); ctx.lineTo(x2 - h * Math.cos(a - 0.4), y2 - h * Math.sin(a - 0.4)); ctx.lineTo(x2 - h * Math.cos(a + 0.4), y2 - h * Math.sin(a + 0.4)); ctx.closePath(); ctx.fillStyle = s.color || ink; ctx.fill() }
  const rect = (x, y, w, h, o) => { const s = style(o); ctx.beginPath(); if (ctx.roundRect && s.radius) ctx.roundRect(x, y, w, h, s.radius); else ctx.rect(x, y, w, h); if (s.fill) { ctx.fillStyle = s.fill; ctx.fill() } if (s.stroke || !s.fill) { ctx.strokeStyle = s.stroke || ink; ctx.lineWidth = num(s.width, 1.5); ctx.stroke() } }
  const font = (s, size) => { ctx.font = (s.weight || 'normal') + ' ' + size + 'px system-ui, sans-serif' }
  const text = (t, x, y, o) => {
    const s = obj(o); let size = num(s.size, 14)
    font(s, size)
    // maxWidth shrinks the text to fit instead of letting it run out of its box
    if (num(s.maxWidth, 0) > 0) { const w = ctx.measureText(String(t)).width; if (w > s.maxWidth) { size = Math.max(6, size * s.maxWidth / w); font(s, size) } }
    ctx.fillStyle = s.color || ink; ctx.textAlign = s.align || 'left'; ctx.textBaseline = s.baseline || 'alphabetic'; ctx.fillText(String(t), x, y)
  }
  // A labelled box centred on (cx, cy): the label is wrapped and shrunk to fit inside it.
  const box = (cx, cy, w, h, label, o) => {
    const s = obj(o); w = num(w, 100); h = num(h, 40)
    ctx.setLineDash([]); ctx.beginPath()
    if (ctx.roundRect) ctx.roundRect(cx - w / 2, cy - h / 2, w, h, num(s.radius, 8)); else ctx.rect(cx - w / 2, cy - h / 2, w, h)
    ctx.fillStyle = s.fill || 'rgba(127,127,127,0.18)'; ctx.fill(); ctx.strokeStyle = s.stroke || palette.gray; ctx.lineWidth = num(s.width, 1.5); ctx.stroke()
    let size = num(s.size, 13), lines = []
    for (; size >= 8; size -= 1) {
      font(s, size); lines = []; let cur = ''
      for (const word of String(label === undefined ? '' : label).split(' ')) { const next = cur ? cur + ' ' + word : word; if (cur && ctx.measureText(next).width > w - 12) { lines.push(cur); cur = word } else cur = next }
      lines.push(cur)
      if (lines.length * size * 1.25 <= h - 8 && lines.every((l) => ctx.measureText(l).width <= w - 8)) break
    }
    ctx.fillStyle = s.color || ink; ctx.textAlign = 'center'; ctx.textBaseline = 'middle'
    lines.forEach((l, i) => ctx.fillText(l, cx, cy + (i - (lines.length - 1) / 2) * size * 1.25))
  }
  const lerp = (a, b, t) => a + (b - a) * t
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v))
  const ease = (t) => (t < 0.5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2)
  let tick = null
  // Says what failed and, when it can be found, which line of the program it was and what that line says.
  const describe = (err) => {
    const msg = String(err && err.message ? err.message : err)
    const at = /<anonymous>:(\\d+):(\\d+)/.exec(String((err && err.stack) || ''))
    if (!at) return msg
    const n = Number(at[1]) - LINE_OFFSET
    const src = code.split('\\n')[n - 1]
    return src === undefined ? msg : msg + ' (line ' + n + ': ' + src.trim().slice(0, 120) + ')'
  }
  const animate = (fn) => { tick = fn }
  try {
    new Function('ctx', 'W', 'H', 'mouse', 'palette', 'clear', 'circle', 'line', 'arrow', 'rect', 'text', 'box', 'lerp', 'clamp', 'ease', 'animate', '"use strict";\\n' + code)(ctx, W, H, mouse, palette, clear, circle, line, arrow, rect, text, box, lerp, clamp, ease, animate)
  } catch (err) { post({ type: 'error', message: describe(err) }); return }
  if (dry) {
    // A check before anything is shown: run the program at several moments of its animation, and report what fails.
    if (tick) for (const t of [0, 0.25, 0.8, 1.7, 3.1, 6, 11, 23]) { clear(); try { tick(t, 0.016) } catch (err) { post({ type: 'error', message: describe(err) }); return } }
    post({ type: 'dry-ok' }); return
  }
  if (!tick) { post({ type: 'ready', animated: false }); return }
  post({ type: 'ready', animated: true })
  started = performance.now(); last = started
  frame = (now) => {
    // The frame time can come from just before the program started: time never runs backwards for the program.
    const t = Math.max(0, (now - started) / 1000), dt = Math.max(0, Math.min(0.1, (now - last) / 1000))
    last = now
    clear()
    try { tick(t, dt) } catch (err) { post({ type: 'error', message: describe(err) }); paused = true; return }
    post({ type: 'beat' })
  }
  loop()
}
function loop() { if (paused || !frame) return; raf((now) => { if (paused) return; frame(now); if (!paused) loop() }) }
`

