<script setup lang="ts">
import { ref, computed, nextTick, onMounted, onBeforeUnmount, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import {
  Check,
  ChevronDown,
  FolderOpen,
  FolderGit2,
  Star,
  Search,
  X,
  Plus,
} from 'lucide-vue-next'
import { filename } from './types'

type Entry = { root: string; pinned: boolean; missing?: boolean }
const props = defineProps<{
  current?: string
  disabled: boolean
  primaryKey: string
}>()
const emit = defineEmits<{ choose: [root: string]; pick: [] }>()
const container = ref<HTMLElement>()
const trigger = ref<HTMLButtonElement>()
const input = ref<HTMLInputElement>()
const shown = ref(false)
const loading = ref(false)
const editing = ref(false)
const term = ref('')
const message = ref('')
const entries = ref<Entry[]>([])
const normalize = (s: string) => s.replaceAll('\\', '/').toLowerCase()
const groups = computed(() => {
  const q = normalize(term.value.trim())
  return [true, false]
    .map((pinned) => ({
      label: pinned ? '已收藏' : '最近打开',
      rows: entries.value.filter(
        (r) => r.pinned === pinned && normalize(r.root).includes(q),
      ),
    }))
    .filter((g) => g.rows.length)
})

let request = 0
function close(focus = false) {
  shown.value = false
  request++
  if (focus) trigger.value?.focus()
}
async function toggle() {
  if (shown.value) return close()
  const id = ++request
  term.value = message.value = ''
  shown.value = loading.value = true
  nextTick(() => input.value?.focus())
  try {
    const rows = await invoke<Entry[]>('repositories', { action: 'list' })
    if (id === request) entries.value = rows
  } catch (e) {
    if (id === request) message.value = String(e)
  } finally {
    if (id === request) loading.value = false
  }
}
async function edit(entry: Entry, action: 'remove' | 'pin' | 'unpin') {
  if (editing.value) return
  editing.value = true
  message.value = ''
  try {
    await invoke('repositories', { action, root: entry.root })
    if (action === 'remove')
      entries.value = entries.value.filter((r) => r.root !== entry.root)
    else entry.pinned = action === 'pin'
    input.value?.focus()
  } catch (e) {
    message.value = String(e)
  } finally {
    editing.value = false
  }
}
function clearSearch() {
  term.value = ''
  input.value?.focus()
}
function pick() {
  close(true)
  emit('pick')
}
function choose(row: Entry) {
  if (row.missing) return
  close(true)
  if (row.root !== props.current) emit('choose', row.root)
}
function move(e: KeyboardEvent) {
  if (e.isComposing) return
  const rows = Array.from(
    container.value!.querySelectorAll<HTMLButtonElement>('.choose:enabled'),
  )
  if (e.key === 'Enter' && e.target === input.value) {
    rows[0]?.click()
    return
  }
  if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
  e.preventDefault()
  const index = rows.indexOf(e.target as HTMLButtonElement)
  const target = index + (e.key === 'ArrowDown' ? 1 : -1)
  if (index < 0 && e.key === 'ArrowUp') rows.at(-1)?.focus()
  else (rows[target] ?? input.value)?.focus()
}
function outside(e: Event) {
  if (shown.value && !container.value?.contains(e.target as Node)) close()
}
watch(
  () => props.disabled,
  (v) => {
    if (v) close()
  },
)
onMounted(() => {
  document.addEventListener('pointerdown', outside, true)
  document.addEventListener('focusin', outside)
})
onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', outside, true)
  document.removeEventListener('focusin', outside)
})
</script>

