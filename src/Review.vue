<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref, watch } from 'vue'
import { editor } from 'monaco-editor/esm/vs/editor/editor.api.js'
import 'monaco-editor/esm/vs/editor/edcore.main.js'
import 'monaco-editor/esm/vs/basic-languages/cpp/cpp.contribution.js'
import 'monaco-editor/esm/vs/basic-languages/rust/rust.contribution.js'
import 'monaco-editor/esm/vs/basic-languages/python/python.contribution.js'
import 'monaco-editor/esm/vs/basic-languages/typescript/typescript.contribution.js'
import 'monaco-editor/esm/vs/basic-languages/javascript/javascript.contribution.js'
import 'monaco-editor/esm/vs/basic-languages/csharp/csharp.contribution.js'
import 'monaco-editor/esm/vs/basic-languages/markdown/markdown.contribution.js'
import Worker from 'monaco-editor/esm/vs/editor/editor.worker.js?worker'
import { cpp, empty, type Summary, type Diff } from './types'
import { functions, length } from './functions'
;(self as any).MonacoEnvironment = { getWorker: () => new Worker() }
const props = defineProps<{
  diff: Diff
  path: string
  dark: boolean
  partial: boolean
  split: boolean
  ignore: boolean
}>()
const emit = defineEmits<{ summary: [value: Summary]; line: [n: number] }>()
const host = ref<HTMLDivElement>(),
  map = ref<HTMLCanvasElement>(),
  lens = ref<HTMLDivElement>()
let ed: editor.IStandaloneDiffEditor,
  before: editor.ITextModel,
  after: editor.ITextModel,
  observer: ResizeObserver
let changes: editor.ILineChange[] = [],
  stats = empty(),
  initial = true,
  lockedUntil = 0
