<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref, watch } from "vue";
import * as api from "./api";
import { formatBytes, stateText } from "./format";
import {
  formatArchiveFolder,
  loadArchiveSettings,
  saveArchiveSettings,
  uniqueArchiveFolder,
  validateArchiveFormat,
  type ArchiveSettings,
} from "./archive";
import type {
  BurnEvent,
  BurnOptions,
  DeviceInfo,
  DiscInfo,
  PathInfo,
  PrivilegeInfo,
} from "./types";
import AppSidebar from "./components/AppSidebar.vue";
import FilePanel from "./components/FilePanel.vue";
import SetupDialog from "./components/SetupDialog.vue";
import ProgressDialog from "./components/ProgressDialog.vue";
import AboutDialog from "./components/AboutDialog.vue";
import SettingsDialog from "./components/SettingsDialog.vue";

const desktop = api.isDesktop;

const devices = ref<DeviceInfo[]>([]);
const selectedId = ref("");
const disc = ref<DiscInfo | null>(null);
const discLoading = ref(false);
const files = ref<PathInfo[]>([]);
const privileges = ref<PrivilegeInfo | null>(null);
const busy = ref(false);
const burning = ref(false);
const phase = ref("");
const percent = ref<number | null>(null);
const logs = ref<{ text: string; level: string }[]>([]);
const toast = ref<{ text: string; level: string } | null>(null);
const showSetup = ref(false);
const showProgress = ref(false);
const showAbout = ref(false);
const showSettings = ref(false);
const resultText = ref("");
const hiddenNames = ref<string[]>([]);
const now = ref(new Date());
const archiveSettings = reactive<ArchiveSettings>(loadArchiveSettings());

const options = reactive<BurnOptions>({
  append: true,
  closeDisc: false,
  label: "FULY_DISC",
  iso9660: true,
  joliet: true,
  udf: true,
  speed: 0,
  eject: true,
});

const selectedDevice = computed(
  () => devices.value.find((device) => device.id === selectedId.value) ?? null,
);
const totalBytes = computed(() =>
  files.value.reduce((sum, file) => sum + file.size, 0),
);
const discFiles = computed(() => disc.value?.files ?? []);
const archiveError = computed(() =>
  archiveSettings.enabled ? validateArchiveFormat(archiveSettings.format) : "",
);
/** 按日期格式直接生成的文件夹基础名（不含两位编号） */
const archiveBase = computed(() =>
  archiveSettings.enabled && !archiveError.value
    ? formatArchiveFolder(archiveSettings.format, now.value)
    : "",
);
/** 续刻且盘上原有内容会保留时，才把这些名字视为已占用；空盘/擦除后不算 */
const archiveExisting = computed(() =>
  options.append && disc.value?.present && disc.value.state !== "blank"
    ? discFiles.value
    : [],
);
/** 与后端同规则：base01 → base02…（日期基础名 + 两位编号）；含被移除的旧项，旧项仍占着盘上名字 */
const archiveChoice = computed(() =>
  archiveBase.value
    ? uniqueArchiveFolder(archiveBase.value, archiveExisting.value)
    : null,
);
const archiveFolder = computed(() => archiveChoice.value?.name ?? "");
const archiveRenamed = computed(() => archiveChoice.value?.renamed ?? false);
// 空白盘后端也可能误报 usedBytes（探测失败残留），一律不叠加：
// 空白盘的定义就是没有已写数据，续刻与否都不该把已有量算进容量
const usedOnDisc = computed(() =>
  options.append &&
  disc.value?.present &&
  disc.value.state !== "blank"
    ? (disc.value.usedBytes ?? 0)
    : 0,
);
const overCapacity = computed(
  () =>
    Boolean(disc.value?.capacityBytes) &&
    totalBytes.value + usedOnDisc.value > (disc.value?.capacityBytes ?? 0),
);
const needErase = computed(() =>
  Boolean(
    disc.value?.present && disc.value.state !== "blank" && !options.append,
  ),
);
const canErase = computed(() =>
  Boolean(needErase.value && disc.value?.rewritable),
);
/**
 * Linux 的 growisofs -M 只能续在 ISO9660 会话后面，UDF 等外来格式会报
 * doesn't look like isofs；Windows 走 IMAPI，可正常续写 UDF 多会话盘。
 */
