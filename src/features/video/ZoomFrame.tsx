import { useEffect, useRef, useState, type RefObject } from 'react'
import { STATE, type YTPlayer } from './youtube'

const MAX_ZOOM = 5
const DRAG_SLOP = 4
/** Left free at the bottom (when not zoomed) so YouTube's own control bar can be used. */
const CONTROLS_STRIP = 64
const SEEK_SMALL = 5
const SEEK_BIG = 10
/** Pinching out below this goes back to the normal view. */
const SNAP = 1.04

interface View { z: number; x: number; y: number }
const FIT: View = { z: 1, x: 0, y: 0 }

/** Keep the zoomed picture covering the frame: no empty edges. */
function clamp(v: View, w: number, h: number): View {
  const z = Math.min(MAX_ZOOM, Math.max(1, v.z))
  if (z <= 1) return FIT
  return { z, x: Math.min(0, Math.max(w - w * z, v.x)), y: Math.min(0, Math.max(h - h * z, v.y)) }
}

/**
 * The video frame. Pinch on the touchpad (or Ctrl + scroll) to zoom toward the point under the
 * cursor; drag or two-finger scroll to move around while zoomed; double-click to reset.
 * `layer` is where the YouTube player is created.
 *
 * A transparent layer sits over the picture to catch those gestures, since the YouTube page
 * itself can't see them. It leaves YouTube's control bar free at the bottom when not zoomed.
 * Zoomed in, YouTube's bar is magnified along with the picture, so click and the usual
 * keyboard keys (space, arrows, J, L, K, M) control playback instead.
 */
