<script setup lang="ts">
import {
  ref,
  computed,
  watch,
  onMounted,
  onBeforeUnmount,
  defineAsyncComponent,
} from 'vue'
import { invoke } from '@tauri-apps/api/core'
import {
  GitBranch,
  FolderOpen,
  Sun,
  Moon,
  RefreshCw,
  History,
  Files,
  Search,
  Braces,
  ChevronDown,
  ArrowUp,
  ArrowDown,
  CircleCheck,
  GitFork,
  CircleHelp,
  CircleAlert,
  ChevronRight,
  Maximize2,
  Minimize2,
  Columns2,
  Rows2,
  LockKeyhole,
  GitCompare,
  FileText,
  Check,
  ArrowLeft,
  FolderGit2,
  FileDiff,
  X,
  TextCursorInput,
} from 'lucide-vue-next'
import {
  cpp,
  key,
  filename,
  directory,
  empty,
  type Snapshot,
  type Branch,
  type Commit,
  type Change,
  type Diff,
  type Area,
} from './types'
import logo from '../docs/design/logo.svg'
import RepoMenu from './RepoMenu.vue'
const mac = /Mac/i.test(navigator.platform)
const primaryKey = mac ? '⌘' : 'Ctrl+'
const Review = defineAsyncComponent(() => import('./Review.vue'))
const repo = ref<Snapshot>(),
  busy = ref(false),
  syncing = ref(false),
  syncStatus = ref(''),
  syncWarning = ref(''),
  error = ref(''),
  problem = ref(''),
  loading = ref(false)
const checked = ref<{ tips: Record<string, string>; time: string }>()
const checkFailed = ref(false)
const syncBadge = computed(() => {
  const r = repo.value
  if (!r) return
  const unknown = (label: string) => ({
    label,
    icon: CircleHelp,
    tone: 'neutral',
    note: '',
  })
  if (syncing.value) return { ...unknown('正在检查远端'), icon: RefreshCw }
  if (checkFailed.value)
    return {
      ...unknown('检查失败，点击重试'),
      icon: CircleAlert,
      tone: 'warning',
    }
  if (!r.head) return unknown('尚无提交')
  if (!r.upstream) return unknown('未设置上游')
  if (!r.upstream_id) return unknown('上游分支不可用')
  if (!r.upstream_ref.startsWith('refs/remotes/'))
    return unknown('上游是本地分支')
  const verified = checked.value?.tips[r.upstream_ref] === r.upstream_id
  const note = verified ? checked.value!.time : '缓存'
  if (r.head === r.upstream_id) {
    if (!verified)
      return unknown(checked.value ? '远端未确认' : '与缓存一致，点击检查')
    return { label: '已与远端同步', icon: CircleCheck, tone: 'ok', note }
  }
  if (r.ahead && r.behind)
    return {
      label: `已分叉 ↑${r.ahead} ↓${r.behind}`,
      icon: GitFork,
      tone: 'warning',
      note,
    }
  if (r.behind)
    return {
      label: `落后远端 ${r.behind} 个提交`,
      icon: ArrowDown,
      tone: 'warning',
      note,
    }
  if (r.ahead)
    return {
      label: `领先远端 ${r.ahead} 个提交`,
      icon: ArrowUp,
      tone: 'ahead',
      note,
    }
  return unknown('待重新检查')
})
const tab = ref<'work' | 'branch' | 'history'>('work'),
  list = ref<Branch[]>([]),
  commits = ref<Commit[]>([]),
  commit = ref<Commit>(),
  revFiles = ref<Change[]>([])
const branch = ref<Branch>(),
  upstream = ref<Branch>(),
  branchQuery = ref(''),
  more = ref(false),
  query = ref(''),
  filter = ref('全部'),
  selected = ref<Change>(),
  diff = ref<Diff>()
const summary = ref(empty()),
  line = ref(1),
  review = ref<{ jump: (i: number) => void; find: () => void }>()
const focused = ref(false),
  partial = ref(false),
  split = ref(localStorage.layout === 'split'),
  ignore = ref(false)