const isoOnlyAppend =
  typeof navigator === "undefined" || !/Windows/i.test(navigator.userAgent);
/** 盘上是 UDF 等非 ISO9660 数据：growisofs -M 无法续刻（会报 doesn't look like isofs） */
const foreignSessionFs = computed(() => {
  const current = disc.value;
  if (!isoOnlyAppend) return "";
  if (!current?.present || current.state === "blank") return "";
  if (current.family === "cd") return "";
  const fs = (current.fs ?? "").toUpperCase();
  // Joliet 是 ISO9660 的扩展，Windows 默认刻录格式，growisofs -M 同样可以续写
  if (!fs || fs === "未知" || fs.includes("ISO9660") || fs.includes("JOLIET"))
    return "";
  return current.fs;
});
watch(foreignSessionFs, (fs) => {
  if (fs) options.append = false;
});

const burnBlockReason = computed(() => {
  if (burning.value) return "刻录中";
  if (!selectedDevice.value) return "未选择刻录机";
  const current = disc.value;
  if (!current?.present) return "无光盘";
  if (current.writeProtected) return "盘已写保护";
  if (!files.value.length) return "未添加内容";
  if (archiveError.value) return archiveError.value;
  if (overCapacity.value) return "超出容量";
  if (needErase.value) {
    if (canErase.value) return "";
    // 一次性盘（可续刻但不可擦写）不能擦除，真正的出路只有勾选续刻
    if (foreignSessionFs.value)
      return `盘上是 ${foreignSessionFs.value} 格式，一次性盘无法续刻，请换空白盘`;
    if (current.state === "closed") return "盘已封死";
    // 可续刻的一次性盘可在设置里勾选续刻解决，不能把入口锁死
    if (current.state === "appendable") return "";
    return "盘不可擦写";
  }
  if (options.append) {
    if (foreignSessionFs.value)
      return `盘上是 ${foreignSessionFs.value} 格式，不能续刻`;
    if (current.state === "closed") return "盘已封死";
    if (current.state === "unknown") return "状态不明";
  }
  return "";
});
const canBurn = computed(() => burnBlockReason.value === "");

const phaseText = computed(() => {
  switch (phase.value) {
    case "preparing":
      return "准备";
    case "erasing":
      return "擦盘";
    case "writing":
      return "写入";
    case "finishing":
      return "收尾";
    case "done":
      return "完成";
    case "error":
      return "失败";
    case "cancelled":
      return "已取消";
    default:
      return burning.value ? "处理中" : "待机";
  }
});

const progressTitle = computed(() => {
  if (burning.value) return "刻录中";
  if (phase.value === "done") return "刻录完成";
  if (phase.value === "error") return "刻录失败";
  if (phase.value === "cancelled") return "已取消";
  return "刻录";
});

const capUsedPct = computed(() => {
  const cap = disc.value?.capacityBytes ?? 0;
  if (!cap) return 0;
  return Math.min(100, (usedOnDisc.value / cap) * 100);
});
const capNewPct = computed(() => {
  const cap = disc.value?.capacityBytes ?? 0;
  if (!cap) return 0;
  return Math.min(100, (totalBytes.value / cap) * 100);
});
const capText = computed(() => {
  const cap = disc.value?.capacityBytes ?? 0;
  if (!cap)
    return `${files.value.length} 项 · ${formatBytes(totalBytes.value)}`;
  return `${formatBytes(totalBytes.value)} / ${formatBytes(cap)}`;
});