export function ZoomFrame({ layer, player }: { layer: RefObject<HTMLDivElement | null>; player: RefObject<YTPlayer | null> }) {
  const frame = useRef<HTMLDivElement>(null)
  const catcher = useRef<HTMLDivElement>(null)
  const [view, setView] = useState<View>(FIT)
  const viewRef = useRef(view)
  viewRef.current = view
  const drag = useRef<{ x: number; y: number; moved: number } | null>(null)

  const size = () => {
    const r = frame.current?.getBoundingClientRect()
    return { w: r?.width ?? 0, h: r?.height ?? 0 }
  }

  /** Change the zoom to `z`, keeping the point (px, py) of the frame where it is. */
  const zoomAt = (z: number, px: number, py: number) => {
    const { w, h } = size()
    const v = viewRef.current
    const k = z / v.z
    setView(clamp({ z, x: px - (px - v.x) * k, y: py - (py - v.y) * k }, w, h))
  }

  // React registers wheel listeners as passive, so gestures need a native, cancelable one.
  useEffect(() => {
    const el = catcher.current
    if (!el) return
    const onWheel = (e: WheelEvent) => {
      const r = el.getBoundingClientRect()
      const { w, h } = size()
      const v = viewRef.current
      if (e.ctrlKey) {
        // A touchpad pinch arrives as Ctrl + wheel. Zoom around the cursor.
        e.preventDefault()
        const delta = Math.max(-40, Math.min(40, e.deltaY))
        // Pinch events arrive as many tiny steps, so small zooms must be kept, not rounded away.
        let z = Math.min(MAX_ZOOM, Math.max(1, v.z * Math.exp(-delta * 0.012)))
        if (delta > 0 && z < SNAP) z = 1
        zoomAt(z, e.clientX - r.left, e.clientY - r.top)
      } else if (v.z > 1) {
        // Two-finger scroll moves around the zoomed picture.
        e.preventDefault()
        setView(clamp({ ...v, x: v.x - e.deltaX, y: v.y - e.deltaY }, w, h))
      }
      // Not zoomed: leave a plain scroll alone so the page still scrolls.
    }
    // Safari-style engines (the Mac webview) report a pinch as gesture events instead.
    let base = 1
    let at = { x: 0, y: 0 }
    const onGestureStart = (e: Event) => {
      e.preventDefault()
      base = viewRef.current.z
      const g = e as unknown as { clientX: number; clientY: number }
      const r = el.getBoundingClientRect()
      at = { x: g.clientX - r.left, y: g.clientY - r.top }
    }
    const onGestureChange = (e: Event) => {
      e.preventDefault()
      const scale = (e as unknown as { scale: number }).scale
      let z = Math.min(MAX_ZOOM, Math.max(1, base * scale))
      if (z < SNAP) z = 1
      zoomAt(z, at.x, at.y)
    }
    el.addEventListener('wheel', onWheel, { passive: false })
    el.addEventListener('gesturestart', onGestureStart)
    el.addEventListener('gesturechange', onGestureChange)
    return () => {
      el.removeEventListener('wheel', onWheel)
      el.removeEventListener('gesturestart', onGestureStart)
      el.removeEventListener('gesturechange', onGestureChange)
    }
  }, [])

  const togglePlay = () => {
    const p = player.current
    if (!p) return
    if (p.getPlayerState() === STATE.PLAYING) p.pauseVideo()
    else p.playVideo()
  }
  const skip = (seconds: number) => {
    const p = player.current
    if (p) p.seekTo(Math.max(0, p.getCurrentTime() + seconds), true)
  }

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return
    const p = player.current
    const key = e.key.toLowerCase()
    if (['+', '=', '-', '_', '0'].includes(key)) {
      // Keyboard zoom: + and - around the centre of the frame, 0 to reset.
      e.preventDefault()
      const { w, h } = size()
      const v = viewRef.current
      if (key === '0') return setView(FIT)
      const z = Math.min(MAX_ZOOM, Math.max(1, v.z * (key === '-' || key === '_' ? 1 / 1.25 : 1.25)))
      return zoomAt(z < SNAP ? 1 : z, w / 2, h / 2)
    }
    const handled = ' k j l arrowleft arrowright m'.split(' ').includes(key) || key === ' '
    if (!handled || !p) return
    e.preventDefault()
    if (key === ' ' || key === 'k') togglePlay()
    else if (key === 'arrowleft') skip(-SEEK_SMALL)
    else if (key === 'arrowright') skip(SEEK_SMALL)
    else if (key === 'j') skip(-SEEK_BIG)
    else if (key === 'l') skip(SEEK_BIG)
    else if (key === 'm') (p.isMuted() ? p.unMute() : p.mute())
  }

  const zoomed = view.z > 1
  return (
    <div className="player-frame" ref={frame}>
      <div
        ref={layer}
        className="zoom-layer"
        style={{ transform: `translate(${view.x}px, ${view.y}px) scale(${view.z})` }}
      />
      <div
        ref={catcher}
        className="zoom-catcher"
        tabIndex={-1}
        style={{ bottom: zoomed ? 0 : CONTROLS_STRIP, cursor: zoomed ? 'grab' : 'default' }}
        onKeyDown={onKeyDown}
        onDoubleClick={() => setView(FIT)}
        onPointerDown={(e) => {
          e.currentTarget.focus({ preventScroll: true })
          e.currentTarget.setPointerCapture(e.pointerId)
          drag.current = { x: e.clientX, y: e.clientY, moved: 0 }
        }}
        onPointerMove={(e) => {
          const d = drag.current
          if (!d || !zoomed) return
          const dx = e.clientX - d.x
          const dy = e.clientY - d.y
          d.x = e.clientX
          d.y = e.clientY
          d.moved += Math.abs(dx) + Math.abs(dy)
          const { w, h } = size()
          setView((v) => clamp({ ...v, x: v.x + dx, y: v.y + dy }, w, h))
        }}
        onPointerUp={() => {
          if (drag.current && drag.current.moved < DRAG_SLOP) togglePlay()
          drag.current = null
        }}
        onPointerCancel={() => { drag.current = null }}
      />
      {zoomed && <span className="zoom-chip">{Math.round(view.z * 100)}% · double-click to reset</span>}
    </div>
  )
}