const dark = ref(
  localStorage.mode
    ? localStorage.mode === 'dark'
    : matchMedia('(prefers-color-scheme: dark)').matches,
)
watch(dark, (v) => (localStorage.mode = v ? 'dark' : 'light'))
const areas: Record<Area, string> = {
  conflict: '冲突',
  work: '未暂存',
  new: '未跟踪',
  index: '已暂存',
  commit: '提交变更',
}
const bases: Record<Area, string> = {
  conflict: 'HEAD → 工作区',
  work: '暂存区 → 工作区',
  new: '新增文件',
  index: 'HEAD → 暂存区',
  commit: '父提交 → 本次提交',
}
const labels: Record<string, string> = {
  M: '修改',
  A: '新增',
  D: '删除',
  '?': '未跟踪',
  R: '重命名',
  U: '冲突',
  T: '类型变更',
  C: '复制',
}
const files = computed(() =>
  tab.value === 'work' ? (repo.value?.files ?? []) : revFiles.value,
)
const visible = computed(() =>
  files.value.filter(
    (f) =>
      (filter.value === '全部' ||
        (filter.value === '.cpp'
          ? /\.(cpp|cc|cxx)$/i
          : /\.(h|hpp|hh|hxx|inl)$/i
        ).test(f.path)) &&
      f.path.toLowerCase().includes(query.value.toLowerCase()),
  ),
)
const collapsed = ref<Partial<Record<Area, boolean>>>({})
const groups = computed(() =>
  (Object.keys(areas) as Area[])
    .map((area) => ({
      area,
      label: areas[area],
      items: visible.value.filter((f) => f.area === area),
    }))
    .filter((g) => g.items.length),
)
const expandedFiles = computed(() =>
  groups.value.flatMap((g) => (collapsed.value[g.area] ? [] : g.items)),
)
const branches = computed(() =>
  [false, true].map((remote) => ({
    label: remote ? '远程分支' : '本地分支',
    rows: list.value.filter(
      (b) =>
        b.remote === remote &&
        b.name.toLowerCase().includes(branchQuery.value.toLowerCase()),
    ),
  })),
)
const source = computed(() =>
  selected.value?.status === 'D' ? diff.value?.before : diff.value?.after,
)
let ticket = 0,
  nav = 0,
  timer = 0,
  pending = false