const speedOptions = [
  { value: 0, label: "自动" },
  { value: 4, label: "4x" },
  { value: 8, label: "8x" },
  { value: 16, label: "16x" },
  { value: 24, label: "24x" },
  { value: 32, label: "32x" },
];

let toastTimer: ReturnType<typeof setTimeout> | null = null;

function showToast(text: string, level = "info"): void {
  toast.value = { text, level };
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    toast.value = null;
  }, 4200);
}

async function refreshDevices(): Promise<void> {
  if (busy.value || burning.value) return;
  busy.value = true;
  try {
    const list = await api.listDevices();
    devices.value = list;
    if (!list.some((device) => device.id === selectedId.value)) {
      selectedId.value = list[0]?.id ?? "";
    }
    await refreshDisc();
  } catch (error) {
    showToast(String(error), "error");
  } finally {
    busy.value = false;
  }
}

async function selectDevice(id: string): Promise<void> {
  if (burning.value) return;
  selectedId.value = id;
  await refreshDisc();
}

async function refreshDisc(): Promise<void> {
  const device = selectedDevice.value;
  if (!device) {
    disc.value = null;
    return;
  }
  discLoading.value = true;
  try {
    const info = await api.probeDisc(device.id, device.path);
    disc.value = info;
    // 一次性盘已有数据时无法擦除，只能续刻；默认勾选，否则设置入口会被锁死
    if (
      info.present &&
      info.state === "appendable" &&
      !info.rewritable &&
      !foreignSessionFs.value
    ) {
      options.append = true;
    }
    hiddenNames.value = [];
  } catch (error) {
    disc.value = null;
    showToast(String(error), "error");
  } finally {
    discLoading.value = false;
  }
}

async function addPaths(paths: string[]): Promise<void> {
  const unique = Array.from(new Set(paths.filter((path) => Boolean(path))));
  const existing = new Set(files.value.map((file) => file.path));
  const fresh = unique.filter((path) => !existing.has(path));
  if (!fresh.length) return;
  try {
    const infos = await api.inspectPaths(fresh);
    const valid = infos.filter((info) => info.exists);
    const missing = infos.length - valid.length;
    files.value.push(...valid);
    if (missing > 0) showToast(`${missing} 项无法读取`, "warn");
  } catch (error) {
    showToast(String(error), "error");
  }
}

function removeFile(index: number): void {
  files.value.splice(index, 1);
}

function clearFiles(): void {
  files.value = [];
}

function toggleHide(name: string): void {
  const index = hiddenNames.value.indexOf(name);
  if (index >= 0) {
    hiddenNames.value.splice(index, 1);
  } else {
    hiddenNames.value.push(name);
  }
}

/** 光盘原有内容是否已全部标为隐藏（可反向恢复全部）。 */
const allExistingHidden = computed<boolean>({
  get: () =>
    discFiles.value.length > 0 &&
    discFiles.value.every((name) => hiddenNames.value.includes(name)),
  set: (hide) => {
    hiddenNames.value = hide ? [...discFiles.value] : [];
  },
});

function setAllExistingHidden(hide: boolean): void {
  allExistingHidden.value = hide;
}

async function loadPrivileges(): Promise<void> {
  try {
    privileges.value = await api.getPrivileges();
  } catch {
    privileges.value = null;
  }
}

async function ejectDisc(): Promise<void> {
  const device = selectedDevice.value;
  if (!device) return;
  try {
    await api.ejectDisc(device.id, device.path);
    showToast("光盘已弹出", "success");
    await refreshDisc();
  } catch (error) {
    showToast(String(error), "error");
  }
}

async function grantPermission(): Promise<void> {
  const device = selectedDevice.value;
  if (!device) return;
  try {
    const message = await api.grantAccess(device.path);
    showToast(message, "success");
    await refreshDevices();
  } catch (error) {
    showToast(String(error), "error");
  }
}

function openSetup(): void {
  if (!canBurn.value) return;
  showSetup.value = true;
}

