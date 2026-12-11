// A small, safe calculator for formulas the AI writes in charts: "x^2 + 3*y", "sin(x)/x", "2x". It reads the text
// itself and never hands it to the browser to run.

export type Vars = Record<string, number>
export type Fn = (v: Vars) => number

const FUNCS: Record<string, (...a: number[]) => number> = {
  sin: Math.sin, cos: Math.cos, tan: Math.tan, asin: Math.asin, acos: Math.acos, atan: Math.atan,
  sinh: Math.sinh, cosh: Math.cosh, tanh: Math.tanh, exp: Math.exp, ln: Math.log, log: Math.log10, log10: Math.log10, log2: Math.log2,
  sqrt: Math.sqrt, abs: Math.abs, sign: Math.sign, floor: Math.floor, ceil: Math.ceil, round: Math.round, min: Math.min, max: Math.max, pow: Math.pow,
  sigmoid: (x) => 1 / (1 + Math.exp(-x)), relu: (x) => Math.max(0, x),
}
const CONSTS: Record<string, number> = { pi: Math.PI, e: Math.E, tau: 2 * Math.PI }

type Tok = { t: 'num'; v: number } | { t: 'id'; v: string } | { t: 'op'; v: string }

function tokenize(src: string): Tok[] {
  const s = src
    .replace(/[×·⋅]/g, '*').replace(/÷/g, '/').replace(/[−–]/g, '-').replace(/π/g, 'pi').replace(/\*\*/g, '^')
    .replace(/²/g, '^2').replace(/³/g, '^3').replace(/\s+/g, ' ')
  const out: Tok[] = []
  let i = 0
  while (i < s.length) {
    const c = s[i]
    if (c === ' ') { i++; continue }
    const num = /^(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?/.exec(s.slice(i))
    if (num) { out.push({ t: 'num', v: parseFloat(num[0]) }); i += num[0].length; continue }
    const id = /^[A-Za-z_][A-Za-z0-9_]*/.exec(s.slice(i))
    if (id) { out.push({ t: 'id', v: id[0].toLowerCase() === id[0] ? id[0] : id[0] }); i += id[0].length; continue }
    if ('+-*/^(),'.includes(c)) { out.push({ t: 'op', v: c }); i++; continue }
    throw new Error(`Unexpected "${c}" in the formula`)
  }
  return out
}

/** Turn a formula into a function of the named variables. Throws a readable error for a formula it can't read. */
export function compile(src: string, vars: string[]): Fn {
  const toks = tokenize(src)
  if (toks.length === 0) throw new Error('The formula is empty')
  let p = 0
  const peek = () => toks[p]
  const isOp = (v: string) => peek()?.t === 'op' && (peek() as { v: string }).v === v

  const expr = (): Fn => {
    let left = term()
    while (isOp('+') || isOp('-')) {
      const op = (toks[p++] as { v: string }).v
      const a = left, b = term()
      left = op === '+' ? (v) => a(v) + b(v) : (v) => a(v) - b(v)
    }
    return left
  }
  const startsFactor = () => {
    const k = peek()
    return !!k && (k.t === 'num' || k.t === 'id' || (k.t === 'op' && k.v === '('))
  }
  const term = (): Fn => {
    let left = unary()
    for (;;) {
      if (isOp('*') || isOp('/')) {
        const op = (toks[p++] as { v: string }).v
        const a = left, b = unary()
        left = op === '*' ? (v) => a(v) * b(v) : (v) => a(v) / b(v)
      } else if (startsFactor()) {
        const a = left, b = unary() // 2x, 3(x+1), x y
        left = (v) => a(v) * b(v)
      } else return left
    }
  }
  const unary = (): Fn => {
    if (isOp('-')) { p++; const a = unary(); return (v) => -a(v) }
    if (isOp('+')) { p++; return unary() }
    return power()
  }
  const power = (): Fn => {
    const base = atom()
    if (isOp('^')) { p++; const e = unary(); return (v) => Math.pow(base(v), e(v)) }
    return base
  }
  const atom = (): Fn => {
    const k = toks[p++]
    if (!k) throw new Error('The formula ends too soon')
    if (k.t === 'num') { const n = k.v; return () => n }
    if (k.t === 'op' && k.v === '(') {
      const inner = expr()
      if (!isOp(')')) throw new Error('A bracket is not closed')
      p++
      return inner
    }
    if (k.t === 'id') {
      const name = k.v
      const lower = name.toLowerCase()
      if (isOp('(') && FUNCS[lower]) {
        p++
        const args: Fn[] = []
        if (!isOp(')')) {
          args.push(expr())
          while (isOp(',')) { p++; args.push(expr()) }
        }
        if (!isOp(')')) throw new Error('A bracket is not closed')
        p++
        const f = FUNCS[lower]
        return (v) => f(...args.map((a) => a(v)))
      }
      if (vars.includes(name)) return (v) => v[name]
      if (name in CONSTS || lower in CONSTS) { const c = CONSTS[lower]; return () => c }
      throw new Error(`"${name}" is not a variable here (use ${vars.join(', ')})`)
    }
    throw new Error(`Unexpected "${(k as { v: string }).v}"`)
  }

  const f = expr()
  if (p < toks.length) throw new Error(`Unexpected "${(toks[p] as { v: string | number }).v}"`)
  return f
}

/** Slope of a function of one variable at a point, by central difference. */
export function slope(f: (x: number) => number, x: number): number {
  const h = 1e-5 * (1 + Math.abs(x))
  return (f(x + h) - f(x - h)) / (2 * h)
}

/** Gradient of a function of x and y at a point. */
export function gradient(f: (x: number, y: number) => number, x: number, y: number): [number, number] {
  const hx = 1e-5 * (1 + Math.abs(x)), hy = 1e-5 * (1 + Math.abs(y))
  return [(f(x + hx, y) - f(x - hx, y)) / (2 * hx), (f(x, y + hy) - f(x, y - hy)) / (2 * hy)]
}