function options() {
  return {
    renderSideBySide: props.split,
    diffWordWrap: props.split ? ('on' as const) : ('off' as const),
    ignoreTrimWhitespace: props.ignore,
    hideUnchangedRegions: {
      enabled: props.partial,
      contextLineCount: 3,
      minimumLineCount: 5,
      revealLineCount: 15,
    },
  }
}
function theme() {
  editor.setTheme(props.dark ? 'preview-dark' : 'preview-light')
}
function release() {
  stopDrag()
  ed.setModel(null)
  before?.dispose()
  after?.dispose()
}
function load() {
  release()
  initial = true
  changes = []
  stats = empty()
  emit('summary', stats)
  const ext = props.path.split('.').pop()!.toLowerCase()
  const language = cpp.test(props.path)
    ? 'cpp'
    : (
        {
          rs: 'rust',
          py: 'python',
          ts: 'typescript',
          js: 'javascript',
          cs: 'csharp',
          md: 'markdown',
        } as Record<string, string>
      )[ext] || 'plaintext'
  before = editor.createModel(props.diff.before.content, language)
  after = editor.createModel(props.diff.after.content, language)
  ed.setModel({ original: before, modified: after })
}
function jump(index: number) {
  if (!changes.length) return
  const i = (index + changes.length) % changes.length
  const c = changes[i]
  const pane = ed.getModifiedEditor()
  const n = Math.max(
    1,
    Math.min(
      after.getLineCount(),
      c.modifiedStartLineNumber + (c.modifiedEndLineNumber === 0 ? 1 : 0),
    ),
  )
  lockedUntil = performance.now() + 200
  pane.setPosition({ lineNumber: n, column: 1 })
  pane.revealLineInCenter(n, 1)
  stats = { ...stats, active: i }
  emit('summary', stats)
  updateLens()
}
defineExpose({
  jump,
  find: () => ed.getModifiedEditor().getAction('actions.find')?.run(),
})
function calculate() {
  if (!ed.getModel()) return
  changes = ed.getLineChanges() ?? []
  stats = {
    ...empty(),
    active: Math.max(0, Math.min(stats.active, changes.length - 1)),
  }
  stats.total = changes.length
  for (const c of changes) {
    stats.plus += length(c.modifiedStartLineNumber, c.modifiedEndLineNumber)
    stats.minus += length(c.originalStartLineNumber, c.originalEndLineNumber)
  }
  if (cpp.test(props.path)) stats.functions = functions(before, after, changes)
  emit('summary', stats)
  if (initial && changes.length) {
    jump(0)
    initial = false
  }
  draw()
}
function updateLens() {
  if (!lens.value || !ed?.getModel()) return
  const pane = ed.getModifiedEditor()
  const ranges = pane.getVisibleRanges()
  if (!ranges.length) return
  const a = ranges[0].startLineNumber,
    b = ranges[ranges.length - 1].endLineNumber
  const total = after.getLineCount()
  if (useScrollScale()) {
    lens.value.style.top =
      (pane.getScrollTop() / pane.getScrollHeight()) * 100 + '%'
    lens.value.style.height =
      (pane.getLayoutInfo().height / pane.getScrollHeight()) * 100 + '%'
  } else {
    lens.value.style.top = ((a - 1) / total) * 100 + '%'
    lens.value.style.height = ((b - a + 1) / total) * 100 + '%'
  }
  if (changes.length && performance.now() > lockedUntil && !props.partial) {
    const mid = (a + b) / 2
    const current = changes[stats.active]?.modifiedStartLineNumber ?? 0
    if (current < a || current > b) {
      let best = 0
      for (let i = 1; i < changes.length; i++) {
        if (
          Math.abs(changes[i].modifiedStartLineNumber - mid) <
          Math.abs(changes[best].modifiedStartLineNumber - mid)
        )
          best = i
      }
      if (stats.active !== best) {
        stats = { ...stats, active: best }
        emit('summary', stats)
      }
    }
  }
  emit('line', a)
}
function draw() {
  if (!map.value || !ed?.getModel()) return
  const canvas = map.value,
    w = (canvas.width = canvas.clientWidth * 2),
    h = (canvas.height = canvas.clientHeight * 2)
  if (!h) return
  const ctx = canvas.getContext('2d')!,
    total = after.getLineCount(),
    step = h / total
  ctx.fillStyle = props.dark ? '#515e72' : '#bdc7d8'
  for (let n = 1; n <= total; n += Math.max(1, Math.floor(total / h))) {
    const start = after.getLineFirstNonWhitespaceColumn(n)
    if (!start) continue
    ctx.fillRect(
      6 + Math.min(start * 1.5, w / 2),
      (n - 1) * step,
      Math.min((after.getLineMaxColumn(n) - start) * 1.6, w - 26),
      Math.min(4, Math.max(1, step * 0.6)),
    )
  }
  for (const c of changes) {
    const y = Math.min(
      h - 6,
      Math.max(0, (c.modifiedStartLineNumber - 1) * step),
    )
    const del = !!c.originalEndLineNumber,
      add = !!c.modifiedEndLineNumber
    if (del) {
      ctx.fillStyle = '#e55570'
      ctx.fillRect(w - 14, y, 14, Math.max(5, add ? step * 0.35 : step))
    }
    if (add) {
      ctx.fillStyle = '#13ae7b'
      ctx.fillRect(
        w - 14,
        y + (del ? 4 : 0),
        14,
        Math.max(
          6,
          step * length(c.modifiedStartLineNumber, c.modifiedEndLineNumber) -
            (del ? 4 : 0),
        ),
      )
    }
  }
  updateLens()
}
// Folded regions and deletion-only diffs have no continuous modified-line scale.
function useScrollScale() {
  return props.partial || after.getLineCount() === 1
}
function lineAt(fraction: number) {
  return Math.min(
    after.getLineCount(),
    Math.floor(fraction * after.getLineCount()) + 1,
  )
}
function seek(fraction: number) {
  const target = lineAt(fraction)
  const i = changes.findIndex(
    (c) =>
      Math.abs(c.modifiedStartLineNumber - target) <
      Math.max(2, after.getLineCount() * 0.012),
  )
  if (i >= 0) jump(i)
  else ed.getModifiedEditor().revealLineInCenter(target, 1)
}
let drag:
  { id: number; startY: number; offset: number; moved: boolean } | undefined
