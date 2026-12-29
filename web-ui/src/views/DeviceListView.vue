<template>
  <div class="devlist-page">
    <div class="top-bar">
      <div class="tb-left">
        <h2>设备列表</h2>
        <template v-if="currentUser">
          <span class="badge badge-online">{{ onlineCount }} 台在线</span>
          <span class="badge badge-offline">共 {{ devices.length }} 台</span>
        </template>
      </div>
      <div
        v-if="currentUser"
        class="tb-right"
      >
        <input
          v-model="keyword"
          class="input"
          style="width: 220px; height: 34px"
          placeholder="搜索设备备注 / 主机名 / 代码"
        />
        <button
          class="btn btn-sm"
          style="height: 34px"
          @click="loadDevices"
        >
          刷新列表
        </button>
      </div>
    </div>

    <!-- 未登录状态商用引导卡 -->
    <div
      v-if="!currentUser"
      class="card login-guide"
    >
      <div class="lg-icon">
        <svg
          viewBox="0 0 24 24"
          width="32"
          height="32"
          fill="none"
          stroke="var(--primary)"
          stroke-width="1.8"
        >
          <rect
            x="2"
            y="4"
            width="20"
            height="13"
            rx="2.5"
          />
          <path d="M8 21h8M12 17v4" />
        </svg>
      </div>
      <h3>登录账号，同步名下全部电脑设备</h3>
      <p>在各台电脑登录同一账号后，无需记忆设备码与验证码，一键发起在线远控或 Windows MSTSC 穿透直连。</p>
      <div style="display: flex; gap: 10px; justify-content: center; margin-top: 16px">
        <button
          class="btn btn-primary"
          @click="emit('request-login')"
        >
          立即登录账号
        </button>
        <button
          class="btn"
          @click="emit('go-settings', 'server')"
        >
          配置服务器地址
        </button>
      </div>
    </div>

    <!-- 已登录无设备 -->
    <div
      v-else-if="!filteredDevices.length"
      class="card login-guide"
    >
      <h3>{{ keyword ? '没有找到匹配的设备' : '当前账号下暂无已绑定设备' }}</h3>
      <p>在被控电脑安装 UULink 客户端（1.9MB），在设置中填入本服务器地址并登录当前账号，设备将自动显示在此列表。</p>
    </div>

    <!-- 设备卡片网格 -->
    <div
      v-else
      class="device-wall"
    >
      <div
        v-for="dev in filteredDevices"
        :key="dev.device_id"
        class="card dev-item"
        :class="{ 'is-offline': !dev.online }"
      >
        <div class="di-head">
          <div class="pc-avatar">
            <svg
              viewBox="0 0 24 24"
              width="22"
              height="22"
              fill="none"
              stroke="currentColor"
              stroke-width="1.9"
            >
              <rect
                x="2"
                y="3"
                width="20"
                height="14"
                rx="2.2"
              />
              <path d="M8 21h8M12 17v4" />
            </svg>
            <span
              class="status-corner"
              :class="{ on: dev.online }"
            ></span>
          </div>

          <div class="di-info">
            <div class="di-name-row">
              <span class="di-name">{{ dev.remark || dev.name }}</span>
              <span
                v-if="isSelfDevice(dev)"
                class="badge badge-blue"
              >
                本机
              </span>
              <span class="os-tag">{{ dev.os }}</span>
            </div>
            <div class="di-meta mono">
              <span>{{ formatDeviceCode(dev.device_id) }}</span>
              <template v-if="dev.monitors?.length">
                <span>· {{ dev.monitors[0].width }}×{{ dev.monitors[0].height }}</span>
                <span v-if="dev.monitors.length > 1">({{ dev.monitors.length }}屏)</span>
              </template>
            </div>
          </div>
        </div>

        <div class="di-foot">
          <button
            class="btn btn-primary btn-sm"
            style="flex: 1.15"
            :disabled="!dev.online || isSelfDevice(dev)"
            :title="isSelfDevice(dev) ? '当前为本机，不可远程连接自己' : '发起远程控制'"
            @click="emit('open-remote', { deviceId: dev.device_id, password: '', openFiles: false })"
          >
            {{ isSelfDevice(dev) ? '本机不可远控' : '远程控制' }}
          </button>
          <button
            v-if="!androidShell"
            class="btn btn-mstsc btn-sm"
            style="flex: 1"
            :disabled="!dev.online || isSelfDevice(dev)"
            :title="isSelfDevice(dev) ? '当前为本机，不可 MSTSC 连接自己' : 'Windows MSTSC 直连'"
            @click="emit('open-mstsc', { deviceId: dev.device_id, password: '' })"
          >
            MSTSC 直连
          </button>
          <button
            class="btn btn-sm"
            :disabled="!dev.online || isSelfDevice(dev)"
            v-if="!androidShell"
            :title="isSelfDevice(dev) ? '当前为本机' : '远程文件传输'"
            @click="emit('open-remote', { deviceId: dev.device_id, password: '', openFiles: true })"
          >
            文件
          </button>
          <button
            class="btn btn-sm btn-ghost"
            title="修改备注"
            @click="editRemark(dev)"
          >
            备注
          </button>
          <button
            class="btn btn-sm btn-ghost"
            style="color: var(--danger)"
            title="移除设备"
            @click="deleteDevice(dev)"
          >
            移除
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
const androidShell=navigator.userAgent.includes('UULinkAndroidController/');
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import {
  apiRequest,
  formatDeviceCode,
  type DeviceItem,
  type UserInfo,
} from '../api';

