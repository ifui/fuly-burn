/** Tauri v1 会注入 __TAURI__ / __TAURI_IPC__，浏览器里两者都不存在。 */
export function isTauri(): boolean {
  if (typeof window === 'undefined') return false
  return '__TAURI__' in window || '__TAURI_IPC__' in window
}