function openSettings(): void {
  if (burning.value) return;
  showSettings.value = true;
}

function saveArchivePrefs(settings: ArchiveSettings): void {
  archiveSettings.enabled = settings.enabled;
  archiveSettings.format = settings.format;
  saveArchiveSettings(archiveSettings);
}

function handleBurnEvent(event: BurnEvent): void {
  if (event.logLine) {
    logs.value.push({ text: event.logLine, level: event.level });
    if (logs.value.length > 700) logs.value.splice(0, logs.value.length - 700);
  }
  if (event.percent !== null && event.percent !== undefined) {
    percent.value = event.percent;
  }
  if (event.phase === "log") return;

  if (event.phase === "done") {
    burning.value = false;
    phase.value = "done";
    percent.value = 100;
    resultText.value = event.message || "刻录完成";
    showToast(resultText.value, "success");
    void refreshDisc();
    return;
  }
  if (event.phase === "error") {
    burning.value = false;
    phase.value = "error";
    resultText.value = event.message || "刻录失败";
    showToast(resultText.value, "error");
    return;
  }
  if (event.phase === "cancelled") {
    burning.value = false;
    phase.value = "cancelled";
    resultText.value = "已取消";
    showToast("已取消", "warn");
    return;
  }
  phase.value = event.phase;
}

async function doBurn(): Promise<void> {
  showSetup.value = false;
  const device = selectedDevice.value;
  if (!device) return;
  logs.value = [];
  percent.value = 0;
  resultText.value = "";
  phase.value = "preparing";
  burning.value = true;
  showProgress.value = true;
  try {
    await api.startBurn({
      deviceId: device.id,
      devicePath: device.path,
      paths: files.value.map((file) => file.path),
      // 目录在列表里带结尾斜杠，传给后端前去掉
      hide: hiddenNames.value.map((name) => name.replace(/\/+$/, "")),
      // 只传日期基础名；后端在真正写入前按最新盘面内容再确认/顺延序号
      archiveFolder: archiveBase.value || null,
      append: options.append,
      closeDisc: options.closeDisc,
      label: options.label,
      iso9660: options.iso9660,
      joliet: options.joliet,
      udf: options.udf,
      speed: options.speed,
      eject: options.eject,
    });
  } catch (error) {
    burning.value = false;
    phase.value = "error";
    resultText.value = String(error);
    showToast(String(error), "error");
  }
}

function closeProgress(): void {
  if (burning.value) return;
  showProgress.value = false;
}

async function cancelBurning(): Promise<void> {
  try {
    await api.cancelBurn();
    showToast("取消中…", "warn");
  } catch (error) {
    showToast(String(error), "error");
  }
}

let unlistenBurn: (() => void) | null = null;
let unlistenDrop: (() => void) | null = null;
let nowTimer: ReturnType<typeof setInterval> | null = null;

// 启动早期和窗口变化后各上报一次，Linux 端据此补偿缩放失配
let viewportTimer: ReturnType<typeof setTimeout> | null = null;
function reportViewportSoon() {
  if (viewportTimer !== null) clearTimeout(viewportTimer);
  viewportTimer = setTimeout(() => {
    viewportTimer = null;
    void api.reportViewport();
  }, 300);
}

onMounted(async () => {
  unlistenBurn = await api.onBurnEvent(handleBurnEvent);
  const dropTask = (async () => {
    if (!desktop) return;
    const { listen } = await import("@tauri-apps/api/event");
    unlistenDrop = await listen<string[]>("tauri://file-drop", (event) => {
      void addPaths(event.payload);
    });
  })();
  // 权限查询与设备扫描并行，互不阻塞启动
  await Promise.all([loadPrivileges(), refreshDevices(), dropTask]);
  // 跨过零点后预览里的日期文件夹跟着变
  nowTimer = setInterval(() => {
    now.value = new Date();
  }, 30_000);
  window.addEventListener("resize", reportViewportSoon);
  reportViewportSoon();
  // 布局稳定后再补一次，覆盖迟到的缩放系数应用
  setTimeout(() => void api.reportViewport(), 1500);
});