function fractionAt(y: number) {
  const rect = map.value!.getBoundingClientRect()
  return Math.max(0, Math.min(1, (y - rect.top) / Math.max(1, rect.height)))
}
function scrollAt(fraction: number) {
  const pane = ed.getModifiedEditor()
  return useScrollScale()
    ? fraction * pane.getScrollHeight()
    : pane.getTopForLineNumber(lineAt(fraction))
}
function startDrag(e: PointerEvent) {
  if (drag || e.button !== 0 || !e.isPrimary || !ed?.getModel()) return
  const bounds = lens.value!.getBoundingClientRect()
  const inside = e.clientY >= bounds.top && e.clientY <= bounds.bottom
  const pane = ed.getModifiedEditor()
  map.value!.setPointerCapture(e.pointerId)
  drag = {
    id: e.pointerId,
    startY: e.clientY,
    moved: false,
    // Preserve the grab point instead of centering the viewport on each move.
    offset: inside
      ? scrollAt(fractionAt(e.clientY)) - pane.getScrollTop()
      : pane.getLayoutInfo().height / 2,
  }
}
function moveDrag(e: PointerEvent) {
  if (!drag || e.pointerId !== drag.id) return
  if (!drag.moved && Math.abs(e.clientY - drag.startY) < 3) return
  drag.moved = true
  const fraction = fractionAt(e.clientY)
  const pane = ed.getModifiedEditor()
  const top =
    fraction <= 0
      ? 0
      : fraction >= 1
        ? pane.getScrollHeight()
        : scrollAt(fraction) - drag.offset
  pane.setScrollTop(top, 1)
}
function stopDrag(e?: PointerEvent) {
  if (!drag || (e && drag.id !== e.pointerId)) return
  const { id, moved } = drag
  drag = undefined
  if (map.value?.hasPointerCapture(id)) map.value.releasePointerCapture(id)
  if (!moved && e?.type === 'pointerup') seek(fractionAt(e.clientY))
}
onMounted(() => {
  for (const dark of [false, true]) {
    editor.defineTheme(dark ? 'preview-dark' : 'preview-light', {
      base: dark ? 'vs-dark' : 'vs',
      inherit: true,
      rules: [
        { token: 'keyword', foreground: dark ? 'C99CFF' : '8443B8' },
        { token: 'number', foreground: dark ? 'FAC48D' : 'A14B12' },
        { token: 'comment', foreground: dark ? '8EA2A4' : '608373' },
      ],
      colors: {
        'editor.background': dark ? '#15181F' : '#FFFFFF',
        'editor.foreground': dark ? '#D6E1F1' : '#2B3B56',
        'editorLineNumber.foreground': dark ? '#8997AE' : '#76839B',
        'diffEditor.insertedLineBackground': dark ? '#14362FAA' : '#DFF7EBCC',
        'diffEditor.removedLineBackground': dark ? '#492930AA' : '#FFE5EACC',
        'diffEditor.insertedTextBackground': '#17B78035',
        'diffEditor.removedTextBackground': '#EF527337',
      },
    })
  }
  ed = editor.createDiffEditor(host.value!, {
    ...options(),
    automaticLayout: true,
    readOnly: true,
    originalEditable: false,
    renderSideBySideInlineBreakpoint: 0,
    renderMarginRevertIcon: false,
    renderGutterMenu: false,
    renderOverviewRuler: false,
    minimap: { enabled: false },
    fontFamily:
      'Consolas, Menlo, "DejaVu Sans Mono", "PingFang SC", "Microsoft YaHei", monospace',
    fontSize: 14,
    lineHeight: 23,
    lineNumbersMinChars: 6,
    padding: { top: 10, bottom: 12 },
    scrollBeyondLastLine: false,
    renderLineHighlight: 'none',
    stickyScroll: { enabled: true },
    wordWrap: 'off',
    folding: true,
    links: false,
    contextmenu: false,
    maxComputationTime: 10000,
    unicodeHighlight: { ambiguousCharacters: false, nonBasicASCII: false },
  })
  theme()
  ed.onDidUpdateDiff(calculate)
  ed.getModifiedEditor().onDidScrollChange(updateLens)
  ed.getModifiedEditor().onDidLayoutChange(updateLens)
  observer = new ResizeObserver(draw)
  observer.observe(map.value!)
  load()
})
watch(() => props.diff, load)
watch(
  () => props.dark,
  () => {
    theme()
    draw()
  },
)
watch(
  () => [props.partial, props.split, props.ignore],
  () => {
    lockedUntil = performance.now() + 500
    ed.updateOptions(options())
    requestAnimationFrame(() => jump(stats.active))
  },
)
onBeforeUnmount(() => {
  observer.disconnect()
  release()
  ed.dispose()
})
</script>
<template>
  <div class="review">
    <div ref="host" class="monacoHost"></div>
    <div class="minimap">
      <canvas
        ref="map"
        title="拖动滚动代码，单击定位"
        @pointerdown.prevent="startDrag"
        @pointermove="moveDrag"
        @pointerup="stopDrag"
        @pointercancel="stopDrag"
        @lostpointercapture="stopDrag"
      ></canvas>
      <div ref="lens"></div>
    </div>
  </div>
</template>
