import { useEffect, useMemo, useRef, useState } from 'react'
import { compile } from '../../../core/expr'
import { Chart, COLORS, H, W } from './ChartView'
import { contour, descend1, descend2, fmt, niceTicks, type ChartSpec } from './chartSpec'

/** Gradient descent you can play with: a curve (one variable) or a landscape (two), with a learning-rate slider. */
export function Descent({ spec }: { spec: ChartSpec }) {
  const two = Array.isArray(spec.start)
  const [lr, setLr] = useState(spec.lr ?? (two ? 0.1 : 0.2))
  const [steps, setSteps] = useState(Math.min(80, spec.steps ?? 15))
  // slider position 0..1 on a log scale from 0.001 to 2
  const pos = Math.log10(lr / 0.001) / Math.log10(2 / 0.001)
  return (
    <div className="viz-wrap">
      {two ? <Landscape spec={spec} lr={lr} steps={steps} /> : <Curve spec={spec} lr={lr} steps={steps} />}
      <div className="viz-controls">
        <label>Learning rate <strong>{fmt(lr)}</strong>
          <input type="range" min="0" max="1" step="0.005" value={pos} onChange={(e) => setLr(Number((0.001 * Math.pow(2 / 0.001, Number(e.target.value))).toPrecision(2)))} aria-label="Learning rate" />
        </label>
        <label>Steps <strong>{steps}</strong>
          <input type="range" min="1" max="80" step="1" value={steps} onChange={(e) => setSteps(Number(e.target.value))} aria-label="Steps" />
        </label>
      </div>
    </div>
  )
}

function Curve({ spec, lr, steps }: { spec: ChartSpec; lr: number; steps: number }) {
  const start = spec.start as number
  const f = useMemo(() => compile(spec.fn!, ['x']), [spec.fn])
  const path = useMemo(() => descend1(spec.fn!, start, lr, steps), [spec.fn, start, lr, steps])
  const finite = path.filter((x) => Number.isFinite(x))
  const last = path[path.length - 1]
  const reach = Math.max(Math.abs(start) * 1.3 + 1, ...finite.filter((x) => Math.abs(x) < Math.abs(start) * 4 + 5).map((x) => Math.abs(x) * 1.15))
  const xmin = spec.x?.min ?? -reach, xmax = spec.x?.max ?? reach
  const drawn: ChartSpec = {
    type: 'line', title: spec.title ?? `Gradient descent on f(x) = ${spec.fn}`, x: { label: 'x', min: xmin, max: xmax }, y: spec.y ?? { label: 'f(x)' },
    series: [{ name: `f(x) = ${spec.fn}`, fn: spec.fn }, { name: 'steps', points: path.filter((x) => Math.abs(x) < 1e6).map((x) => [x, f({ x })] as [number, number]).filter((p) => Number.isFinite(p[1])), dots: true, line: true, dash: true }],
    marks: [{ x: start, y: f({ x: start }), label: 'start' }, ...(Number.isFinite(last) && Math.abs(last) < 1e6 ? [{ x: last, y: f({ x: last }), label: `x = ${fmt(last)}` }] : [])],
  }
  const blown = !Number.isFinite(last) || Math.abs(last) > Math.abs(start) * 50 + 1e3
  return (
    <>
      <Chart spec={drawn} />
      {blown && <p className="viz-note warn">The steps are growing instead of shrinking: the learning rate is too large, so every step overshoots further.</p>}
    </>
  )
}

const RAMP: [number, number, number][] = [[68, 1, 84], [59, 82, 139], [33, 145, 140], [94, 201, 98], [253, 231, 37]]
function ramp(t: number): [number, number, number] {
  const k = Math.min(0.9999, Math.max(0, t)) * (RAMP.length - 1)
  const i = Math.floor(k), f = k - i
  return [0, 1, 2].map((c) => Math.round(RAMP[i][c] + (RAMP[i + 1][c] - RAMP[i][c]) * f)) as [number, number, number]
}

