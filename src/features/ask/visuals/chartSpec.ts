// What a chart block says, read and checked, plus the numbers behind it: ticks, sampled formulas, gradient descent.
// No drawing here, so it can be tested on its own.
import { compile, gradient, slope, type Fn } from '../../../core/expr'

export interface Series {
  name?: string
  /** A formula in x, for example "x^2 - 4x". */
  fn?: string
  points?: [number, number][]
  /** One number per label (bar charts), or per step (line charts). */
  values?: number[]
  dash?: boolean
  /** Draw the points as dots / as a line. A series with points and no choice gets both when it is short, a line when long. */
  dots?: boolean
  line?: boolean
}

export interface Mark { x: number; y: number; label?: string }

export interface Axis { label?: string; min?: number; max?: number }

export interface ChartSpec {
  type: 'line' | 'bar' | 'scatter' | 'area' | 'pie' | 'descent'
  title?: string
  x?: Axis
  y?: Axis
  /** The same limits written flat, which models often do. */
  xmin?: number
  xmax?: number
  ymin?: number
  ymax?: number
  labels?: string[]
  series?: Series[]
  marks?: Mark[]
  /** pie */
  values?: number[]
  /** descent: a formula in x (a curve) or in x and y (a landscape), the start, the learning rate, the number of steps. */
  fn?: string
  start?: number | [number, number]
  lr?: number
  steps?: number
}

const TYPES = ['line', 'bar', 'scatter', 'area', 'pie', 'descent']

const num = (v: unknown, what: string): number => {
  if (typeof v !== 'number' || !Number.isFinite(v)) throw new Error(`${what} must be a number`)
  return v
}

/** Read a chart block. Throws a message that says what is wrong, so the AI can be asked to fix it. */
export function parseSpec(code: string): ChartSpec {
  let raw: unknown
  try { raw = JSON.parse(code) } catch (e) { throw new Error(`The chart is not valid JSON (${(e as Error).message})`) }
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) throw new Error('The chart must be a JSON object')
  const s = raw as ChartSpec & Record<string, unknown>
  if (!TYPES.includes(s.type)) throw new Error(`type must be one of ${TYPES.join(', ')}`)
  s.x = { ...s.x, min: s.x?.min ?? s.xmin, max: s.x?.max ?? s.xmax }
  s.y = { ...s.y, min: s.y?.min ?? s.ymin, max: s.y?.max ?? s.ymax }
  if (s.type === 'pie') {
    if (!Array.isArray(s.values) || s.values.length === 0) throw new Error('A pie chart needs "values"')
    s.values.forEach((v, i) => num(v, `values[${i}]`))
    if (s.labels && s.labels.length !== s.values.length) throw new Error('"labels" and "values" must be the same length')
    return s
  }
  if (s.type === 'descent') {
    if (typeof s.fn !== 'string') throw new Error('A descent chart needs "fn", for example "x^2" or "x^2 + 4*y^2"')
    const two = Array.isArray(s.start)
    if (two && (s.start as number[]).length !== 2) throw new Error('"start" must be [x, y]')
    compile(s.fn, two ? ['x', 'y'] : ['x'])
    if (s.start === undefined) s.start = two ? [2, 2] : 3
    return s
  }
  if (!Array.isArray(s.series) || s.series.length === 0) throw new Error('"series" is missing: give each series "fn", "points" or "values"')
  if (s.series.length > 8) throw new Error('At most 8 series')
  for (const [i, se] of s.series.entries()) {
    if (se.fn !== undefined) compile(se.fn, ['x'])
    else if (se.points) se.points.forEach((p, j) => { if (!Array.isArray(p) || p.length !== 2) throw new Error(`series[${i}].points[${j}] must be [x, y]`); num(p[0], 'x'); num(p[1], 'y') })
    else if (se.values) se.values.forEach((v, j) => num(v, `series[${i}].values[${j}]`))
    else throw new Error(`series[${i}] needs "fn", "points" or "values"`)
  }
  if (s.type === 'bar' && !s.labels) throw new Error('A bar chart needs "labels"')
  return s
}

