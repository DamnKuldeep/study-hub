// The built-in PDF fonts cover Western European text only. Anything else is written out in letters (Greek, arrows,
// maths signs) or becomes "?", so exported files never contain broken characters.

const GREEK: Record<string, string> = {
  α: 'alpha', β: 'beta', γ: 'gamma', δ: 'delta', ε: 'epsilon', ζ: 'zeta', η: 'eta', θ: 'theta', ι: 'iota', κ: 'kappa', λ: 'lambda', μ: 'mu', ν: 'nu', ξ: 'xi',
  π: 'pi', ρ: 'rho', σ: 'sigma', ς: 'sigma', τ: 'tau', υ: 'upsilon', φ: 'phi', χ: 'chi', ψ: 'psi', ω: 'omega',
  Γ: 'Gamma', Δ: 'Delta', Θ: 'Theta', Λ: 'Lambda', Ξ: 'Xi', Π: 'Pi', Σ: 'Sigma', Φ: 'Phi', Ψ: 'Psi', Ω: 'Omega',
}
const SYMBOLS: Record<string, string> = {
  '→': '->', '←': '<-', '⇒': '=>', '⇐': '<=', '↔': '<->', '≤': '<=', '≥': '>=', '≠': '!=', '≈': '~=', '∞': 'inf', '∑': 'sum', '∏': 'prod', '∂': 'd', '∇': 'nabla',
  '√': 'sqrt', '∈': ' in ', '−': '-', '✓': 'v', '✔': 'v', '✗': 'x', '✘': 'x', '∀': 'for all', '∃': 'exists', '∫': 'integral', '≡': '==', '∝': '~', '′': "'", '″': "''", ' ': ' ', ' ': ' ', '​': '',
}
const WIN1252_EXTRA = '€‚ƒ„…†‡ˆ‰Š‹ŒŽ‘’“”•–—˜™š›œžŸ'

export function pdfSafe(s: string): string {
  let out = ''
  for (const ch of s) {
    const c = ch.codePointAt(0) ?? 0
    if (c === 10 || c === 13 || c === 9) out += ch
    else if (c < 0x20) continue
    else if (c < 0x100 || WIN1252_EXTRA.includes(ch)) out += ch
    else if (GREEK[ch]) out += GREEK[ch]
    else if (SYMBOLS[ch] !== undefined) out += SYMBOLS[ch]
    else if (c >= 0x2080 && c <= 0x2089) out += String(c - 0x2080)
    else if (c >= 0x1d400) out += ''
    else out += '?'
  }
  return out
}
