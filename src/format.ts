export function formatBytes(value: number): string {
  if (!value || value <= 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let size = value
  let unit = 0
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024
    unit += 1
  }
  const digits = unit === 0 || size >= 100 ? 0 : 1
  return `${size.toFixed(digits)} ${units[unit]}`
}

export function stateText(state: string): string {
  switch (state) {
    case 'blank':
      return '空白盘'
    case 'appendable':
      return '可续刻'
    case 'closed':
      return '已封盘'
    case 'unknown':
      return '识别不了'
    default:
      return '无光盘'
  }
}
