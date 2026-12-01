<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, reactive, ref } from "vue";
import * as api from "./api";
import { formatBytes, stateText } from "./format";
import type {
  BurnEvent,
  BurnOptions,
  DeviceInfo,
  DiscInfo,
  PathInfo,
  PrivilegeInfo,
} from "./types";
import DevicePanel from "./components/DevicePanel.vue";
import FilePanel from "./components/FilePanel.vue";
import SelectMenu from "./components/SelectMenu.vue";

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
const resultText = ref("");
const hiddenNames = ref<string[]>([]);
const logBox = ref<HTMLElement | null>(null);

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
const usedOnDisc = computed(() =>
  options.append && disc.value?.present ? (disc.value.usedBytes ?? 0) : 0,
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

const burnBlockReason = computed(() => {
  if (burning.value) return "刻录中";
  if (!selectedDevice.value) return "未选择刻录机";
  const current = disc.value;
  if (!current?.present) return "无光盘";
  if (current.writeProtected) return "盘已写保护";
  if (!files.value.length) return "未添加内容";
  if (overCapacity.value) return "超出容量";
  if (needErase.value) {
    return canErase.value ? "" : "盘不可擦写";
  }
  if (options.append) {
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
    disc.value = await api.probeDisc(device.id, device.path);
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

async function pickFiles(): Promise<void> {
  try {
    const paths = await api.pickFiles();
    if (paths.length) await addPaths(paths);
  } catch (error) {
    showToast(String(error), "error");
  }
}

async function pickFolder(): Promise<void> {
  try {
    const path = await api.pickFolder();
    if (path) await addPaths([path]);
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

async function loadPrivileges(): Promise<void> {
  try {
    privileges.value = await api.getPrivileges();
  } catch {
    privileges.value = null;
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

function scrollLogs(): void {
  void nextTick(() => {
    if (logBox.value) logBox.value.scrollTop = logBox.value.scrollHeight;
  });
}

function handleBurnEvent(event: BurnEvent): void {
  if (event.logLine) {
    logs.value.push({ text: event.logLine, level: event.level });
    if (logs.value.length > 700) logs.value.splice(0, logs.value.length - 700);
    scrollLogs();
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
});

onUnmounted(() => {
  unlistenBurn?.();
  unlistenDrop?.();
});
</script>

<template>
  <div class="app">
    <main class="layout">
      <aside class="side">
        <DevicePanel
          :devices="devices"
          :selected-id="selectedId"
          :busy="busy"
          :disc="disc"
          :disc-loading="discLoading"
          :privileges="privileges"
          :device="selectedDevice"
          @select="selectDevice"
          @refresh="refreshDevices"
          @grant="grantPermission"
        />

        <div class="side-spacer"></div>

        <div class="side-foot">
          <div class="logo-badge" aria-hidden="true">
            <svg width="34" height="34" viewBox="0 0 48 48" fill="none">
              <circle
                cx="24"
                cy="24"
                r="17"
                stroke="#ffffff"
                stroke-width="2.4"
              />
              <circle
                cx="24"
                cy="24"
                r="10"
                stroke="rgba(255,255,255,0.55)"
                stroke-width="1.4"
              />
              <circle cx="24" cy="24" r="4" fill="#f5b942" />
              <path
                d="M24 7a17 17 0 0 1 13.3 6.4"
                stroke="#f5b942"
                stroke-width="3.4"
                stroke-linecap="round"
              />
              <path
                d="M40.8 26.5a17 17 0 0 1-9.8 11.9"
                stroke="rgba(245,185,66,0.55)"
                stroke-width="3.4"
                stroke-linecap="round"
              />
            </svg>
          </div>
          <p class="logo-name">fuly刻录</p>
          <p class="logo-meta">v0.2.0 · CD / DVD</p>
          <p v-if="!desktop" class="warn-text">预览模式 · 演示数据</p>
          <div class="side-foot-row">
            <span class="logo-meta">
              {{ privileges?.isAdmin ? "管理员权限" : "普通用户" }}
            </span>
            <button class="link-btn quiet" @click="showAbout = true">
              关于
            </button>
          </div>
        </div>
      </aside>

      <section class="main">
        <FilePanel
          :files="files"
          :total-bytes="totalBytes"
          :burning="burning"
          :disc-files="discFiles"
          :hidden="hiddenNames"
          @add-files="pickFiles"
          @add-folder="pickFolder"
          @remove="removeFile"
          @clear="clearFiles"
          @toggle-hide="toggleHide"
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

    <div v-if="showSetup" class="modal-mask" @click.self="showSetup = false">
      <div class="modal">
        <h3>刻录设置</h3>
        <dl class="summary-list">
          <dt>刻录机</dt>
          <dd>{{ selectedDevice?.name }}（{{ selectedDevice?.path }}）</dd>
          <dt>光盘</dt>
          <dd>
            {{ disc?.mediaType }} · {{ disc ? stateText(disc.state) : "—" }}
          </dd>
          <dt>内容</dt>
          <dd>{{ files.length }} 项 · {{ formatBytes(totalBytes) }}</dd>
        </dl>
        <div v-if="needErase" class="notice danger">
          将先擦除整张盘，数据不保留。
        </div>
        <div
          v-else-if="hiddenNames.length && options.append"
          class="notice info"
        >
          {{ hiddenNames.length }} 项原有内容不再显示。
        </div>
        <div v-else-if="!options.append" class="notice warn">
          全新刻录，完成即封盘。
        </div>

        <div class="opt-row">
          <span class="opt-name">续刻</span>
          <label class="check">
            <input v-model="options.append" type="checkbox" />
            <span class="box"></span>
          </label>
        </div>
        <div class="opt-row">
          <span class="opt-name">刻完封盘</span>
          <label class="check">
            <input
              v-model="options.closeDisc"
              type="checkbox"
              :disabled="!options.append"
            />
            <span class="box"></span>
          </label>
        </div>
        <div class="opt-row">
          <span class="opt-name">卷标</span>
          <input
            v-model="options.label"
            class="input label-input"
            maxlength="32"
            placeholder="FULY_DISC"
          />
        </div>
        <div class="opt-row">
          <span class="opt-name">文件系统</span>
          <div class="fs-group">
            <label class="check">
              <input v-model="options.iso9660" type="checkbox" />
              <span class="box"></span>
              <span class="check-text">ISO9660</span>
            </label>
            <label class="check">
              <input v-model="options.joliet" type="checkbox" />
              <span class="box"></span>
              <span class="check-text">Joliet</span>
            </label>
            <label class="check">
              <input
                v-model="options.udf"
                type="checkbox"
                :disabled="disc?.family === 'cd'"
              />
              <span class="box"></span>
              <span class="check-text">UDF</span>
            </label>
          </div>
        </div>
        <div class="opt-row">
          <span class="opt-name">速度</span>
          <SelectMenu v-model="options.speed" :options="speedOptions" />
        </div>
        <div class="opt-row">
          <span class="opt-name">完成后弹出</span>
          <label class="check">
            <input v-model="options.eject" type="checkbox" />
            <span class="box"></span>
          </label>
        </div>

        <div class="modal-actions">
          <button class="btn-ghost" @click="showSetup = false">取消</button>
          <button class="primary-btn" @click="doBurn">开始</button>
        </div>
      </div>
    </div>

    <div v-if="showProgress" class="modal-mask">
      <div class="modal progress-modal">
        <h3>{{ progressTitle }}</h3>
        <p v-if="!burning && resultText" class="modal-sub">{{ resultText }}</p>
        <div class="progress-top">
          <span class="progress-num">{{
            percent !== null ? Math.round(percent) + "%" : "—"
          }}</span>
          <span class="hint">{{ phaseText }}</span>
        </div>
        <div class="progress-track">
          <div
            class="progress-fill"
            :class="{
              busy: burning && phase === 'writing' && percent !== null,
              indeterminate: burning && percent === null,
              done: phase === 'done',
              error: phase === 'error',
            }"
            :style="{ width: (percent ?? 0) + '%' }"
          ></div>
        </div>
        <div ref="logBox" class="log-box">
          <div v-if="!logs.length" class="log-line">…</div>
          <div
            v-for="(line, index) in logs"
            :key="index"
            class="log-line"
            :class="line.level"
          >
            {{ line.text }}
          </div>
        </div>
        <div class="modal-actions">
          <button v-if="burning" class="danger-btn" @click="cancelBurning">
            取消
          </button>
          <button v-else class="btn-ghost" @click="closeProgress">关闭</button>
        </div>
      </div>
    </div>

    <div v-if="showAbout" class="modal-mask" @click.self="showAbout = false">
      <div class="modal about-modal">
        <div class="logo-badge about-logo" aria-hidden="true">
          <svg width="46" height="46" viewBox="0 0 48 48" fill="none">
            <circle
              cx="24"
              cy="24"
              r="17"
              stroke="#ffffff"
              stroke-width="2.4"
            />
            <circle
              cx="24"
              cy="24"
              r="10"
              stroke="rgba(255,255,255,0.55)"
              stroke-width="1.4"
            />
            <circle cx="24" cy="24" r="4" fill="#f5b942" />
            <path
              d="M24 7a17 17 0 0 1 13.3 6.4"
              stroke="#f5b942"
              stroke-width="3.4"
              stroke-linecap="round"
            />
            <path
              d="M40.8 26.5a17 17 0 0 1-9.8 11.9"
              stroke="rgba(245,185,66,0.55)"
              stroke-width="3.4"
              stroke-linecap="round"
            />
          </svg>
        </div>
        <h3>fuly刻录</h3>
        <p class="about-version">v0.2.0 · CD / DVD / Blu-ray</p>
        <p class="about-text">
          为 Windows 与 Linux 打造的轻量光盘刻录工具，国产系统同样适用。
          跨平台续刻、封盘、擦除，一步到位。
        </p>
        <div class="modal-actions">
          <button class="btn-ghost" @click="showAbout = false">关闭</button>
        </div>
      </div>
    </div>

    <Transition name="toast">
      <div v-if="toast" class="toast" :class="toast.level">
        {{ toast.text }}
      </div>
    </Transition>
  </div>
</template>
