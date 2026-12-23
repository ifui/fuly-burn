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
  /** 是否因为光盘上已有同名条目而顺延了序号 */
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
 * base 未被占用就用 base，否则依次尝试 base-01、base-02…
 * existing 里的目录名带结尾斜杠；hidden 表示续刻时被移除的原有项。
 * 比较时忽略大小写（ISO9660 / Windows 文件夹名不区分大小写）。
 */
export function uniqueArchiveFolder(
  base: string,
  existing: string[],
  hidden: string[] = []
): ArchiveFolderChoice {
  const hiddenSet = new Set(
    hidden.map((name) => name.replace(/\/+$/, '').toLowerCase()).filter(Boolean)
  )
  const used = new Set(
    existing
      .map((name) => name.replace(/\/+$/, '').toLowerCase())
      .filter((name) => name && !hiddenSet.has(name))
  )
  if (!used.has(base.toLowerCase())) return { name: base, renamed: false }
  for (let index = 1; index < 100_000; index += 1) {
    const name = `${base}-${String(index).padStart(2, '0')}`
    if (!used.has(name.toLowerCase())) return { name, renamed: true }
  }
  return { name: `${base}-${String(Date.now())}`, renamed: true }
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