onUnmounted(() => {
  unlistenBurn?.();
  unlistenDrop?.();
  window.removeEventListener("resize", reportViewportSoon);
  if (viewportTimer !== null) clearTimeout(viewportTimer);
  if (nowTimer !== null) clearInterval(nowTimer);
});
</script>

<template>
  <div class="app">
    <main class="layout">
      <AppSidebar
        :devices="devices"
        :selected-id="selectedId"
        :busy="busy || burning"
        :disc="disc"
        :disc-loading="discLoading"
        :privileges="privileges"
        :device="selectedDevice"
        :desktop="desktop"
        @select="selectDevice"
        @refresh="refreshDevices"
        @grant="grantPermission"
        @eject="ejectDisc"
        @settings="openSettings"
        @about="showAbout = true"
      />

      <section class="main">
        <FilePanel
          :files="files"
          :total-bytes="totalBytes"
          :burning="burning"
          :disc-files="discFiles"
          :hidden="hiddenNames"
          :all-hidden="allExistingHidden"
          :archive-folder="archiveFolder"
          :archive-base="archiveBase"
          :archive-renamed="archiveRenamed"
          @remove="removeFile"
          @clear="clearFiles"
          @toggle-hide="toggleHide"
          @toggle-hide-all="setAllExistingHidden"
          @settings="openSettings"
        />

        <div class="actionbar">
          <div class="cap">
            <span class="cap-text">{{ files.length }} 项 · {{ capText }}</span>
            <span v-if="burnBlockReason" class="reason">{{
              burnBlockReason
            }}</span>
          </div>
          <button v-if="burning" class="danger-btn" @click="cancelBurning">
            取消
          </button>
          <button
            v-else
            class="primary-btn"
            :disabled="!canBurn"
            @click="openSetup"
          >
            开始刻录
          </button>
        </div>
      </section>
    </main>

    <SetupDialog
      v-model:open="showSetup"
      v-model:append="options.append"
      v-model:close-disc="options.closeDisc"
      v-model:label="options.label"
      v-model:iso9660="options.iso9660"
      v-model:joliet="options.joliet"
      v-model:udf="options.udf"
      v-model:speed="options.speed"
      v-model:eject="options.eject"
      v-model:hide-all="allExistingHidden"
      :device-name="selectedDevice?.name ?? ''"
      :device-path="selectedDevice?.path ?? ''"
      :disc-summary="
        disc ? `${disc.mediaType} · ${stateText(disc.state)}` : '—'
      "
      :files-count="files.length"
      :files-bytes="formatBytes(totalBytes)"
      :archive-folder="archiveFolder"
      :need-erase="needErase"
      :erasable="canErase"
      :hidden-count="hiddenNames.length"
      :disc-files-count="discFiles.length"
      :speed-options="speedOptions"
      :udf-disabled="disc?.family === 'cd'"
      :foreign-fs="foreignSessionFs"
      @start="doBurn"
    />

    <ProgressDialog
      :open="showProgress"
      :title="progressTitle"
      :subtitle="resultText"
      :percent="percent"
      :phase="phase"
      :burning="burning"
      :phase-text="phaseText"
      :logs="logs"
      @cancel="cancelBurning"
      @close="closeProgress"
    />

    <SettingsDialog
      :open="showSettings"
      :settings="archiveSettings"
      :existing="archiveExisting"
      :now="now"
      @close="showSettings = false"
      @save="saveArchivePrefs"
    />

    <AboutDialog :open="showAbout" @close="showAbout = false" />

    <Transition name="toast">
      <div v-if="toast" class="toast" :class="toast.level">
        {{ toast.text }}
      </div>
    </Transition>
  </div>
</template>
