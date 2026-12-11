import { useMemo } from 'react'
import { compile } from '../../../core/expr'
import { fmt, niceTicks, robustRange, sample, type ChartSpec, type Series } from './chartSpec'

export const COLORS = ['#4c6ef5', '#f76707', '#37b24d', '#ae3ec9', '#1098ad', '#f59f00', '#e64980', '#868e96']
const W = 640
const H = 340

interface Drawn { name: string; color: string; segments: [number, number][][]; dots: [number, number][]; dash: boolean; line: boolean }

/** Turn the series into pieces to draw, with the x and y ranges they need. */
function prepare(spec: ChartSpec) {
  const xmin0 = spec.x?.min, xmax0 = spec.x?.max
  const lo = xmin0 ?? -5, hi = xmax0 ?? 5
  const drawn: Drawn[] = []
  const allX: number[] = [], allY: number[] = []
  ;(spec.series ?? []).forEach((s: Series, i) => {
    const color = COLORS[i % COLORS.length]
    let pts: ([number, number] | null)[]
    if (s.fn !== undefined) {
      const f = compile(s.fn, ['x'])
      const a = xmin0 ?? (spec.series!.some((o) => o.points) ? Math.min(...spec.series!.flatMap((o) => o.points?.map((p) => p[0]) ?? [])) : lo)
      const b = xmax0 ?? (spec.series!.some((o) => o.points) ? Math.max(...spec.series!.flatMap((o) => o.points?.map((p) => p[0]) ?? [])) : hi)
      pts = sample(f, a, b === a ? a + 1 : b)
    } else if (s.points) pts = s.points
    else pts = (s.values ?? []).map((v, j) => [j + 1, v] as [number, number])
    const real = pts.filter((p): p is [number, number] => !!p)
    real.forEach((p) => { allX.push(p[0]); allY.push(p[1]) })
    const segments: [number, number][][] = []
    let cur: [number, number][] = []
    for (const p of pts) { if (p) cur.push(p); else if (cur.length) { segments.push(cur); cur = [] } }
    if (cur.length) segments.push(cur)
    const many = real.length > 40
    const line = s.line ?? (spec.type !== 'scatter')
    const dots = s.dots ?? (spec.type === 'scatter' || (s.fn === undefined && !many))
    drawn.push({ name: s.name ?? (s.fn ? `y = ${s.fn}` : `series ${i + 1}`), color, segments, dots: dots ? real : [], dash: !!s.dash, line })
  })
  spec.marks?.forEach((m) => { allX.push(m.x); allY.push(m.y) })
  const xs = allX.length ? [Math.min(...allX), Math.max(...allX)] : [0, 1]
  let [xmin, xmax] = [xmin0 ?? xs[0], xmax0 ?? xs[1]]
  if (xmin === xmax) { xmin -= 1; xmax += 1 }
  const inside = allY.filter((_, k) => allX[k] >= xmin && allX[k] <= xmax)
  let [ymin, ymax] = spec.y?.min !== undefined && spec.y?.max !== undefined ? [spec.y.min, spec.y.max] : robustRange(inside.length ? inside : allY)
  if (spec.y?.min !== undefined) ymin = spec.y.min
  if (spec.y?.max !== undefined) ymax = spec.y.max
  if (spec.type === 'area') ymin = Math.min(ymin, 0)
  if (ymin === ymax) { ymin -= 1; ymax += 1 }
  return { drawn, xmin, xmax, ymin, ymax }
}

function Legend({ items, x, y }: { items: { name: string; color: string; dash?: boolean }[]; x: number; y: number }) {
  let cx = x
  return (
    <g fontSize="12" fill="var(--text)">
      {items.map((it) => {
        const at = cx
        cx += 34 + it.name.length * 6.6
        return (
          <g key={it.name} transform={`translate(${at},${y})`}>
            <line x1="0" x2="18" y1="0" y2="0" stroke={it.color} strokeWidth="2.5" strokeDasharray={it.dash ? '5 3' : undefined} />
            <text x="23" y="4">{it.name}</text>
          </g>
        )
      })}
    </g>
  )
}

function Frame({ title, children, legend }: { title?: string; children: React.ReactNode; legend?: { name: string; color: string; dash?: boolean }[] }) {
  return (
    <svg className="viz-svg" viewBox={`0 0 ${W} ${H}`} role="img" aria-label={title ?? 'chart'}>
      {title && <text x={W / 2} y="20" textAnchor="middle" fontSize="14" fontWeight="600" fill="var(--text)">{title}</text>}
      {legend && legend.length > 1 && <Legend items={legend} x={56} y={title ? 40 : 18} />}
      {children}
    </svg>
  )
}