function Landscape({ spec, lr, steps }: { spec: ChartSpec; lr: number; steps: number }) {
  const start = spec.start as [number, number]
  const f = useMemo(() => compile(spec.fn!, ['x', 'y']), [spec.fn])
  const reach = Math.max(Math.abs(start[0]), Math.abs(start[1])) * 1.35 + 1
  const [xmin, xmax] = [spec.x?.min ?? -reach, spec.x?.max ?? reach]
  const [ymin, ymax] = [spec.y?.min ?? -reach, spec.y?.max ?? reach]
  const N = 64
  const grid = useMemo(() => {
    const g: number[] = []
    for (let j = 0; j < N; j++) for (let i = 0; i < N; i++) g.push(f({ x: xmin + ((xmax - xmin) * i) / (N - 1), y: ymax - ((ymax - ymin) * j) / (N - 1) }))
    return g
  }, [f, xmin, xmax, ymin, ymax])
  const [lo, hi] = useMemo(() => { const v = grid.filter(Number.isFinite).sort((a, b) => a - b); return [v[0] ?? 0, v[Math.floor(v.length * 0.97)] ?? 1] }, [grid])
  const canvas = useRef<HTMLCanvasElement | null>(null)
  const [image, setImage] = useState('')
  useEffect(() => {
    const c = document.createElement('canvas')
    c.width = N; c.height = N
    const ctx = c.getContext('2d')
    if (!ctx) return
    const img = ctx.createImageData(N, N)
    grid.forEach((v, k) => { const [r, g, b] = ramp(Math.sqrt(Math.max(0, (v - lo) / (hi - lo || 1)))); img.data.set([r, g, b, 255], k * 4) })
    ctx.putImageData(img, 0, 0)
    setImage(c.toDataURL())
    canvas.current = c
  }, [grid, lo, hi])
  const left = 56, top = 34, size = Math.min(W - 80, H - 76)
  const right = left + size, bottom = top + size
  const sx = (x: number) => left + ((x - xmin) / (xmax - xmin)) * size
  const sy = (y: number) => bottom - ((y - ymin) / (ymax - ymin)) * size
  const levels = useMemo(() => Array.from({ length: 9 }, (_, i) => lo + ((hi - lo) * (i + 1)) / 10), [lo, hi])
  const lines = useMemo(() => levels.flatMap((lv) => contour(grid, N, N, lv)), [grid, levels])
  const path = useMemo(() => descend2(spec.fn!, start, lr, steps), [spec.fn, start, lr, steps])
  const inside = path.filter(([x, y]) => x >= xmin && x <= xmax && y >= ymin && y <= ymax)
  const last = path[path.length - 1]
  const blown = !Number.isFinite(last[0] + last[1]) || Math.abs(last[0]) + Math.abs(last[1]) > (Math.abs(start[0]) + Math.abs(start[1])) * 50 + 1e3
  const clip = useMemo(() => `clip-${Math.random().toString(36).slice(2)}`, [])
  const cell = size / (N - 1)
  return (
    <>
      <svg className="viz-svg" viewBox={`0 0 ${W} ${H}`} role="img" aria-label="gradient descent on a landscape">
        <text x={W / 2} y="20" textAnchor="middle" fontSize="14" fontWeight="600" fill="var(--text)">{spec.title ?? `Gradient descent on f(x, y) = ${spec.fn}`}</text>
        <defs><clipPath id={clip}><rect x={left} y={top} width={size} height={size} /></clipPath></defs>
        <g clipPath={`url(#${clip})`}>
          {image && <image href={image} x={left - cell / 2} y={top - cell / 2} width={size + cell} height={size + cell} preserveAspectRatio="none" style={{ imageRendering: 'auto' }} />}
          {lines.map((l, i) => <line key={i} x1={left + l[0] * cell} y1={top + l[1] * cell} x2={left + l[2] * cell} y2={top + l[3] * cell} stroke="#fff" strokeOpacity="0.45" strokeWidth="1" />)}
          <polyline points={inside.map(([x, y]) => `${sx(x).toFixed(1)},${sy(y).toFixed(1)}`).join(' ')} fill="none" stroke="#fff" strokeWidth="5" strokeLinejoin="round" opacity="0.9" />
          <polyline points={inside.map(([x, y]) => `${sx(x).toFixed(1)},${sy(y).toFixed(1)}`).join(' ')} fill="none" stroke={COLORS[1]} strokeWidth="2.6" strokeLinejoin="round" />
          {inside.map(([x, y], i) => <circle key={i} cx={sx(x)} cy={sy(y)} r={i === 0 ? 5.5 : 3.4} fill={i === 0 ? '#fff' : COLORS[1]} stroke="#222" strokeWidth="1" />)}
        </g>
        <rect x={left} y={top} width={size} height={size} fill="none" stroke="var(--border-strong, var(--border))" />
        <g fontSize="11" fill="var(--muted)">
          {niceTicks(xmin, xmax, 6).map((v) => <text key={`x${v}`} x={sx(v)} y={bottom + 16} textAnchor="middle">{fmt(v)}</text>)}
          {niceTicks(ymin, ymax, 6).map((v) => <text key={`y${v}`} x={left - 6} y={sy(v) + 4} textAnchor="end">{fmt(v)}</text>)}
          <text x={left + size / 2} y={bottom + 34} textAnchor="middle" fontSize="12" fill="var(--text)">x</text>
          <text transform={`translate(14,${top + size / 2}) rotate(-90)`} textAnchor="middle" fontSize="12" fill="var(--text)">y</text>
        </g>
        <g transform={`translate(${right + 24},${top})`} fontSize="12" fill="var(--text)">
          <text y="10">Start</text><text y="28" fill="var(--muted)">({fmt(start[0])}, {fmt(start[1])})</text>
          <text y="56">After {steps} steps</text><text y="74" fill="var(--muted)">{Number.isFinite(last[0]) ? `(${fmt(last[0])}, ${fmt(last[1])})` : 'diverged'}</text>
          <text y="102">Colour = f(x, y)</text><text y="120" fill="var(--muted)">dark low, bright high</text>
        </g>
      </svg>
      {blown && <p className="viz-note warn">The steps are growing instead of shrinking: the learning rate is too large.</p>}
    </>
  )
}
