import type {
  BurnEvent,
  BurnJob,
  DeviceInfo,
  DiscInfo,
  PathInfo,
  PrivilegeInfo
} from './types'
import { isTauri } from './platform/env'
import { mockApi } from './platform/mock'

export const isDesktop = isTauri()

export async function listDevices(): Promise<DeviceInfo[]> {
  if (!isDesktop) return mockApi.listDevices()
  const { invoke } = await import('@tauri-apps/api/tauri')
  return invoke<DeviceInfo[]>('list_devices')
}

export async function probeDisc(deviceId: string, devicePath: string): Promise<DiscInfo> {
  if (!isDesktop) return mockApi.probeDisc()
  const { invoke } = await import('@tauri-apps/api/tauri')
  return invoke<DiscInfo>('probe_disc', { deviceId, devicePath })
}

export async function inspectPaths(paths: string[]): Promise<PathInfo[]> {
  if (!isDesktop) return mockApi.inspectPaths(paths)
  const { invoke } = await import('@tauri-apps/api/tauri')
  return invoke<PathInfo[]>('inspect_paths', { paths })
}

export async function getPrivileges(): Promise<PrivilegeInfo> {
  if (!isDesktop) return mockApi.getPrivileges()
  const { invoke } = await import('@tauri-apps/api/tauri')
  return invoke<PrivilegeInfo>('get_privileges')
}

export async function grantAccess(devicePath: string): Promise<string> {
  if (!isDesktop) return mockApi.grantAccess()
  const { invoke } = await import('@tauri-apps/api/tauri')
  return invoke<string>('grant_access', { devicePath })
}

export async function startBurn(job: BurnJob): Promise<void> {
  if (!isDesktop) return mockApi.startBurn(job)
  const { invoke } = await import('@tauri-apps/api/tauri')
  return invoke<void>('start_burn', { job })
}

export async function cancelBurn(): Promise<void> {
  if (!isDesktop) return mockApi.cancelBurn()
  const { invoke } = await import('@tauri-apps/api/tauri')
  return invoke<void>('cancel_burn')
}

export async function onBurnEvent(handler: (event: BurnEvent) => void): Promise<() => void> {
  if (!isDesktop) return mockApi.onBurnEvent(handler)
  const { listen } = await import('@tauri-apps/api/event')
  return listen<BurnEvent>('burn:event', (event) => handler(event.payload))
}

export async function pickFiles(): Promise<string[]> {
  if (!isDesktop) return mockApi.pickFiles()
  const { open } = await import('@tauri-apps/api/dialog')
  const selection = await open({
    multiple: true,
    directory: false,
    title: '选择要刻录的文件'
  })
  if (!selection) return []
  return Array.isArray(selection) ? selection : [selection]
}

export async function pickFolder(): Promise<string | null> {
  if (!isDesktop) return mockApi.pickFolder()
  const { open } = await import('@tauri-apps/api/dialog')
  const selection = await open({
    multiple: false,
    directory: true,
    title: '选择要刻录的文件夹'
  })
  if (!selection) return null
  return Array.isArray(selection) ? selection[0] ?? null : selection
}
