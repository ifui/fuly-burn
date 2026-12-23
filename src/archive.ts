/**
 * 日期归档文件夹：每次刻录把新内容统一放进一个按当天日期命名的文件夹。
 * 这里只做纯计算与设置的 localStorage 存取，前后端各自用同一套规则
 * （Rust 端 staging.rs 负责在真正刻录前按最新光盘内容再确认一次）。
 */

export interface ArchiveSettings {
  enabled: boolean
  /** 日期格式模板，大写 token：YYYY、YY、MM、DD */
  format: string
}

export interface ArchiveFolderChoice {
  name: string
  /** 是否因为 01 起的编号已被占用而顺延到了后面的编号 */
  renamed: boolean
}

export const ARCHIVE_SETTINGS_KEY = 'fuly-burn.archive-settings'
export const DEFAULT_ARCHIVE_FORMAT = 'MMDD'
export const DEFAULT_ARCHIVE_SETTINGS: ArchiveSettings = {
  enabled: true,
  format: DEFAULT_ARCHIVE_FORMAT
}
export const ARCHIVE_FORMAT_PRESETS = ['MMDD', 'YYYYMMDD', 'YYYY-MM-DD'] as const
export const ARCHIVE_FOLDER_MAX_LENGTH = 48

function pad(value: number): string {
  return String(value).padStart(2, '0')
}

/** 按本地日期把模板渲染成文件夹名。其余文字原样保留。 */
export function formatArchiveFolder(format: string, date: Date = new Date()): string {
  const year = date.getFullYear()
  return format.replace(/YYYY|YY|MM|DD/g, (token) => {
    switch (token) {
      case 'YYYY':
        return String(year)
      case 'YY':
        return pad(year % 100)
      case 'MM':
        return pad(date.getMonth() + 1)
      case 'DD':
        return pad(date.getDate())
      default:
        return token
    }
  })
}

/** 返回空串表示格式可用，否则返回给用户看的错误说明。 */
export function validateArchiveFormat(format: string): string {
  const raw = format.trim()
  if (!raw) return '请填写日期格式，比如 MMDD'
  if (/[\\/:*?"<>|\u0000-\u001f]/.test(raw)) {
    return '不能包含 \\ / : * ? " < > | 等字符'
  }
  const name = formatArchiveFolder(raw)
  if (name.length > ARCHIVE_FOLDER_MAX_LENGTH) {
    return `生成的文件夹名不能超过 ${ARCHIVE_FOLDER_MAX_LENGTH} 个字符`
  }
  if (name.startsWith('.')) return '文件夹名不能以点开头'
  if (/[. ]$/.test(name)) return '文件夹名不能以点或空格结尾'
  return ''
}

/**
 * 与 staging.rs 的 resolve_archive_folder 同规则：
 * 日期基础名后直接追加两位编号。本次取「已有同前缀编号的最大值 + 1」，
 * 没有已有编号时从 01 开始（例如 1223 → 122301 → 122302）；不会使用不带编号的 base。
 * 按最大值递增而不是回填空洞：把旧的 122301 隐藏后，下一次仍从 122302 继续，
 * 不会因为盘上当前只看得见较小的编号又退回重号。
 * existing 是续刻盘上原有的全部顶层名字（含将在新会话中隐藏的旧项，
 * 旧项仍占着光盘上的位置，不能让新目录与它们重名）。
 * 目录名可能带结尾斜杠。
 * 比较时忽略大小写（ISO9660 / Windows 文件夹名不区分大小写）。
 */
export function uniqueArchiveFolder(base: string, existing: string[]): ArchiveFolderChoice {
  const used = new Set(
    existing
      .map((name) => name.replace(/\/+$/, '').toLowerCase())
      .filter(Boolean)
  )
  const lowerBase = base.toLowerCase()
  let nextIndex = 1
  for (const name of used) {
    if (!name.startsWith(lowerBase)) continue
    const suffix = name.slice(lowerBase.length)
    if (!/^\d{2,}$/.test(suffix)) continue
    const serial = Number(suffix)
    if (Number.isSafeInteger(serial) && serial >= 1 && serial < 100_000) {
      nextIndex = Math.max(nextIndex, serial + 1)
    }
  }
  for (let index = nextIndex; index < 100_000; index += 1) {
    const name = `${base}${String(index).padStart(2, '0')}`
    if (!used.has(name.toLowerCase())) return { name, renamed: index > 1 }
  }
  return { name: `${base}${String(Date.now())}`, renamed: true }
}

export function loadArchiveSettings(): ArchiveSettings {
  try {
    const raw = localStorage.getItem(ARCHIVE_SETTINGS_KEY)
    if (!raw) return { ...DEFAULT_ARCHIVE_SETTINGS }
    const data: unknown = JSON.parse(raw)
    if (!data || typeof data !== 'object') return { ...DEFAULT_ARCHIVE_SETTINGS }
    const record = data as Record<string, unknown>
    const format =
      typeof record.format === 'string' ? record.format.trim() : DEFAULT_ARCHIVE_FORMAT
    return {
      enabled:
        typeof record.enabled === 'boolean'
          ? record.enabled
          : DEFAULT_ARCHIVE_SETTINGS.enabled,
      format: validateArchiveFormat(format) ? DEFAULT_ARCHIVE_FORMAT : format
    }
  } catch {
    return { ...DEFAULT_ARCHIVE_SETTINGS }
  }
}

export function saveArchiveSettings(settings: ArchiveSettings): void {
  try {
    localStorage.setItem(ARCHIVE_SETTINGS_KEY, JSON.stringify(settings))
  } catch {
    // 隐私模式或存储被禁用时仍让本次会话的设置生效
  }
}
