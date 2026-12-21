export type Area = 'work' | 'index' | 'conflict' | 'new' | 'commit'
export type Change = {
  path: string
  old: string
  status: string
  area: Area
  stamp: string
}
export type Snapshot = {
  upstream_id: string
  upstream_ref: string
  root: string
  branch: string
  upstream: string
  head: string
  ahead: number
  behind: number
  files: Change[]
}
export type Branch = {
  upstream: string
  name: string
  id: string
  remote: boolean
  current: boolean
  subject: string
  date: string
}
export type Commit = {
  side: 'local' | 'remote' | ''
  id: string
  subject: string
  date: string
  author: string
}
export type Source = { content: string; encoding: string; eol: string }
export type Diff = {
  before: Source
  after: Source
  counts: [number, number] | null
}
export type FnStat = {
  name: string
  plus: number
  minus: number
  index: number
  indices: number[]
}
export type Summary = {
  plus: number
  minus: number
  total: number
  active: number
  functions: FnStat[]
}
export const empty = (): Summary => ({
  plus: 0,
  minus: 0,
  total: 0,
  active: 0,
  functions: [],
})
export const cpp = /\.(c|cc|cpp|cxx|h|hh|hpp|hxx|inl|ipp)$/i
export const filename = (path: string) => path.split('/').pop()!
export const directory = (path: string) =>
  path.slice(0, Math.max(0, path.lastIndexOf('/')))
export const key = (f: Change) => f.area + ':' + f.path