/** About `count` round numbers covering min to max. */
export function niceTicks(min: number, max: number, count = 5): number[] {
  if (!(max > min)) return [min]
  const raw = (max - min) / Math.max(1, count)
  const mag = Math.pow(10, Math.floor(Math.log10(raw)))
  const step = [1, 2, 2.5, 5, 10].map((m) => m * mag).find((s) => s >= raw) ?? mag * 10
  const out: number[] = []
  for (let v = Math.ceil(min / step) * step; v <= max + step * 1e-9; v += step) out.push(Math.abs(v) < step * 1e-9 ? 0 : Number(v.toPrecision(12)))
  return out
}

export const fmt = (n: number): string => {
  if (n === 0) return '0'
  const a = Math.abs(n)
  return a >= 1e5 || a < 1e-3 ? n.toExponential(1).replace('e+', 'e') : String(Number(n.toPrecision(3)))
}

/** Values of a formula along x. A point that is not a finite number is null, which breaks the line there. */
export function sample(f: Fn, xmin: number, xmax: number, n = 300): ([number, number] | null)[] {
  const out: ([number, number] | null)[] = []
  for (let i = 0; i <= n; i++) {
    const x = xmin + ((xmax - xmin) * i) / n
    const y = f({ x })
    out.push(Number.isFinite(y) ? [x, y] : null)
  }
  return out
}

/** A range that holds most of the values, so one huge spike (tan, 1/x) does not flatten the rest. */
export function robustRange(values: number[]): [number, number] {
  const v = values.filter(Number.isFinite).sort((a, b) => a - b)
  if (v.length === 0) return [0, 1]
  const lo = v[Math.floor(v.length * 0.02)], hi = v[Math.min(v.length - 1, Math.ceil(v.length * 0.98) - 1)]
  const pad = (hi - lo || Math.abs(hi) || 1) * 0.08
  return [lo - pad, hi + pad]
}

/** Gradient descent on a curve: the values of x, starting point first. */
export function descend1(fn: string, start: number, lr: number, steps: number): number[] {
  const f = compile(fn, ['x'])
  const g = (x: number) => f({ x })
  const out = [start]
  let x = start
  for (let i = 0; i < steps; i++) {
    x -= lr * slope(g, x)
    out.push(x)
    if (!Number.isFinite(x) || Math.abs(x) > 1e9) break
  }
  return out
}

/** Gradient descent on a landscape: the positions, starting point first. */
export function descend2(fn: string, start: [number, number], lr: number, steps: number): [number, number][] {
  const f = compile(fn, ['x', 'y'])
  const g = (x: number, y: number) => f({ x, y })
  const out: [number, number][] = [start]
  let [x, y] = start
  for (let i = 0; i < steps; i++) {
    const [gx, gy] = gradient(g, x, y)
    x -= lr * gx
    y -= lr * gy
    out.push([x, y])
    if (!Number.isFinite(x + y) || Math.abs(x) + Math.abs(y) > 1e9) break
  }
  return out
}

/** Line pieces of one contour level through a grid of values (marching squares). */
export function contour(grid: number[], nx: number, ny: number, level: number): [number, number, number, number][] {
  const segs: [number, number, number, number][] = []
  const at = (i: number, j: number) => grid[j * nx + i]
  const lerp = (a: number, b: number) => (a === b ? 0.5 : (level - a) / (b - a))
  for (let j = 0; j < ny - 1; j++) {
    for (let i = 0; i < nx - 1; i++) {
      const a = at(i, j), b = at(i + 1, j), c = at(i + 1, j + 1), d = at(i, j + 1)
      if (![a, b, c, d].every(Number.isFinite)) continue
      const code = (a > level ? 1 : 0) | (b > level ? 2 : 0) | (c > level ? 4 : 0) | (d > level ? 8 : 0)
      if (code === 0 || code === 15) continue
      const top: [number, number] = [i + lerp(a, b), j], right: [number, number] = [i + 1, j + lerp(b, c)]
      const bottom: [number, number] = [i + lerp(d, c), j + 1], left: [number, number] = [i, j + lerp(a, d)]
      const add = (p: [number, number], q: [number, number]) => segs.push([p[0], p[1], q[0], q[1]])
      switch (code) {
        case 1: case 14: add(left, top); break
        case 2: case 13: add(top, right); break
        case 3: case 12: add(left, right); break
        case 4: case 11: add(right, bottom); break
        case 6: case 9: add(top, bottom); break
        case 7: case 8: add(left, bottom); break
        case 5: add(left, top); add(right, bottom); break
        case 10: add(top, right); add(left, bottom); break
      }
    }
  }
  return segs
}