export function Chart({ spec }: { spec: ChartSpec }) {
  if (spec.type === 'pie') return <Pie spec={spec} />
  if (spec.type === 'bar') return <Bars spec={spec} />
  return <Plot spec={spec} />
}

function Axes({ xmin, xmax, ymin, ymax, spec, left, top, right, bottom, xTicks, yTicks, xLabels }: { xmin: number; xmax: number; ymin: number; ymax: number; spec: ChartSpec; left: number; top: number; right: number; bottom: number; xTicks?: number[]; yTicks?: number[]; xLabels?: string[] }) {
  const sx = (x: number) => left + ((x - xmin) / (xmax - xmin)) * (right - left)
  const sy = (y: number) => bottom - ((y - ymin) / (ymax - ymin)) * (bottom - top)
  const xt = xTicks ?? niceTicks(xmin, xmax, 7)
  const yt = yTicks ?? niceTicks(ymin, ymax, 5)
  return (
    <g fontSize="11" fill="var(--muted)">
      {yt.map((v) => (
        <g key={`y${v}`}>
          <line x1={left} x2={right} y1={sy(v)} y2={sy(v)} stroke="var(--border)" strokeWidth="1" />
          <text x={left - 6} y={sy(v) + 4} textAnchor="end">{fmt(v)}</text>
        </g>
      ))}
      {xt.map((v, i) => (
        <g key={`x${v}`}>
          <line x1={sx(v)} x2={sx(v)} y1={top} y2={bottom} stroke="var(--border)" strokeWidth="1" opacity="0.6" />
          <text x={sx(v)} y={bottom + 16} textAnchor="middle">{xLabels ? xLabels[i] ?? '' : fmt(v)}</text>
        </g>
      ))}
      {ymin < 0 && ymax > 0 && <line x1={left} x2={right} y1={sy(0)} y2={sy(0)} stroke="var(--muted)" strokeWidth="1.2" />}
      {xmin < 0 && xmax > 0 && !xLabels && <line x1={sx(0)} x2={sx(0)} y1={top} y2={bottom} stroke="var(--muted)" strokeWidth="1.2" />}
      <rect x={left} y={top} width={right - left} height={bottom - top} fill="none" stroke="var(--border-strong, var(--border))" />
      {spec.x?.label && <text x={(left + right) / 2} y={bottom + 36} textAnchor="middle" fontSize="12" fill="var(--text)">{spec.x.label}</text>}
      {spec.y?.label && <text transform={`translate(14,${(top + bottom) / 2}) rotate(-90)`} textAnchor="middle" fontSize="12" fill="var(--text)">{spec.y.label}</text>}
    </g>
  )
}

function Plot({ spec }: { spec: ChartSpec }) {
  const p = useMemo(() => prepare(spec), [spec])
  const left = 56, right = W - 16, top = spec.title ? (p.drawn.length > 1 ? 50 : 34) : p.drawn.length > 1 ? 30 : 14, bottom = H - (spec.x?.label ? 46 : 28)
  const sx = (x: number) => left + ((x - p.xmin) / (p.xmax - p.xmin)) * (right - left)
  const sy = (y: number) => bottom - ((y - p.ymin) / (p.ymax - p.ymin)) * (bottom - top)
  const clip = `clip-${useMemo(() => Math.random().toString(36).slice(2), [])}`
  return (
    <Frame title={spec.title} legend={p.drawn}>
      <defs><clipPath id={clip}><rect x={left} y={top} width={right - left} height={bottom - top} /></clipPath></defs>
      <Axes xmin={p.xmin} xmax={p.xmax} ymin={p.ymin} ymax={p.ymax} spec={spec} left={left} top={top} right={right} bottom={bottom} />
      <g clipPath={`url(#${clip})`}>
        {p.drawn.map((d) => (
          <g key={d.name}>
            {spec.type === 'area' && d.segments.map((seg, i) => (
              <path key={`a${i}`} d={`M${sx(seg[0][0])},${sy(Math.max(p.ymin, 0))} ${seg.map((q) => `L${sx(q[0])},${sy(q[1])}`).join(' ')} L${sx(seg[seg.length - 1][0])},${sy(Math.max(p.ymin, 0))}Z`} fill={d.color} opacity="0.18" />
            ))}
            {d.line && d.segments.map((seg, i) => (
              <polyline key={i} points={seg.map((q) => `${sx(q[0]).toFixed(1)},${sy(q[1]).toFixed(1)}`).join(' ')} fill="none" stroke={d.color} strokeWidth="2.4" strokeLinejoin="round" strokeLinecap="round" strokeDasharray={d.dash ? '6 4' : undefined} />
            ))}
            {d.dots.map((q, i) => <circle key={i} cx={sx(q[0])} cy={sy(q[1])} r="4" fill={d.color} stroke="var(--surface)" strokeWidth="1"><title>{`${d.name}: (${fmt(q[0])}, ${fmt(q[1])})`}</title></circle>)}
          </g>
        ))}
      </g>
      {spec.marks?.map((m, i) => (
        <g key={i}>
          <circle cx={sx(m.x)} cy={sy(m.y)} r="5" fill="var(--surface)" stroke="var(--text)" strokeWidth="2" />
          {m.label && <text x={sx(m.x) + 8} y={sy(m.y) - 8} fontSize="12" fill="var(--text)" stroke="var(--surface)" strokeWidth="3" paintOrder="stroke">{m.label}</text>}
        </g>
      ))}
    </Frame>
  )
}

