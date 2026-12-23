import { formatBytes } from '../format'
import { uniqueArchiveFolder } from '../archive'
import type {
  BurnEvent,
  BurnJob,
  DeviceInfo,
  DiscInfo,
  PathInfo,
  PrivilegeInfo
} from '../types'

/**
 * 浏览器预览模式：用演示数据把完整流程跑通，方便在没有刻录机的环境里检查界面。
 * 真实刻录始终走 Tauri 桌面端。
 */
const demoDevice: DeviceInfo = {
  id: 'demo-recorder',
  path: 'G:',
  name: 'HL-DT-ST DVDRAM GP70N',
  vendor: 'HL-DT-ST',
  model: 'DVDRAM GP70N',
  driveLetter: 'G:',
  accessible: true,
  mediaPresent: true
}

let burned = false
const archivedFolders: string[] = []
const removedEntries = new Set<string>()
let timer: ReturnType<typeof setInterval> | null = null
const listeners = new Set<(event: BurnEvent) => void>()

function entryKey(name: string): string {
  return name.replace(/[/\\]+$/, '').toLowerCase()
}

function emit(event: BurnEvent): void {
  listeners.forEach((handler) => handler(event))
}

function currentDisc(): DiscInfo {
  // 续刻时标记为隐藏的原有项会从新会话里消失；擦盘重刻则从干净根目录开始
  const files = (burned ? ['年度总结.pdf', '照片/', ...archivedFolders] : []).filter(
    (name) => !removedEntries.has(entryKey(name))
  )
  return {
    present: true,
    state: burned ? 'appendable' : 'blank',
    mediaType: 'DVD-R',
    family: 'dvd',
    rewritable: false,
    capacityBytes: 4_700_000_000,
    usedBytes: burned ? 268_000_000 : 0,
    label: burned ? 'FULY_DISC' : '',
    sessions: burned ? 1 : 0,
    writeProtected: false,
    message: burned ? '有数据，可以续刻' : '空白盘，直接刻',
    fs: burned ? 'ISO9660+Joliet' : '',
    files
  }
}

export const mockApi = {
  async listDevices(): Promise<DeviceInfo[]> {
    return [demoDevice]
  },

  async probeDisc(): Promise<DiscInfo> {
    return currentDisc()
  },

  async ejectDisc(): Promise<void> {},

  async inspectPaths(paths: string[]): Promise<PathInfo[]> {
    return paths.map((path, index) => ({
      path,
      name: path.split(/[\\/]/).pop() || path,
      isDir: index % 2 === 1,
      size: index % 2 === 1 ? 268_000_000 : 12_400_000,
      exists: true
    }))
  },

  async getPrivileges(): Promise<PrivilegeInfo> {
    return {
      isAdmin: false,
      platform: 'browser',
      detail: '浏览器预览模式：不会真正访问刻录机',
      canElevate: false
    }
  },

  async grantAccess(): Promise<string> {
    return '浏览器预览模式无需授权'
  },

  async startBurn(job: BurnJob): Promise<void> {
    if (timer) throw new Error('已经在刻了')
    const total = `${job.paths.length} 项内容`
    emit({
      phase: 'preparing',
      percent: 2,
      message: '准备数据…',
      level: 'info',
      logLine: `准备 ${total}`
    })
    let percent = 6
    timer = setInterval(() => {
      percent += 6 + Math.random() * 10
      if (percent >= 96) {
        percent = 100
        if (timer) clearInterval(timer)
        timer = null
        if (job.append) {
          for (const name of job.hide) {
            const key = entryKey(name)
            removedEntries.add(key)
            // 被隐藏的旧归档目录可能在新会话里被重新使用，旧条目要先退场
            for (let i = archivedFolders.length - 1; i >= 0; i--) {
              if (entryKey(archivedFolders[i]) === key) archivedFolders.splice(i, 1)
            }
          }
        } else {
          archivedFolders.length = 0
          removedEntries.clear()
        }
        burned = true
        if (job.archiveFolder) {
          const folder = uniqueArchiveFolder(job.archiveFolder, currentDisc().files).name
          archivedFolders.push(`${folder}/`)
          // 新会话写入的同名归档目录是新的内容，不受旧会话隐藏标记影响
          removedEntries.delete(entryKey(folder))
        }
        emit({
          phase: 'done',
          percent: 100,
          message: '刻完了，可以取盘',
          level: 'success',
          logLine: '演示刻录完成'
        })
        return
      }
      emit({
        phase: 'writing',
        percent,
        message: `写入 ${percent.toFixed(0)}%`,
        level: 'info',
        logLine: `写入 ${formatBytes((percent / 100) * 268_000_000)} / 268 MB（${percent.toFixed(0)}%）`
      })
    }, 350)
  },

  async cancelBurn(): Promise<void> {
    if (timer) {
      clearInterval(timer)
      timer = null
      emit({
        phase: 'cancelled',
        percent: null,
        message: '已取消',
        level: 'warn',
        logLine: null
      })
    }
  },

  onBurnEvent(handler: (event: BurnEvent) => void): () => void {
    listeners.add(handler)
    return () => listeners.delete(handler)
  }
}