const props = defineProps<{
  currentUser: UserInfo | null;
  localDeviceId?: string;
}>();

function isSelfDevice(dev: DeviceItem): boolean {
  return Boolean(props.localDeviceId && dev.device_id === props.localDeviceId);
}

const emit = defineEmits<{
  (e: 'open-remote', payload: { deviceId: string; password: string; openFiles: boolean }): void;
  (e: 'open-mstsc', payload: { deviceId: string; password: string }): void;
  (e: 'request-login'): void;
  (e: 'go-settings', section: 'server' | 'security' | 'display' | 'about'): void;
  (e: 'toast', msg: string): void;
}>();

const devices = ref<DeviceItem[]>([]);
const keyword = ref('');
let timer: number | undefined;

const onlineCount = computed(() => devices.value.filter((d) => d.online).length);
const filteredDevices = computed(() => {
  const kw = keyword.value.trim().toLowerCase();
  if (!kw) return devices.value;
  return devices.value.filter(
    (d) =>
      d.device_id.toLowerCase().includes(kw) ||
      d.name.toLowerCase().includes(kw) ||
      (d.remark || '').toLowerCase().includes(kw)
  );
});

async function loadDevices() {
  if (!props.currentUser) {
    devices.value = [];
    return;
  }
  try {
    const res = await apiRequest<{ devices: DeviceItem[] }>('/api/devices');
    devices.value = res.devices || [];
  } catch {
    // silent refresh
  }
}

async function editRemark(dev: DeviceItem) {
  const next = window.prompt('修改设备备注名称（如：办公室主力机）', dev.remark || dev.name);
  if (next === null) return;
  await apiRequest(`/api/devices/${encodeURIComponent(dev.device_id)}`, {
    method: 'PATCH',
    body: JSON.stringify({ remark: next.trim() }),
  });
  emit('toast', '设备备注已更新');
  await loadDevices();
}

async function deleteDevice(dev: DeviceItem) {
  if (!window.confirm(`确定从列表移除设备「${dev.remark || dev.name}」吗？`)) return;
  await apiRequest(`/api/devices/${encodeURIComponent(dev.device_id)}`, { method: 'DELETE' });
  emit('toast', '已移除设备');
  await loadDevices();
}

watch(() => props.currentUser, loadDevices);

onMounted(() => {
  loadDevices();
  timer = window.setInterval(loadDevices, 8000);
});

onUnmounted(() => {
  if (timer) clearInterval(timer);
});
</script>

<style scoped>
.devlist-page {
  height: 100%;
  overflow-y: auto;
  padding: 22px 26px 32px;
}
.top-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  margin-bottom: 18px;
}
.tb-left,
.tb-right {
  display: flex;
  align-items: center;
  gap: 10px;
}
.tb-left h2 {
  margin: 0;
  font-size: 18px;
  color: var(--text-1);
}

.login-guide {
  max-width: 560px;
  margin: 48px auto 0;
  text-align: center;
  padding: 40px 32px;
}
.lg-icon {
  width: 60px;
  height: 60px;
  margin: 0 auto 14px;
  border-radius: 16px;
  background: var(--primary-soft);
  display: flex;
  align-items: center;
  justify-content: center;
}
.login-guide h3 {
  margin: 0 0 8px;
  font-size: 17px;
}
.login-guide p {
  margin: 0;
  font-size: 13px;
  color: var(--text-3);
  line-height: 1.65;
}

.device-wall {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(330px, 1fr));
  gap: 14px;
}
.dev-item {
  padding: 18px 20px;
  display: flex;
  flex-direction: column;
  gap: 16px;
  transition: all 0.16s ease;
}
.dev-item:hover {
  border-color: var(--primary);
  transform: translateY(-1px);
}
.dev-item.is-offline {
  opacity: 0.68;
}
.di-head {
  display: flex;
  align-items: center;
  gap: 14px;
}
.pc-avatar {
  position: relative;
  width: 44px;
  height: 44px;
  border-radius: 11px;
  background: var(--primary-soft);
  color: var(--primary);
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}
.status-corner {
  position: absolute;
  right: -2px;
  bottom: -2px;
  width: 11px;
  height: 11px;
  border-radius: 50%;
  background: #c9cdd4;
  border: 2px solid #fff;
}
.status-corner.on {
  background: var(--primary);
}
.di-info {
  flex: 1;
  min-width: 0;
}
.di-name-row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.di-name {
  font-size: 15px;
  font-weight: 600;
  color: var(--text-1);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.os-tag {
  font-size: 11px;
  padding: 1px 7px;
  border-radius: 5px;
  background: var(--bg-soft);
  color: var(--text-2);
}
.di-meta {
  margin-top: 4px;
  font-size: 12px;
  color: var(--text-3);
  display: flex;
  gap: 6px;
}
.di-foot {
  display: flex;
  align-items: center;
  gap: 6px;
  padding-top: 12px;
  border-top: 1px solid var(--border);
}
</style>
