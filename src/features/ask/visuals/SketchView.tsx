import { useEffect, useRef, useState } from 'react'
import { Broken } from './Broken'
import { WORKER } from './sketchWorker'

const HEIGHT = 360
const STALL_MS = 3000

/** A ```sketch block: JavaScript that draws, and animates, on a canvas. */
export function SketchView({ code }: { code: string }) {
  const host = useRef<HTMLDivElement>(null)
  const worker = useRef<Worker | null>(null)
  const [error, setError] = useState('')
  const [playing, setPlaying] = useState(true)
  const [animated, setAnimated] = useState(false)
  const [visible, setVisible] = useState(true)

  useEffect(() => {
    const el = host.current
    if (!el) return
    if (!('transferControlToOffscreen' in HTMLCanvasElement.prototype)) { setError('This system cannot draw animations in the background.'); return }
    setError('')
    const W = Math.max(280, Math.min(760, el.clientWidth || 700))
    const canvas = document.createElement('canvas')
    canvas.className = 'sketch-canvas'
    canvas.style.width = `${W}px`; canvas.style.height = `${HEIGHT}px`
    el.appendChild(canvas)
    const off = canvas.transferControlToOffscreen()
    const url = URL.createObjectURL(new Blob([WORKER], { type: 'text/javascript' }))
    const w = new Worker(url)
    worker.current = w
    let ready = false
    let beat = performance.now(), running = true // until the program has run once, so an endless loop right at the start is caught too
    w.onmessage = (e: MessageEvent<{ type: string; message?: string; animated?: boolean }>) => {
      if (e.data.type === 'beat') beat = performance.now()
      else if (e.data.type === 'ready') { ready = true; running = !!e.data.animated; beat = performance.now(); setAnimated(!!e.data.animated) }
      else if (e.data.type === 'error') { running = false; setError(e.data.message ?? 'The drawing code failed.') }
    }
    w.onerror = (e) => { running = false; setError(e.message || 'The drawing code could not start.') }
    const onMove = (ev: PointerEvent) => { const r = canvas.getBoundingClientRect(); w.postMessage({ type: 'mouse', x: ev.clientX - r.left, y: ev.clientY - r.top, down: ev.buttons > 0 }) }
    canvas.addEventListener('pointermove', onMove)
    canvas.addEventListener('pointerdown', onMove)
    canvas.addEventListener('pointerup', onMove)
    const guard = setInterval(() => {
      if (running && (!ready || (playingRef.current && visibleRef.current)) && performance.now() - beat > STALL_MS) {
        running = false; w.terminate(); setError('The drawing code ran for too long without finishing a frame, so it was stopped. It probably contains an endless loop.')
      }
    }, 1000)
    w.postMessage({ type: 'start', canvas: off, W, H: HEIGHT, dpr: Math.min(2, window.devicePixelRatio || 1), code, ink: getComputedStyle(el).color }, [off])
    return () => { clearInterval(guard); canvas.removeEventListener('pointermove', onMove); w.terminate(); URL.revokeObjectURL(url); canvas.remove(); worker.current = null }
  }, [code])

  const playingRef = useRef(playing), visibleRef = useRef(visible)
  playingRef.current = playing; visibleRef.current = visible
  useEffect(() => {
    const el = host.current
    if (!el || !('IntersectionObserver' in window)) return
    const io = new IntersectionObserver(([e]) => setVisible(e.isIntersecting))
    io.observe(el)
    return () => io.disconnect()
  }, [])
  useEffect(() => { worker.current?.postMessage({ type: playing && visible ? 'resume' : 'pause' }) }, [playing, visible])

  if (error) return <Broken kind="sketch" message={error} code={code} what="The drawing code you wrote" />
  return (
    <div className="viz-wrap sketch">
      <div ref={host} className="sketch-host" />
      {animated && <div className="viz-actions"><button className="btn" onClick={() => setPlaying((p) => !p)}>{playing ? 'Pause' : 'Play'}</button></div>}
    </div>
  )
}
