import { useEffect, useMemo, useRef, useState } from 'react'
import { fmt } from './chartSpec'

export type Activation = 'tanh' | 'relu' | 'sigmoid'
export interface NetSpec { title?: string; layers: number[]; names: string[]; labels: string[][]; activation: Activation; seed: number }

const act: Record<Activation, { f: (z: number) => number; d: (a: number) => number }> = {
  tanh: { f: Math.tanh, d: (a) => 1 - a * a },
  relu: { f: (z) => Math.max(0, z), d: (a) => (a > 0 ? 1 : 0) },
  sigmoid: { f: (z) => 1 / (1 + Math.exp(-z)), d: (a) => a * (1 - a) },
}

/** A ```network block: how many neurons in each layer, and optionally names and labels. */
export function parseNet(code: string): NetSpec {
  let raw: any
  try { raw = JSON.parse(code) } catch { throw new Error('The network block is not valid JSON.') }
  const layers = raw?.layers
  if (!Array.isArray(layers) || layers.length < 2 || layers.length > 7 || layers.some((n: unknown) => !Number.isInteger(n) || (n as number) < 1 || (n as number) > 12))
    throw new Error('"layers" must list 2 to 7 layer sizes, each between 1 and 12, for example [3, 4, 4, 1].')
  const n = layers.length as number
  const names = Array.from({ length: n }, (_, i) => String(raw.names?.[i] ?? (i === 0 ? 'Input' : i === n - 1 ? 'Output' : n > 3 ? `Hidden ${i}` : 'Hidden')))
  const labels = layers.map((size: number, l: number) => Array.from({ length: size }, (_, i) => String(raw.labels?.[l]?.[i] ?? '')))
  const activation: Activation = raw.activation in act ? raw.activation : 'tanh'
  return { title: typeof raw.title === 'string' ? raw.title : undefined, layers, names, labels, activation, seed: Number.isFinite(raw.seed) ? raw.seed : 7 }
}

const rng = (seed: number) => () => {
  seed = (seed + 0x6d2b79f5) >>> 0
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}

/** Weights W[l][j][i] join neuron i of layer l to neuron j of layer l+1; B[l][j] is that neuron's bias. */
interface Net { W: number[][][]; B: number[][]; x: number[] }
const TARGET = 0.5

function init(s: NetSpec): Net {
  const r = rng(s.seed)
  const W = s.layers.slice(1).map((n, l) => Array.from({ length: n }, () => Array.from({ length: s.layers[l] }, () => (r() * 2 - 1) * (2.2 / Math.sqrt(s.layers[l])))))
  const B = s.layers.slice(1).map((n) => Array.from({ length: n }, () => (r() * 2 - 1) * 0.3))
  return { W, B, x: Array.from({ length: s.layers[0] }, () => Math.round((r() * 2 - 1) * 100) / 100) }
}

function forward(net: Net, a: Activation) {
  const A: number[][] = [net.x]
  net.W.forEach((Wl, l) => A.push(Wl.map((row, j) => act[a].f(row.reduce((s, w, i) => s + w * A[l][i], net.B[l][j])))))
  const out = A[A.length - 1]
  return { A, loss: out.reduce((s, v) => s + (v - TARGET) ** 2, 0) / out.length }
}

/** Gradients: dA[l][i] is how the loss changes with neuron i of layer l; gW and gB are for the weights and biases. */
function backward(net: Net, A: number[][], a: Activation) {
  const L = A.length
  const dA: number[][] = A.map((l) => l.map(() => 0))
  dA[L - 1] = A[L - 1].map((v) => (2 * (v - TARGET)) / A[L - 1].length)
  const gW = net.W.map((Wl) => Wl.map((row) => row.map(() => 0)))
  const gB = net.B.map((b) => b.map(() => 0))
  for (let l = L - 1; l >= 1; l--) {
    net.W[l - 1].forEach((row, j) => {
      const dz = dA[l][j] * act[a].d(A[l][j])
      gB[l - 1][j] = dz
      row.forEach((w, i) => { gW[l - 1][j][i] = dz * A[l - 1][i]; dA[l - 1][i] += dz * w })
    })
  }
  return { dA, gW, gB }
}

type Mode = 'both' | 'forward' | 'backward'
interface Beat { dir: 'fwd' | 'loss' | 'bwd'; layer: number }

