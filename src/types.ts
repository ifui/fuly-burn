export interface DeviceInfo {
  id: string
  path: string
  name: string
  vendor: string
  model: string
  driveLetter: string | null
  accessible: boolean
  mediaPresent: boolean
}

export type DiscState = 'blank' | 'appendable' | 'closed' | 'no-media' | 'unknown'

export interface DiscInfo {
  present: boolean
  state: DiscState
  mediaType: string
  family: 'cd' | 'dvd' | 'bd' | 'unknown'
  rewritable: boolean
  capacityBytes: number
  usedBytes: number
  label: string
  sessions: number
  writeProtected: boolean
  message: string
  /** 盘上原有文件系统，如 ISO9660+Joliet */
  fs: string
  /** 光盘根目录已有内容，目录以 / 结尾 */
  files: string[]
}

export interface PathInfo {
  path: string
  name: string
  isDir: boolean
  size: number
  exists: boolean
}

export interface BurnOptions {
  append: boolean
  closeDisc: boolean
  label: string
  iso9660: boolean
  joliet: boolean
  udf: boolean
  speed: number
  eject: boolean
}

export interface BurnJob extends BurnOptions {
  deviceId: string
  devicePath: string
  paths: string[]
  /** 续刻时从新会话中移除的原有文件/目录名 */
  hide: string[]
  /**
   * 按日期归档的文件夹基础名（不含编号）；null 表示直接放光盘根目录。
   * 后端会在写入前按最新盘面内容从 01 开始确认实际编号（如 122301、122302）。
   */
  archiveFolder?: string | null
}

export type BurnPhase =
  | 'preparing'
  | 'erasing'
  | 'writing'
  | 'finishing'
  | 'done'
  | 'error'
  | 'cancelled'
  | 'log'

export interface BurnEvent {
  phase: BurnPhase
  percent: number | null
  message: string
  level: 'info' | 'warn' | 'error' | 'success'
  logLine: string | null
}

export interface PrivilegeInfo {
  isAdmin: boolean
  platform: string
  detail: string
  canElevate: boolean
}
