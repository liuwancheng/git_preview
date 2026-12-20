import { parser } from '@lezer/cpp'
import type { editor } from 'monaco-editor/esm/vs/editor/editor.api.js'
import type { FnStat } from './types'
export const length = (a: number, b: number) => (b === 0 ? 0 : b - a + 1)

// Map changed ranges on both sides. Deleted functions exist only in the old tree.
function ranges(model: editor.ITextModel) {
  const text = model.getValue()
  const result: { name: string; start: number; end: number }[] = []
  if (text.length > 1_500_000) return result
  // Preserve UTF-16 offsets. Includes with trailing annotations can otherwise
  // consume subsequent declarations in the C++ grammar.
  const masked = text.replace(/^[ \t]*#[^\r\n]*/gm, (s) => ' '.repeat(s.length))
  parser.parse(masked).iterate({
    enter(n) {
      if (n.name !== 'FunctionDefinition') return
      const line = (pos: number) => model.getPositionAt(pos).lineNumber
      const body = n.node.getChild('CompoundStatement')
      if (!body) return
      const header = masked
        .slice(n.from, body.from)
        .replace(/\b(?:alignas|__declspec|noexcept)\s*\([^)]*\)/g, ' ')
      const name = header.match(/((?:[\w~]+::)*[\w~]+)\s*\(/)?.[1]
      if (name) result.push({ name, start: line(n.from), end: line(n.to) })
      return false
    },
  })
  return result
}
export function functions(
  original: editor.ITextModel,
  modified: editor.ITextModel,
  changes: editor.ILineChange[],
) {
  const result = new Map<string, FnStat>()
  for (const side of ['minus', 'plus'] as const) {
    const fns = ranges(side === 'plus' ? modified : original)
    let cursor = 0
    changes.forEach((c, index) => {
      const [a, b] =
        side === 'plus'
          ? [c.modifiedStartLineNumber, c.modifiedEndLineNumber]
          : [c.originalStartLineNumber, c.originalEndLineNumber]
      if (!b) return
      while (fns[cursor]?.end < a) cursor++
      for (let i = cursor; i < fns.length && fns[i].start <= b; i++) {
        const { name, start, end } = fns[i]
        const entry: FnStat = result.get(name) ?? {
          name,
          plus: 0,
          minus: 0,
          index,
          indices: [],
        }
        entry.indices.push(index)
        entry[side] += Math.min(b, end) - Math.max(a, start) + 1
        entry.index = Math.min(index, entry.index)
        result.set(name, entry)
      }
    })
  }
  return Array.from(result.values()).sort((a, b) => a.index - b.index)
}
