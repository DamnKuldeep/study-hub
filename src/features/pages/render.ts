// Turns one block of Markdown into safe HTML, with the extras pages have on top of ordinary Markdown:
// ==highlights==, callouts (> [!note]), clickable to-do boxes and links to other files in the library.
import { renderMarkdown } from '../../core/markdown'

const LABEL: Record<string, string> = { note: 'Note', info: 'Note', tip: 'Tip', hint: 'Tip', warning: 'Warning', caution: 'Warning', important: 'Remember', key: 'Remember' }

/** Apply `fn` only to text that is not inside code. */
function outsideCode(html: string, fn: (s: string) => string): string {
  return html.split(/(<pre[\s\S]*?<\/pre>|<code[\s\S]*?<\/code>)/).map((part, i) => (i % 2 ? part : fn(part))).join('')
}

export function renderBlock(text: string, forExport = false): string {
  let html = renderMarkdown(text)
  html = outsideCode(html, (s) => s.replace(/==([^=\n](?:[^=\n]*[^=\n])?)==/g, '<mark>$1</mark>'))
  html = html.replace(/<blockquote>\s*<p>\[!(\w+)\]\s*/g, (_m, t: string) => {
    const type = (LABEL[t.toLowerCase()] ? t.toLowerCase() : 'note')
    return `<blockquote class="callout callout-${type}"><p><span class="callout-label">${LABEL[type]}</span> `
  })
  let n = 0
  html = html.replace(/<input\b([^>]*)>/g, (_m, attrs: string) => {
    const checked = /\bchecked\b/.test(attrs)
    return forExport
      ? `<input type="checkbox" disabled${checked ? ' checked' : ''}>`
      : `<input type="checkbox" data-todo="${n++}" aria-label="Task done"${checked ? ' checked' : ''}>`
  })
  html = html.replace(/<a href="#item\/([\w-]+)"/g, forExport ? '<a data-gone="$1"' : '<a class="page-link" href="#item/$1"')
  return html
}

/** The same links as plain words, for files that leave the app. */
export function stripInternalLinks(md: string): string {
  return md.replace(/\[([^\]]+)\]\(#item\/[\w-]+\)/g, '$1')
}