function clear() {
  ticket++
  selected.value = undefined
  diff.value = undefined
  summary.value = empty()
  problem.value = ''
  loading.value = false
}
function reset() {
  filter.value = '全部'
  query.value = ''
  focused.value = false
  clear()
}
async function select(f: Change, refresh = false) {
  const t = ++ticket
  selected.value = f
  if (!refresh) {
    diff.value = undefined
    summary.value = empty()
    loading.value = true
    line.value = 1
  }
  problem.value = ''
  try {
    const d = await invoke<Diff>('contents', {
      file: f,
      id: commit.value?.id ?? '',
    })
    if (
      t === ticket &&
      (diff.value?.before.content !== d.before.content ||
        diff.value?.after.content !== d.after.content ||
        diff.value?.after.encoding !== d.after.encoding ||
        String(diff.value?.counts) !== String(d.counts))
    )
      diff.value = d
  } catch (e) {
    if (t === ticket) {
      problem.value = String(e)
      diff.value = undefined
    }
  } finally {
    if (t === ticket) loading.value = false
  }
}
function ensure(force = false) {
  const prev = selected.value
  const found = visible.value.find((f) => prev && key(f) === key(prev))
  if (!found) {
    if (visible.value.length) select(expandedFiles.value[0] ?? visible.value[0])
    else clear()
  } else if (
    force ||
    found.stamp !== prev?.stamp ||
    found.status !== prev?.status
  )
    select(found, true)
}
watch([query, filter], () => {
  if (!busy.value && tab.value !== 'branch') ensure()
})
const cacheWarning = ref('')
const view = computed(() => ({
  tab: tab.value,
  branch: branch.value?.name ?? '',
  remote: branch.value?.remote ?? false,
  commit: commit.value?.id ?? '',
  offset: Math.max(
    0,
    commits.value.findIndex((c) => c.id === commit.value?.id),
  ),
  file: selected.value ? key(selected.value) : '',
  filter: filter.value,
  split: split.value,
  partial: partial.value,
  ignore: ignore.value,
}))
type View = typeof view.value
let writes = Promise.resolve()
watch([view, busy], ([state, opening]) => {
  const root = repo.value?.root
  if (!root || opening || (state.tab === 'history' && !state.commit)) return
  writes = writes
    .then(() =>
      invoke<void>('repositories', { action: 'save', root, view: state }),
    )
    .catch((e) => {
      cacheWarning.value = String(e)
    })
})
function restoreFile(saved?: View) {
  if (saved && ['.cpp', '.h'].includes(saved.filter))
    filter.value = saved.filter
  if (!visible.value.length) filter.value = '全部'
  const found = saved && visible.value.find((f) => key(f) === saved.file)
  if (found) void select(found)
  else ensure()
}
async function open(pick: boolean, recentRoot?: string) {
  if (busy.value || syncing.value) return
  busy.value = true
  error.value = ''
  try {
    await writes
    const r = await invoke<
      (Snapshot & { view?: View; cache_warning?: string }) | null
    >('open_repo', { pick, recentRoot })
    if (r) {
      const saved = r.view
      cacheWarning.value = r.cache_warning ?? ''
      collapsed.value = {}
      list.value = []
      repo.value = r
      syncStatus.value = syncWarning.value = ''
      checked.value = undefined
      checkFailed.value = false
      split.value = saved?.split ?? localStorage.layout === 'split'
      partial.value = saved?.partial ?? false
      ignore.value = saved?.ignore ?? false
      await navigate(
        saved?.tab === 'history' || saved?.tab === 'branch'
          ? saved.tab
          : 'work',
        undefined,
        saved,
      )
      requestAnimationFrame(() => {
        document
          .querySelectorAll('.fileRow.active,.commit.active')
          .forEach((el) => el.scrollIntoView({ block: 'nearest' }))
      })
    }
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}
// Polling and focus events only read local state.
async function refreshLocal(force = false) {
  if (!repo.value || busy.value || pending || syncing.value) return
  const version = nav
  pending = true
  try {
    const r = await invoke<Snapshot>('snapshot')
    if (version !== nav || busy.value || syncing.value) return
    const changed = r.head !== repo.value.head || r.branch !== repo.value.branch
    const tipsChanged =
      changed ||
      r.upstream_id !== repo.value.upstream_id ||
      r.upstream !== repo.value.upstream
    repo.value = r
    error.value = ''
    if (tab.value === 'work') ensure(force || changed)
    else if (
      tab.value === 'history' &&
      tipsChanged &&
      (!branch.value || branch.value.current)
    )
      await navigate('history', branch.value)
  } catch (e) {
    if (version === nav) error.value = String(e)
  } finally {
    pending = false
  }
}
async function refreshRemote() {
  if (!repo.value || busy.value || syncing.value) return
  syncing.value = true
  checked.value = undefined
  checkFailed.value = false
  syncWarning.value = syncStatus.value = error.value = ''
  try {
    try {
      const tips = await invoke<Record<string, string> | null>('fetch_remotes')
      if (tips) {
        const time = new Date().toLocaleTimeString('zh-CN', { hour12: false })
        checked.value = { tips, time }
        syncStatus.value = '上次检查远端 · ' + time
      } else syncStatus.value = '未配置远端，已刷新本地'
    } catch (e) {
      checkFailed.value = true
      syncWarning.value = String(e) + '。当前显示本机已有记录。'
    }
    repo.value = await invoke<Snapshot>('snapshot')
    if (tab.value === 'work') ensure(true)
    else await navigate(tab.value, branch.value)
  } catch (e) {
    checkFailed.value = true
    error.value = String(e)
  } finally {
    syncing.value = false
  }
}
async function navigate(to: typeof tab.value, b?: Branch, saved?: View) {
  const version = ++nav
  tab.value = to
  reset()
  branch.value = b
  upstream.value = undefined
  commit.value = undefined
  revFiles.value = []
  commits.value = []
  more.value = false
  fetching.value = false
  error.value = ''
  branchQuery.value = ''
  try {
    if (to === 'work') {
      restoreFile(saved)
      void refreshLocal(true)
    }
    if (to === 'branch') {
      const rows = await invoke<Branch[]>('branches')
      if (version === nav) list.value = rows
    }
    if (to === 'history') {
      fetching.value = true
      const refs = await invoke<Branch[]>('branches')
      if (version !== nav) return
      // A branch may have moved since the user opened it. Resolve it once
      // per refresh and keep both IDs fixed across paginated requests.
      const target =
        b ??
        (saved?.branch
          ? { name: saved.branch, remote: saved.remote }
          : undefined)
      const match =
        target &&
        refs.find(
          (row) => row.name === target.name && row.remote === target.remote,
        )
      if (b && !match) throw new Error('该分支已不存在，请重新选择分支')
      branch.value = match
      const active = match ?? refs.find((row) => row.current)
      historyHead.value = active?.id ?? repo.value!.head
      upstream.value = active?.upstream
        ? refs.find((row) => row.name === active.upstream && row.remote)
        : undefined
      await loadMore(true, saved)
    }
  } catch (e) {
    if (nav === version) {
      fetching.value = false
      error.value = String(e)
    }
  }
}
const historyHead = ref('')
const historyVerified = computed(() => {
  const tip = branch.value?.remote ? branch.value : upstream.value
  return (
    !!tip &&
    !checkFailed.value &&
    checked.value?.tips['refs/remotes/' + tip.name] === tip.id
  )
})
const fetching = ref(false)
async function loadMore(first = false, saved?: View) {
  const version = nav
  fetching.value = true
  try {
    do {
      const rows = await invoke<Commit[]>('history', {
        id: historyHead.value,
        upstream: upstream.value?.id ?? '',
        offset: commits.value.length,
      })
      if (version !== nav) return
      commits.value.push(...rows)
      more.value = rows.length === 80
    } while (
      saved?.commit &&
      more.value &&
      commits.value.length <= saved.offset &&
      !commits.value.some((c) => c.id === saved.commit)
    )
    if (first && commits.value.length) {
      const target = commits.value.find((c) => c.id === saved?.commit)
      await showCommit(target ?? commits.value[0], target ? saved : undefined)
    }
  } catch (e) {
    if (nav === version) error.value = String(e)
  } finally {
    if (version === nav) fetching.value = false
  }
}
async function showCommit(c: Commit, saved?: View) {
  const version = nav
  reset()
  commit.value = c
  revFiles.value = []
  try {
    const rows = await invoke<Change[]>('revision', { id: c.id })
    if (version === nav && commit.value?.id === c.id) {
      revFiles.value = rows
      restoreFile(saved)
    }
  } catch (e) {
    if (version === nav && commit.value?.id === c.id) error.value = String(e)
  }
}
function jump(step: number) {
  review.value?.jump(summary.value.active + step)
}
function diffKeys(e: KeyboardEvent) {
  if (e.key === 'F7' && !e.ctrlKey && !e.altKey && diff.value) {
    e.preventDefault()
    e.stopPropagation()
    jump(e.shiftKey ? -1 : 1)
  }
}
function keys(e: KeyboardEvent) {
  const primary = mac ? e.metaKey : e.ctrlKey
  if (e.key === 'Escape') focused.value = false
  if (primary && e.key.toLowerCase() === 'o') {
    e.preventDefault()
    open(true)
  }
  if (
    primary &&
    e.key.toLowerCase() === 'f' &&
    diff.value &&
    !(e.target instanceof HTMLInputElement)
  ) {
    e.preventDefault()
    review.value?.find()
  }
  if (e.key === 'F5' || (mac && e.metaKey && e.key.toLowerCase() === 'r')) {
    e.preventDefault()
    if (!e.repeat) void refreshRemote()
  }
}
function move(e: KeyboardEvent, current: Change) {
  if (!['ArrowUp', 'ArrowDown'].includes(e.key)) return
  e.preventDefault()
  const i = expandedFiles.value.findIndex((f) => key(f) === key(current))
  const f = expandedFiles.value[i + (e.key === 'ArrowDown' ? 1 : -1)]
  if (f) {
    select(f)
    requestAnimationFrame(() =>
      document.querySelector<HTMLElement>('.fileRow.active')?.focus(),
    )
  }
}
const onfocus = () => {
  refreshLocal(true)
}
onMounted(() => {
  open(false)
  timer = window.setInterval(() => {
    if (!document.hidden) refreshLocal()
  }, 5000)
  window.addEventListener('focus', onfocus)
  window.addEventListener('keydown', keys)
  window.addEventListener('keydown', diffKeys, true)
})
onBeforeUnmount(() => {
  clearInterval(timer)
  window.removeEventListener('focus', onfocus)
  window.removeEventListener('keydown', keys)
  window.removeEventListener('keydown', diffKeys, true)
})
</script>
<template>
  <div class="shell" :class="{ dark }">
    <header>
      <img :src="logo" width="30" alt="" /><strong>Git Preview</strong><i />
      <RepoMenu
        :current="repo?.root"
        :disabled="busy || syncing"
        :primary-key="primaryKey"
        @pick="open(true)"
        @choose="open(false, $event)"
      />
      <template v-if="repo">
        <button
          class="accent branch"
          :disabled="busy"
          @click="navigate('branch')"
          :title="repo.upstream || repo.branch"
        >
          <GitBranch /><span>{{ repo.branch }}</span>
        </button>
        <button
          v-if="syncBadge"
          class="syncBadge"
          :class="syncBadge.tone"
          :disabled="busy || syncing"
          @click="refreshRemote"
          :title="
            [
              repo.branch + ' ' + repo.head.slice(0, 8),
              repo.upstream &&
                repo.upstream + ' ' + repo.upstream_id.slice(0, 8),
              syncStatus,
              '只比较提交，不含未提交的修改。点击检查远端。',
            ]
              .filter(Boolean)
              .join(' · ')
          "
        >
          <component :is="syncBadge.icon" />
          <span>{{ syncBadge.label }}</span>
          <span class="checkTime" v-if="syncBadge.note">{{
            syncBadge.note
          }}</span>
        </button>
        <nav class="seg" :inert="busy">
          <button :class="{ on: tab === 'work' }" @click="navigate('work')">
            <Files />变更</button
          ><button
            :class="{ on: tab === 'branch' }"
            @click="navigate('branch')"
          >
            <GitBranch />分支</button
          ><button
            :class="{ on: tab === 'history' }"
            @click="navigate('history')"
          >
            <History />历史
          </button>
        </nav>
        <button
          class="icon refresh"
          :disabled="syncing || busy"
          :aria-busy="syncing"
          aria-label="获取远端提交并刷新"
          :title="'获取远端提交并刷新，不合并代码 ' + (mac ? '⌘R' : 'F5')"
          @click="refreshRemote"
        >
          <RefreshCw />
        </button>
      </template>
      <button
        class="icon"
        :style="!repo ? { marginLeft: 'auto' } : {}"
        title="切换明暗主题"
        @click="dark = !dark"
      >
        <Sun v-if="dark" /><Moon v-else />
      </button>
    </header>
    <div v-if="cacheWarning" class="alert" role="alert">
      {{ cacheWarning }}<button @click="cacheWarning = ''"><X /></button>
    </div>
    <div v-if="error" class="alert">
      {{ error }}<button @click="error = ''"><X /></button>
    </div>
    <div v-if="syncWarning" class="alert" role="alert">
      {{ syncWarning }}<button @click="syncWarning = ''"><X /></button>
    </div>
    <main v-if="!repo" class="center welcome">
      <img :src="logo" width="66" alt="" />
      <h1>Git Preview</h1>
      <p>查看本地变更、分支和提交记录</p>
      <button class="primary" @click="open(true)" :disabled="busy">
        <FolderOpen />{{ busy ? '正在打开…' : '打开本地仓库' }}</button
      ><small>{{ primaryKey }}O　选择 Git 工作目录</small>
    </main>
    <main v-else-if="tab === 'branch'" class="branches" :inert="busy">
      <div class="branchInner">
        <div class="heading">
          <h2>分支</h2>
          <small>点击分支查看提交记录，当前工作区保持不变</small
          ><label class="search"
            ><Search /><input v-model="branchQuery" placeholder="搜索分支"
          /></label>
        </div>
        <section v-for="g in branches" :key="g.label">
          <h4>{{ g.label }}　{{ g.rows.length }}</h4>
          <button
            v-for="b in g.rows"
            :key="b.name"
            @click="navigate('history', b)"
          >
            <GitBranch /><b>{{ b.name }}</b
            ><Check v-if="b.current" class="green" /><span>{{ b.subject }}</span
            ><code>{{ b.id.slice(0, 8) }}</code
            ><small>{{ b.date }}</small
            ><ChevronRight />
          </button>
        </section>
      </div>
    </main>
    <main v-else class="workspace" :inert="busy">
      <aside v-if="tab === 'history' && !focused" class="history">
        <button class="heading" @click="navigate('branch')">
          <ArrowLeft /><span>{{ branch?.name || repo.branch }}</span>
        </button>
        <div v-if="upstream" class="tracking" :title="upstream.name">
          含远端 {{ upstream.name }}
        </div>
        <div class="overflow" :key="commits[0]?.id">
          <button
            v-for="c in commits"
            :key="c.id"
            class="commit"
            :class="{ active: commit?.id === c.id }"
            @click="showCommit(c)"
            :title="c.subject + ' · ' + c.id"
          >
            <b>{{ c.subject }}</b><small
              >{{ c.author }} · {{ c.date.slice(0, 10) }}</small
            ><span class="commitInfo"
              ><code>{{ c.id.slice(0, 8) }}</code>
              <small
                v-if="upstream && c.id === historyHead && c.id === upstream.id"
                :class="historyVerified ? 'sameTip' : 'cachedTip'"
                >{{
                  historyVerified ? '本地与远端同步' : '本地与缓存一致'
                }}</small
              >
              <small
                v-else-if="c.id === historyHead && !branch?.remote"
                class="outgoing"
                >{{ c.id === repo.head ? '当前 HEAD' : '本地分支' }}</small
              >
              <small
                v-else-if="
                  c.id === upstream?.id ||
                  (branch?.remote && c.id === historyHead)
                "
                class="incoming"
                >{{ historyVerified ? '远端最新' : '远端缓存' }}</small
              >
              <small v-else-if="c.side === 'remote'" class="incoming"
                >↓ 远端独有</small
              >
              <small v-else-if="c.side === 'local'" class="outgoing"
                >↑ 本地独有</small
              >
            </span></button
          ><button v-if="more" :disabled="fetching" @click="loadMore()">
            加载更多
          </button>
          <p v-if="!commits.length">
            {{ fetching ? '正在读取历史…' : '暂无提交' }}
          </p>
        </div>
      </aside>
      <aside v-show="!focused" class="sidebar">
        <div class="heading">
          {{ tab === 'work' ? '文件变更' : '提交变更'
          }}<em>{{ files.length }}</em
          ><Files class="end" />
        </div>
        <div class="seg">
          <button
            v-for="s in ['全部', '.cpp', '.h']"
            :key="s"
            :class="{ on: filter === s }"
            @click="filter = s"
          >
            {{ s }}
          </button>
        </div>
        <label class="search"
          ><Search /><input
            v-model="query"
            placeholder="按文件名或路径筛选" /><button
            v-if="query"
            @click="query = ''"
          >
            <X /></button
        ></label>
        <div class="overflow filelist">
          <section v-for="g in groups" :key="g.area">
            <h4>
              <button
                class="groupToggle"
                :aria-expanded="!collapsed[g.area]"
                :aria-controls="'files-' + g.area"
                @click="collapsed[g.area] = !collapsed[g.area]"
                @keydown.left.prevent="collapsed[g.area] = true"
                @keydown.right.prevent="collapsed[g.area] = false"
              >
                <ChevronRight v-if="collapsed[g.area]" /><ChevronDown v-else />
                {{ g.label }}　{{ g.items.length }}
              </button>
            </h4>
            <div :id="'files-' + g.area" v-show="!collapsed[g.area]">
              <button
                v-for="f in g.items"
                :key="key(f)"
                :title="
                  (f.old !== f.path ? f.old + ' → ' : '') +
                  f.path +
                  ' · ' +
                  labels[f.status]
                "
                @click="select(f)"
                @keydown="move($event, f)"
                @dblclick="focused = true"
                class="fileRow"
                :class="{ active: selected && key(f) === key(selected) }"
              >
                <span
                  v-if="cpp.test(f.path)"
                  class="hex"
                  :class="{ purple: /\.h/i.test(f.path) }"
                  >{{ /\.h/i.test(f.path) ? 'h' : 'C++' }}</span><FileText
                  v-else
                />
                <span class="name" dir="auto">{{ filename(f.path) }}</span><code
                  class="end"
                  :data-code="f.status"
                  >{{ f.status }}</code
                >
              </button>
            </div>
          </section>
          <p v-if="!visible.length">没有匹配文件</p>
        </div>
        <div v-if="summary.functions.length" class="fnBox">
          <div class="heading">
            <Braces />改动函数<em>{{ summary.functions.length }}</em>
          </div>
          <div class="overflow">
            <button
              v-for="fn in summary.functions"
              :key="fn.name"
              :title="fn.name"
              :class="{ active: fn.indices.includes(summary.active) }"
              @click="review?.jump(fn.index)"
            >
              <i>ƒ</i><span class="name">{{ fn.name.split('::').pop() }}()</span
              ><code class="end green">+{{ fn.plus }}</code
              ><code class="red">−{{ fn.minus }}</code>
            </button>
          </div>
        </div>
      </aside>
      <article v-if="selected">
        <div class="bar path">
          <FileDiff /><span class="dir" :title="selected.path">{{
            directory(selected.path)
          }}</span
          ><span v-if="directory(selected.path)">/</span
          ><b :title="selected.path">{{ filename(selected.path) }}</b>
          <code class="green" title="Git 新增行数"
            >+{{ diff?.counts?.[0] ?? summary.plus }}</code
          ><code class="red" title="Git 删除行数"
            >−{{ diff?.counts?.[1] ?? summary.minus }}</code
          >
          <button
            class="icon end"
            title="专注阅读 / Esc 返回"
            @click="focused = !focused"
          >
            <Minimize2 v-if="focused" /><Maximize2 v-else />
          </button>
        </div>
        <div v-if="diff" class="bar tools">
          <div class="seg">
            <button :class="{ on: !partial }" @click="partial = false">
              全文</button
            ><button :class="{ on: partial }" @click="partial = true">
              局部
            </button>
          </div>
          <div class="seg">
            <button :class="{ on: !split }" @click="split = false">
              <Rows2 />统一</button
            ><button :class="{ on: split }" @click="split = true">
              <Columns2 />并排
            </button>
          </div>
          <button
            class="icon"
            :class="{ active: ignore }"
            title="忽略行首和行尾空白"
            @click="ignore = !ignore"
          >
            <TextCursorInput />
          </button>
          <button
            class="icon"
            :title="'搜索 ' + primaryKey + 'F'"
            @click="review?.find()"
          >
            <Search />
          </button>
          <div class="jump end" role="group" aria-label="跳转改动">
            <button
              @click="jump(-1)"
              :disabled="!summary.total"
              title="上一处改动 Shift+F7"
              aria-label="上一处改动"
              aria-keyshortcuts="Shift+F7"
            >
              <ArrowUp /><span>上一处</span>
            </button>
            <span aria-live="polite"
              >{{ summary.total ? summary.active + 1 : 0 }} /
              {{ summary.total }}</span
            >
            <button
              @click="jump(1)"
              :disabled="!summary.total"
              title="下一处改动 F7"
              aria-label="下一处改动"
              aria-keyshortcuts="F7"
            >
              <span>下一处</span><ArrowDown />
            </button>
          </div>
        </div>
        <Review
          v-if="diff"
          ref="review"
          :path="selected.path"
          :diff="diff"
          :dark="dark"
          :split="split"
          :partial="partial"
          :ignore="ignore"
          @summary="summary = $event"
          @line="line = $event"
        />
        <div v-else class="center">
          <FileText />
          <p>{{ loading ? '正在读取文件…' : problem }}</p>
        </div>
      </article>
      <div class="center" v-else>
        <FolderGit2 />
        <p>
          {{
            files.length
              ? '没有匹配的文件'
              : tab === 'work'
                ? '工作区干净，没有待审查的变更'
                : '没有文件变更'
          }}
        </p>
      </div>
    </main>
    <footer>
      <LockKeyhole />只读预览<span aria-live="polite" class="syncStatus">{{
        syncing ? '正在获取远端提交…' : syncStatus
      }}</span
      ><template v-if="repo && selected && tab !== 'branch'"
        ><i /><GitCompare />{{ bases[selected.area]
        }}<span v-if="commit">· {{ commit.id.slice(0, 8) }}</span
        ><span class="end">Ln {{ line }}</span
        ><span v-if="cpp.test(selected.path)">C++</span
        ><span>{{ source?.encoding }}</span
        ><span>{{ source?.eol }}</span></template
      ><small v-else class="end">Git Preview　0.1.0</small>
    </footer>
  </div>
</template>
