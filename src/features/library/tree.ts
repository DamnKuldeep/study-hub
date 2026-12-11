import type { FolderNode } from '../../core/types'

export interface TreeNode {
  node: FolderNode
  depth: number
  children: TreeNode[]
}

export function buildTree(nodes: FolderNode[]): TreeNode[] {
  const byParent = new Map<string | null, FolderNode[]>()
  for (const n of nodes) {
    const list = byParent.get(n.parent_id) ?? []
    list.push(n)
    byParent.set(n.parent_id, list)
  }
  const build = (parent: string | null, depth: number): TreeNode[] =>
    (byParent.get(parent) ?? []).map((node) => ({ node, depth, children: build(node.id, depth + 1) }))
  return build(null, 0)
}

/** Depth-first list of the tree. Pass `expanded` to hide children of collapsed folders. */
export function flatten(tree: TreeNode[], expanded?: Record<string, boolean>): TreeNode[] {
  const out: TreeNode[] = []
  const walk = (list: TreeNode[]) => {
    for (const t of list) {
      out.push(t)
      if (!expanded || expanded[t.node.id]) walk(t.children)
    }
  }
  walk(tree)
  return out
}

export function descendantIds(nodes: FolderNode[], id: string): Set<string> {
  const ids = new Set([id])
  let grew = true
  while (grew) {
    grew = false
    for (const n of nodes) {
      if (n.parent_id && ids.has(n.parent_id) && !ids.has(n.id)) {
        ids.add(n.id)
        grew = true
      }
    }
  }
  return ids
}

/** Folders from the top level down to `id`. */
export function pathTo(nodes: FolderNode[], id: string): FolderNode[] {
  const byId = new Map(nodes.map((n) => [n.id, n]))
  const path: FolderNode[] = []
  for (let cur = byId.get(id); cur; cur = cur.parent_id ? byId.get(cur.parent_id) : undefined) path.unshift(cur)
  return path
}
