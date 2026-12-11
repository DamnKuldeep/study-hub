// Draws Mermaid diagrams to SVG text. One at a time: Mermaid keeps global state while it renders.

let counter = 0
let queue: Promise<unknown> = Promise.resolve()

export function drawDiagram(code: string, dark: boolean): Promise<string> {
  const job = async () => {
    const mermaid = (await import('mermaid')).default
    mermaid.initialize({ startOnLoad: false, securityLevel: 'strict', theme: dark ? 'dark' : 'default', fontFamily: 'system-ui, "Segoe UI", Arial, sans-serif' })
    const id = `pg-mm-${++counter}`
    try {
      await mermaid.parse(code)
      return (await mermaid.render(id, code)).svg
    } catch (e) {
      document.getElementById(`d${id}`)?.remove()
      throw new Error(String((e as Error).message ?? e).split('\n').slice(0, 3).join('\n'))
    }
  }
  const run = queue.then(job, job)
  queue = run.catch(() => {})
  return run
}