function Bars({ spec }: { spec: ChartSpec }) {
  const labels = spec.labels ?? []
  const series = spec.series ?? []
  const values = series.flatMap((s) => s.values ?? s.points?.map((p) => p[1]) ?? [])
  const ymax0 = Math.max(0, ...values), ymin0 = Math.min(0, ...values)
  const pad = (ymax0 - ymin0 || 1) * 0.08
  const ymin = spec.y?.min ?? (ymin0 < 0 ? ymin0 - pad : 0), ymax = spec.y?.max ?? ymax0 + pad
  const left = 56, right = W - 16, top = spec.title ? (series.length > 1 ? 50 : 34) : series.length > 1 ? 30 : 14, bottom = H - (spec.x?.label ? 50 : 34)
  const sy = (y: number) => bottom - ((y - ymin) / (ymax - ymin)) * (bottom - top)
  const group = (right - left) / Math.max(1, labels.length)
  const bar = (group * 0.7) / Math.max(1, series.length)
  const drawnLegend = series.map((s, i) => ({ name: s.name ?? `series ${i + 1}`, color: COLORS[i % COLORS.length] }))
  return (
    <Frame title={spec.title} legend={drawnLegend}>
      <Axes xmin={0} xmax={labels.length} ymin={ymin} ymax={ymax} spec={spec} left={left} top={top} right={right} bottom={bottom} xTicks={labels.map((_, i) => i + 0.5)} xLabels={labels.map((l) => (l.length > 12 ? `${l.slice(0, 11)}…` : l))} />
      {series.map((s, si) => (s.values ?? s.points?.map((p) => p[1]) ?? []).slice(0, labels.length).map((v, i) => {
        const x = left + group * i + group * 0.15 + bar * si
        return <rect key={`${si}-${i}`} x={x} y={Math.min(sy(v), sy(0))} width={bar - 2} height={Math.abs(sy(v) - sy(0))} rx="2" fill={COLORS[si % COLORS.length]}><title>{`${labels[i]}: ${fmt(v)}`}</title></rect>
      }))}
    </Frame>
  )
}

function Pie({ spec }: { spec: ChartSpec }) {
  const values = spec.values ?? []
  const total = values.reduce((a, b) => a + Math.max(0, b), 0) || 1
  const cx = 190, cy = 180, r = 120
  let angle = -Math.PI / 2
  return (
    <Frame title={spec.title}>
      {values.map((v, i) => {
        const frac = Math.max(0, v) / total
        const a0 = angle, a1 = angle + frac * 2 * Math.PI
        angle = a1
        const large = a1 - a0 > Math.PI ? 1 : 0
        const d = frac >= 0.9999 ? `M${cx - r},${cy} a${r},${r} 0 1,0 ${2 * r},0 a${r},${r} 0 1,0 ${-2 * r},0` : `M${cx},${cy} L${cx + r * Math.cos(a0)},${cy + r * Math.sin(a0)} A${r},${r} 0 ${large} 1 ${cx + r * Math.cos(a1)},${cy + r * Math.sin(a1)}Z`
        return <path key={i} d={d} fill={COLORS[i % COLORS.length]} stroke="var(--surface)" strokeWidth="2"><title>{`${spec.labels?.[i] ?? i + 1}: ${fmt(v)} (${Math.round(frac * 100)}%)`}</title></path>
      })}
      <g fontSize="13" fill="var(--text)">
        {values.map((v, i) => (
          <g key={i} transform={`translate(360,${70 + i * 24})`}>
            <rect width="14" height="14" rx="3" fill={COLORS[i % COLORS.length]} />
            <text x="22" y="12">{`${spec.labels?.[i] ?? i + 1} · ${Math.round((Math.max(0, v) / total) * 100)}%`}</text>
          </g>
        ))}
      </g>
    </Frame>
  )
}

export { prepare, W, H }