<template>
  <div ref="container" class="repoMenu" @keydown.esc.stop.prevent="close(true)">
    <button
      ref="trigger"
      class="repo"
      :title="current || '打开仓库'"
      :disabled="disabled"
      :aria-expanded="shown"
      aria-haspopup="dialog"
      @click="toggle"
    >
      <FolderOpen /><span class="name">{{
        current ? filename(current) || current : '打开仓库'
      }}</span
      ><ChevronDown />
    </button>
    <div
      v-if="shown"
      class="picker"
      role="dialog"
      aria-label="切换仓库"
      @keydown="move"
    >
      <label class="search"
        ><Search /><input
          ref="input"
          v-model="term"
          placeholder="搜索仓库名称或路径"
          aria-label="搜索仓库名称或路径" />
        <button v-if="term" title="清空搜索" @click="clearSearch">
          <X /></button
      ></label>
      <div class="choices">
        <p v-if="message" class="red">{{ message }}</p>
        <p v-if="loading">正在读取仓库列表…</p>
        <template v-else>
          <p v-if="!groups.length && !message">
            {{ term ? '没有匹配的仓库' : '打开本地仓库后，会在这里显示' }}
          </p>
          <section v-for="g in groups" :key="g.label">
            <div class="groupTitle">{{ g.label }} · {{ g.rows.length }}</div>
            <div
              v-for="r in g.rows"
              :key="r.root"
              class="entry"
              :class="{ current: current === r.root }"
            >
              <button
                class="choose"
                :title="r.root"
                :disabled="r.missing"
                :aria-current="current === r.root"
                @click="choose(r)"
              >
                <Check v-if="current === r.root" /><FolderGit2 v-else />
                <span class="details"
                  ><b>{{ filename(r.root) || r.root }}</b
                  ><span>{{ r.root }}</span></span
                >
                <span v-if="r.missing" class="missing">不可用</span>
              </button>
              <button
                class="icon"
                :title="r.pinned ? '取消收藏' : '收藏'"
                :aria-pressed="r.pinned"
                :disabled="editing"
                @click="edit(r, r.pinned ? 'unpin' : 'pin')"
              >
                <Star :fill="r.pinned ? 'currentColor' : 'none'" />
              </button>
              <button
                class="icon remove"
                title="从列表移除，保留本地文件"
                :disabled="editing"
                @click="edit(r, 'remove')"
              >
                <X />
              </button>
            </div>
          </section>
        </template>
      </div>
      <div class="bottom">
        <button @click="pick">
          <Plus />{{ current ? '打开其他仓库' : '打开本地仓库'
          }}<span class="end">{{ primaryKey }}O</span>
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.repoMenu {
  position: relative;
  min-width: 78px;
  max-width: 24vw;
}
@media (max-width: 1100px) {
  .repoMenu {
    max-width: 17vw;
  }
}
.repoMenu .repo {
  max-width: 100%;
  font-weight: 600;
}
.repo[aria-expanded='true'] {
  color: var(--accent);
  background: var(--sel);
}
.repo[aria-expanded='true'] svg:last-child {
  transform: rotate(180deg);
}
.picker {
  position: absolute;
  z-index: 1000;
  left: 0;
  top: calc(100% + 6px);
  width: min(382px, 65vw);
  max-height: calc(100vh - 78px);
  display: flex;
  flex-direction: column;
  background: var(--paper);
  border: 1px solid var(--line);
  border-radius: 12px;
  box-shadow:
    0 12px 34px var(--shadow),
    0 2px 8px var(--shadow);
  overflow: hidden;
}
.picker .search {
  margin: 12px 12px 6px;
  height: 34px;
}
.choices {
  overflow: auto;
  padding: 0 6px 7px;
}
.choices p {
  padding: 5px 9px;
  text-align: center;
}
.groupTitle {
  padding: 9px 10px 5px;
  color: var(--sub);
  font-size: 12px;
  font-weight: 600;
}
.entry {
  display: flex;
  align-items: center;
  padding-right: 6px;
  border-radius: 7px;
  gap: 1px;
}
.entry:hover,
.entry:focus-within {
  background: var(--pane);
}
.entry.current {
  color: var(--accent);
  background: var(--sel);
}
.entry .choose {
  min-width: 0;
  flex: 1;
  justify-content: flex-start;
  text-align: left;
  padding: 9px 10px;
  gap: 10px;
}
.entry .choose:hover {
  background: transparent;
}
.details {
  display: grid;
  min-width: 0;
  gap: 2px;
}
.details > * {
  overflow: hidden;
  text-overflow: ellipsis;
}
.details span,
.bottom span {
  font-size: 12px;
  color: var(--sub);
}
.missing {
  color: var(--orange);
  font-size: 12px;
}
.entry .icon {
  height: 27px;
  width: 27px;
}
.entry .icon[aria-pressed='true'] {
  color: var(--orange);
}
.entry .remove:hover {
  color: var(--red);
}
.bottom {
  border-top: 1px solid var(--line);
  padding: 6px;
}
.bottom button {
  width: 100%;
  color: var(--accent);
  font-weight: 600;
  padding: 9px 10px;
}
</style>
