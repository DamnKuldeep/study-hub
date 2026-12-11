// What the "/" menu offers, and the starting points for a new page.

export interface SlashCommand {
  id: string
  label: string
  hint: string
  /** Extra words that find it. */
  words: string
  /** The Markdown it puts in the block. `|` marks where the caret lands. */
  template: string
  /** Opens a picker instead of inserting text. */
  picker?: 'link'
  /** What you can type instead of using this menu. */
  syntax: string
}

export const SLASH: SlashCommand[] = [
  { id: 'text', label: 'Text', hint: 'Plain paragraph', words: 'paragraph plain p', template: '|', syntax: '' },
  { id: 'h1', label: 'Heading 1', hint: 'Big section title', words: 'title h1 #', template: '# |', syntax: '#' },
  { id: 'h2', label: 'Heading 2', hint: 'Medium heading', words: 'subtitle h2 ##', template: '## |', syntax: '##' },
  { id: 'h3', label: 'Heading 3', hint: 'Small heading', words: 'h3 ###', template: '### |', syntax: '###' },
  { id: 'bullet', label: 'Bulleted list', hint: 'A simple list', words: 'ul unordered list -', template: '- |', syntax: '-' },
  { id: 'number', label: 'Numbered list', hint: 'Steps in order', words: 'ol ordered list 1.', template: '1. |', syntax: '1.' },
  { id: 'todo', label: 'To-do list', hint: 'Tick things off', words: 'task checkbox check', template: '- [ ] |', syntax: '- [ ]' },
  { id: 'toggle', label: 'Toggle', hint: 'Fold away details', words: 'details collapse accordion', template: '<details>\n<summary>|</summary>\n\nHidden text\n\n</details>', syntax: '<details>' },
  { id: 'quote', label: 'Quote', hint: 'Set a passage apart', words: 'blockquote cite', template: '> |', syntax: '>' },
  { id: 'note', label: 'Callout: note', hint: 'Highlight something useful', words: 'callout info', template: '> [!note] |', syntax: '> [!note]' },
  { id: 'tip', label: 'Callout: tip', hint: 'A handy trick', words: 'callout hint', template: '> [!tip] |', syntax: '> [!tip]' },
  { id: 'warning', label: 'Callout: warning', hint: 'Something to watch out for', words: 'callout caution careful', template: '> [!warning] |', syntax: '> [!warning]' },
  { id: 'important', label: 'Callout: remember', hint: 'Must not forget', words: 'callout key important exam', template: '> [!important] |', syntax: '> [!important]' },
  { id: 'code', label: 'Code', hint: 'Code with a language', words: 'snippet fence pre', template: '```\n|\n```', syntax: '```' },
  { id: 'math', label: 'Equation', hint: 'A formula on its own line (LaTeX)', words: 'math latex katex formula', template: '$$\n|\n$$', syntax: '$$' },
  { id: 'diagram', label: 'Diagram', hint: 'Flowchart from text (Mermaid)', words: 'mermaid flowchart graph chart', template: '```mermaid\nflowchart LR\n  A[Start] --> B[|]\n```', syntax: '```mermaid' },
  { id: 'table', label: 'Table', hint: 'Rows and columns', words: 'grid rows columns', template: '| Column | Column |\n| --- | --- |\n| | |\n| | |', syntax: '| a | b |' },
  { id: 'divider', label: 'Divider', hint: 'A line between parts', words: 'hr rule line separator', template: '---', syntax: '---' },
  { id: 'link', label: 'Link to a file', hint: 'Jump to something in your library', words: 'mention page reference file backlink', template: '', picker: 'link', syntax: '[[' },
]

export function filterSlash(query: string): SlashCommand[] {
  const q = query.trim().toLowerCase()
  if (!q) return SLASH
  const score = (c: SlashCommand) => {
    const label = c.label.toLowerCase()
    if (label.startsWith(q)) return 0
    if (label.split(' ').some((w) => w.startsWith(q))) return 1
    if (c.id.startsWith(q) || c.words.split(' ').some((w) => w.startsWith(q))) return 2
    if (label.includes(q) || c.words.includes(q)) return 3
    return 9
  }
  return SLASH.map((c) => ({ c, s: score(c) })).filter((x) => x.s < 9).sort((a, b) => a.s - b.s).map((x) => x.c)
}

/** Shown at the top of a new page when "Add a syntax cheat sheet" is ticked, and in the New page dialog. */
export const SYNTAX_TIPS: { keys: string; does: string }[] = [
  { keys: '/', does: 'Open the block menu: headings, lists, to-do, toggle, callouts, code, equation, diagram, table' },
  { keys: '[[', does: 'Link to any file in your library' },
  { keys: '# ## ###', does: 'Headings (at the start of a line)' },
  { keys: '- · 1. · - [ ]', does: 'Bulleted, numbered and to-do lists; Enter continues the list' },
  { keys: '==text==', does: 'Highlight' },
  { keys: '**bold** *italic* `code`', does: 'Inline formatting (or select text for the toolbar)' },
  { keys: '> [!note]', does: 'Callout; also [!tip], [!warning], [!important]' },
  { keys: '$$', does: 'Equation in LaTeX, closed by another $$' },
  { keys: '```mermaid', does: 'Diagram from text, closed by ```' },
  { keys: 'Tab · Shift+Tab', does: 'Indent a list item or bring it back' },
  { keys: 'Ctrl+Shift+↑/↓', does: 'Move the current block up or down' },
]

/** The same hints, as a short callout that can be put on the page itself. */
export const SYNTAX_CALLOUT =
  '> [!tip] Quick syntax\n> `/` block menu · `[[` link a file · `==text==` highlight · `- [ ]` to-do · `> [!note]` callout · `$$` equation · `Ctrl+Shift+↑/↓` move a block\n\n'