const beatsFor = (L: number, mode: Mode): Beat[] => {
  const fwd: Beat[] = Array.from({ length: L }, (_, l) => ({ dir: 'fwd', layer: l }))
  const bwd: Beat[] = Array.from({ length: L }, (_, k) => ({ dir: 'bwd', layer: L - 1 - k }))
  const loss: Beat = { dir: 'loss', layer: L - 1 }
  return mode === 'forward' ? fwd : mode === 'backward' ? [loss, ...bwd] : [...fwd, loss, ...bwd]
}

const VW = 720
const BLUE = '#4f6df5', ORANGE = '#f26a0f', RED = '#d64545'

/** A network drawn as circles and lines, with a forward pass and a backward pass that animate on real numbers. */
export function NetworkView({ spec }: { spec: NetSpec }) {
  const [net, setNet] = useState(() => init(spec))
  const [mode, setMode] = useState<Mode>('both')
  const [beat, setBeat] = useState(0)
  const [playing, setPlaying] = useState(() => !window.matchMedia('(prefers-reduced-motion: reduce)').matches)
  const [visible, setVisible] = useState(true)
  const [trained, setTrained] = useState(0)
  const [speed, setSpeed] = useState(1)
  const box = useRef<HTMLDivElement>(null)

  const L = spec.layers.length
  const beats = useMemo(() => beatsFor(L, mode), [L, mode])
  const cur = beats[Math.min(beat, beats.length - 1)]
  const fw = useMemo(() => forward(net, spec.activation), [net, spec.activation])
  const bw = useMemo(() => backward(net, fw.A, spec.activation), [net, fw, spec.activation])

  useEffect(() => {
    const el = box.current
    if (!el || !('IntersectionObserver' in window)) return
    const io = new IntersectionObserver(([e]) => setVisible(e.isIntersecting))
    io.observe(el)
    return () => io.disconnect()
  }, [])
  useEffect(() => {
    if (!playing || !visible) return
    const id = setInterval(() => setBeat((b) => (b + 1) % (beats.length + 1)), 1100 / speed)
    return () => clearInterval(id)
  }, [playing, visible, beats.length, speed])

  const maxN = Math.max(...spec.layers)
  const VH = Math.max(230, 90 + maxN * 46)
  const x = (l: number) => 70 + (l * (VW - 140)) / Math.max(1, L - 1)
  const y = (l: number, i: number) => 50 + ((VH - 80) * (i + 0.5)) / spec.layers[l]
  const R = Math.min(16, (VH - 80) / maxN / 2.4)

  const gMax = Math.max(1e-9, ...bw.dA.flat().map(Math.abs))
  const edgeFlow = (l: number) => (cur.dir === 'fwd' && cur.layer === l + 1 && beat < beats.length ? 'flow-fwd' : cur.dir === 'bwd' && cur.layer === l && beat < beats.length ? 'flow-bwd' : '')

  const node = (l: number, i: number) => {
    const showFwd = cur.dir === 'fwd' ? l <= cur.layer : true
    const grad = cur.dir === 'bwd' && l >= cur.layer
    const v = fw.A[l][i]
    if (grad) { const g = bw.dA[l][i]; return { fill: RED, op: 0.15 + 0.85 * Math.min(1, Math.abs(g) / gMax), text: fmt(g), ring: RED } }
    if (showFwd) return { fill: v >= 0 ? BLUE : ORANGE, op: 0.15 + 0.85 * Math.min(1, Math.abs(v)), text: fmt(v), ring: v >= 0 ? BLUE : ORANGE }
    return { fill: 'transparent', op: 1, text: '', ring: 'var(--muted)' }
  }

  const out = fw.A[L - 1].map((v) => fmt(v)).join(', ')
  const caption = beat >= beats.length ? 'Starting over.'
    : cur.dir === 'fwd' ? (cur.layer === 0 ? `Inputs enter the network: ${fw.A[0].map(fmt).join(', ')}.` : `${spec.names[cur.layer]}: each neuron adds up its inputs times the weights, adds a bias, and applies ${spec.activation}.`)
    : cur.dir === 'loss' ? `The output ${out} is compared with the target ${TARGET}: loss = ${fmt(fw.loss)}.`
    : cur.layer === L - 1 ? 'The loss gradient starts at the output neurons.' : cur.layer === 0 ? 'Gradients reach the inputs. Every weight now knows which way to move.' : `${spec.names[cur.layer]}: gradients arrive from the right and are passed on through the weights.`

  const train = (n: number) => {
    let cur = net
    for (let s = 0; s < n; s++) {
      const f = forward(cur, spec.activation), b = backward(cur, f.A, spec.activation)
      cur = { ...cur, W: cur.W.map((Wl, l) => Wl.map((row, j) => row.map((w, i) => w - 0.08 * b.gW[l][j][i]))), B: cur.B.map((bl, l) => bl.map((v, j) => v - 0.08 * b.gB[l][j])) }
    }
    setNet(cur); setTrained((t) => t + n)
  }

  return (
    <div className="viz-wrap net" ref={box}>
      {spec.title && <div className="viz-title">{spec.title}</div>}
      <svg className="viz-svg" viewBox={`0 0 ${VW} ${VH}`} role="img" aria-label={spec.title ?? 'Neural network'}>
        {spec.layers.map((_, l) => <text key={l} x={x(l)} y={22} textAnchor="middle" className="net-layer">{spec.names[l]}</text>)}
        {net.W.map((Wl, l) => Wl.map((row, j) => row.map((w, i) => (
          <line key={`${l}-${j}-${i}`} className={`net-edge ${edgeFlow(l)}`} x1={x(l)} y1={y(l, i)} x2={x(l + 1)} y2={y(l + 1, j)}
            stroke={cur.dir === 'bwd' && cur.layer <= l && beat < beats.length ? RED : w >= 0 ? BLUE : ORANGE} strokeOpacity={0.18 + 0.55 * Math.min(1, Math.abs(w))} strokeWidth={0.6 + 2.2 * Math.min(1, Math.abs(w))} />
        ))))}
        {spec.layers.map((n, l) => Array.from({ length: n }, (_, i) => {
          const s = node(l, i)
          return (
            <g key={`${l}-${i}`}>
              <circle cx={x(l)} cy={y(l, i)} r={R} fill={s.fill} fillOpacity={s.op} stroke={s.ring} strokeWidth={1.6} className="net-node" />
              {s.text && R >= 11 && <text x={x(l)} y={y(l, i) + 3} textAnchor="middle" className="net-val">{s.text}</text>}
              {spec.labels[l][i] && <text x={l === L - 1 ? x(l) + R + 6 : x(l) - R - 6} y={y(l, i) + 4} textAnchor={l === L - 1 ? 'start' : 'end'} className="net-label">{spec.labels[l][i]}</text>}
              <title>{`${spec.names[l]} neuron ${i + 1}: value ${fmt(fw.A[l][i])}`}</title>
            </g>
          )
        }))}
      </svg>
      <p className="viz-note net-caption" aria-live="polite">{caption}</p>
      <div className="viz-actions net-controls">
        <button className="btn" onClick={() => setPlaying((p) => !p)}>{playing ? 'Pause' : 'Play'}</button>
        <button className="btn" onClick={() => { setPlaying(false); setBeat((b) => (b + 1) % beats.length) }}>Step</button>
        {(['both', 'forward', 'backward'] as Mode[]).map((m) => <button key={m} className={`btn${mode === m ? ' primary' : ''}`} onClick={() => { setMode(m); setBeat(0) }}>{m === 'both' ? 'Forward and back' : m === 'forward' ? 'Forward' : 'Backward'}</button>)}
        <button className="btn" onClick={() => train(1)}>Train one step</button>
        <button className="btn" onClick={() => train(20)}>Train 20 steps</button>
        <button className="btn" onClick={() => { setNet(init(spec)); setTrained(0); setBeat(0) }}>Reset</button>
      </div>
      <div className="viz-controls">
        <label>Speed <strong>{speed.toFixed(1)}×</strong><input type="range" min="0.4" max="3" step="0.1" value={speed} onChange={(e) => setSpeed(Number(e.target.value))} aria-label="Speed" /></label>
        <span className="viz-note">Loss <strong>{fmt(fw.loss)}</strong>{trained ? ` after ${trained} training step${trained === 1 ? '' : 's'}` : ''}. Blue lines are positive weights, orange are negative; thicker is larger. Red is a gradient going backward.</span>
      </div>
    </div>
  )
}
