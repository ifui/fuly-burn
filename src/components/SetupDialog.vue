<script setup lang="ts">
import SelectMenu from './SelectMenu.vue'

defineProps<{
  deviceName: string
  devicePath: string
  discSummary: string
  filesCount: number
  filesBytes: string
  needErase: boolean
  erasable: boolean
  hiddenCount: number
  speedOptions: { value: number; label: string }[]
  udfDisabled: boolean
  foreignFs: string
}>()

const emit = defineEmits<{ start: [] }>()

const open = defineModel<boolean>('open', { required: true })
const append = defineModel<boolean>('append', { required: true })
const closeDisc = defineModel<boolean>('closeDisc', { required: true })
const label = defineModel<string>('label', { required: true })
const iso9660 = defineModel<boolean>('iso9660', { required: true })
const joliet = defineModel<boolean>('joliet', { required: true })
const udf = defineModel<boolean>('udf', { required: true })
const speed = defineModel<number>('speed', { required: true })
const eject = defineModel<boolean>('eject', { required: true })
</script>

<template>
  <div v-if="open" class="modal-mask" @click.self="open = false">
    <div class="modal">
      <h3>刻录设置</h3>
      <dl class="summary-list">
        <dt>刻录机</dt>
        <dd>{{ deviceName }}（{{ devicePath }}）</dd>
        <dt>光盘</dt>
        <dd>{{ discSummary }}</dd>
        <dt>内容</dt>
        <dd>{{ filesCount }} 项 · {{ filesBytes }}</dd>
      </dl>
      <div v-if="foreignFs" class="notice warn">
        盘上是 {{ foreignFs }} 格式，Linux 下只有本软件刻录的 ISO 盘能续刻；这类盘请在 Windows 上刻录，或换空白盘。
      </div>
      <div v-if="needErase && erasable" class="notice danger">
        将先擦除整张盘，数据不保留。
      </div>
      <div v-else-if="needErase && !foreignFs" class="notice warn">
        盘上已有数据，一次性盘不能擦除，需勾选续刻。
      </div>
      <div v-else-if="hiddenCount && append" class="notice info">
        {{ hiddenCount }} 项原有内容不再显示。
      </div>
      <div v-else-if="!append" class="notice warn">
        全新刻录，完成即封盘。
      </div>

      <div class="opt-row">
        <span class="opt-name">
          续刻
          <small>仅支持本软件刻录的盘，请勿用系统自带刻录</small>
        </span>
        <label class="check">
          <input v-model="append" type="checkbox" />
          <span class="box"></span>
        </label>
      </div>
      <div class="opt-row">
        <span class="opt-name">刻完封盘</span>
        <label class="check">
          <input v-model="closeDisc" type="checkbox" :disabled="!append" />
          <span class="box"></span>
        </label>
      </div>
      <div class="opt-row">
        <span class="opt-name">卷标</span>
        <input
          v-model="label"
          class="input label-input"
          maxlength="32"
          placeholder="FULY_DISC"
        />
      </div>
      <div class="opt-row">
        <span class="opt-name">文件系统</span>
        <div class="fs-group">
          <label class="check">
            <input v-model="iso9660" type="checkbox" />
            <span class="box"></span>
            <span class="check-text">ISO9660</span>
          </label>
          <label class="check">
            <input v-model="joliet" type="checkbox" />
            <span class="box"></span>
            <span class="check-text">Joliet</span>
          </label>
          <label class="check">
            <input v-model="udf" type="checkbox" :disabled="udfDisabled" />
            <span class="box"></span>
            <span class="check-text">UDF</span>
          </label>
        </div>
      </div>
      <div class="opt-row">
        <span class="opt-name">速度</span>
        <SelectMenu v-model="speed" :options="speedOptions" />
      </div>
      <div class="opt-row">
        <span class="opt-name">完成后弹出</span>
        <label class="check">
          <input v-model="eject" type="checkbox" />
          <span class="box"></span>
        </label>
      </div>

      <div class="modal-actions">
        <button class="btn-ghost" @click="open = false">取消</button>
        <button
          class="primary-btn"
          :disabled="needErase && !erasable"
          @click="emit('start')"
        >
          开始
        </button>
      </div>
    </div>
  </div>
</template>
