<template>
  <div class="dash-wrap">
    <!-- 顶部本机被控状态卡（桌面端专属） -->
    <section
      v-if="hostInfo"
      class="card host-card"
    >
      <div class="host-top">
        <div class="host-title">
          <span class="dot dot-green"></span>
          <span>本机已被托管（{{ hostInfo.hostname }} · {{ hostInfo.os }}）</span>
          <span class="badge badge-blue">{{ hostInfo.monitors.length || 1 }} 块屏幕</span>
          <span
            v-if="hostInfo.rdp_enabled"
            class="badge badge-online"
          >
            Windows RDP 3389 已就绪
          </span>
          <button
            v-else-if="hostInfo.os.toLowerCase().includes('win')"
            class="btn btn-sm"
            @click="handleEnableRdp"
          >
            🪟 一键开启本机 MSTSC (3389)
          </button>
        </div>
        <div class="host-controls">
          <button
            class="btn btn-sm"
            @click="togglePrivacy"
          >
            {{ hostInfo.privacy_active ? '👁️ 关闭隐私屏' : '🕶️ 测试隐私屏' }}
          </button>
          <button
            class="btn btn-sm"
            :class="{ 'btn-danger': hostInfo.agent_running }"
            @click="toggleAgent"
          >
            {{ hostInfo.agent_running ? '暂停被控服务' : '启动被控服务' }}
          </button>
        </div>
      </div>

      <div class="host-grid">
        <div class="code-box">
          <div class="c-label">本机设备代码</div>
          <div class="c-row">
            <span class="c-val mono">{{ formatCode(hostInfo.device_id) }}</span>
            <button
              class="btn btn-sm"
              @click="copyText(hostInfo.device_id, '设备代码已复制')"
            >
              复制
            </button>
          </div>
        </div>
        <div class="code-box">
          <div class="c-label">无人值守访问密码</div>
          <div class="c-row">
            <span class="c-val mono">{{ hidePwd ? '••••••••' : hostInfo.access_password }}</span>
            <button
              class="btn btn-sm"
              @click="hidePwd = !hidePwd"
            >
              {{ hidePwd ? '显示' : '隐藏' }}
            </button>
            <button
              class="btn btn-sm"
              @click="promptUpdatePwd"
            >
              修改
            </button>
          </div>
        </div>
      </div>
    </section>

    <!-- 快速远程连接栏（支持网页在线直连 + MSTSC 双模） -->
    <section class="card quick-card">
      <div class="q-head">
        <div>
          <h3>快速远程控制</h3>
          <p>输入任意在线设备代码，支持浏览器内直接控制或转 Windows 原生 MSTSC 极速连接</p>
        </div>
      </div>
      <div class="q-row">
        <input
          v-model="quickId"
          class="input mono"
          style="flex: 1.4; font-size: 16px; letter-spacing: 1px"
          placeholder="请输入 8 位设备代码"
          @keyup.enter="startQuickWeb"
        />
        <input
          v-model="quickPwd"
          type="password"
          class="input"
          style="flex: 1"
          placeholder="访问密码（本人设备可留空）"
          @keyup.enter="startQuickWeb"
        />
        <button
          class="btn btn-primary"
          :disabled="!quickId.trim()"
          @click="startQuickWeb"
        >
          🌐 网页在线连接
        </button>
        <button
          class="btn btn-mstsc"
          :disabled="!quickId.trim()"
          @click="openMstscModal(quickId.trim())"
        >
          🪟 MSTSC 连接
        </button>
      </div>
    </section>

    <!-- 我的设备列表（UU 远程卡片风格） -->
    <section class="devices-section">
      <div class="sec-bar">
        <div class="sec-left">
          <h3>我的设备</h3>
          <span class="badge badge-online">{{ onlineCount }} 台在线</span>
          <span class="badge badge-offline">共 {{ devices.length }} 台</span>
        </div>
        <div class="sec-right">
          <input
            v-model="keyword"
            class="input"
            style="width: 220px; height: 34px"
            placeholder="搜索设备名 / 备注 / 代码..."
          />
          <button
            class="btn btn-sm"
            @click="loadDevices"
          >
            刷新
          </button>
        </div>
      </div>

      <div
        v-if="!filteredDevices.length"
        class="card empty-box"
      >
        <div style="font-size: 15px; font-weight: 600">暂无已绑定设备</div>
        <p style="color: #64748b; font-size: 13px; margin: 8px 0 0">
          在被控电脑上安装并登录 UULink 轻量客户端，设备将自动出现在这里，支持一键网页操控或 MSTSC 直连
        </p>
      </div>

      <div
        v-else
        class="dev-grid"
      >
        <div
          v-for="dev in filteredDevices"
          :key="dev.device_id"
          class="card dev-card"
          :class="{ offline: !dev.online }"
        >
          <div class="dev-top">
            <div class="dev-icon">
              {{ dev.os.toLowerCase().includes('win') ? '🪟' : dev.os.toLowerCase().includes('mac') ? '🍎' : '🐧' }}
            </div>
            <div class="dev-meta">
              <div class="dev-name-row">
                <span class="dev-name">{{ dev.remark || dev.name }}</span>
                <span
                  class="badge"
                  :class="dev.online ? 'badge-online' : 'badge-offline'"
                >
                  <span
                    class="dot"
                    :class="dev.online ? 'dot-green' : 'dot-gray'"
                  ></span>
                  {{ dev.online ? '在线' : '离线' }}
                </span>
              </div>
              <div class="dev-sub mono">
                ID: {{ formatCode(dev.device_id) }} · {{ dev.os }}
                <template v-if="dev.monitors?.length">
                  · {{ dev.monitors[0].width }}×{{ dev.monitors[0].height }}
                  <span v-if="dev.monitors.length > 1">({{ dev.monitors.length }}屏)</span>
                </template>
              </div>
            </div>
          </div>

          <div class="dev-actions">
            <button
              class="btn btn-primary btn-sm"
              style="flex: 1"
              :disabled="!dev.online"
              @click="emit('open-remote', { deviceId: dev.device_id, password: '', openFiles: false })"
            >
              🌐 网页在线控
            </button>
            <button
              class="btn btn-mstsc btn-sm"
              style="flex: 1"
              :disabled="!dev.online"
              @click="openMstscModal(dev.device_id)"
            >
              🪟 MSTSC 极速连
            </button>
            <button
              class="btn btn-sm"
              :disabled="!dev.online"
              title="跨端文件传输"
              @click="emit('open-remote', { deviceId: dev.device_id, password: '', openFiles: true })"
            >
              📁
            </button>
            <button
              class="btn btn-sm"
              title="编辑备注"
              @click="editRemark(dev)"
            >
              ✏️
            </button>
            <button
              class="btn btn-sm btn-danger"
              title="删除记录"
              @click="deleteDevice(dev)"
            >
              🗑️
            </button>
          </div>
        </div>
      </div>
    </section>

    <!-- MSTSC (RDP 3389) 穿透连接弹窗 -->
    <div
      v-if="mstscModal.visible"
      class="modal-mask"
      @click.self="mstscModal.visible = false"
    >
      <div class="modal-box">
        <h3 style="margin: 0 0 6px">🪟 Windows MSTSC (RDP) 加密隧道已就绪</h3>
        <p style="margin: 0 0 16px; font-size: 12px; color: #94a3b8">
          已为设备 <b class="mono">{{ mstscModal.deviceId }}</b> 开辟专属加密转发通道，使用微软原生远程桌面协议可获得 4:4:4 矢量清晰度与极低延迟。
        </p>

        <div
          v-if="mstscModal.loading"
          style="padding: 24px 0; text-align: center; color: #94a3b8"
        >
          正在为目标主机分配专属 RDP 穿透端口...
        </div>
        <div
          v-else-if="mstscModal.error"
          style="color: #fca5a5; font-size: 13px; margin-bottom: 16px"
        >
          {{ mstscModal.error }}
        </div>
        <template v-else>
          <div class="rdp-info-box">
            <div class="r-row">
              <span>连接地址</span>
              <b class="mono">{{ mstscModal.address }}</b>
            </div>
            <div class="r-row">
              <span>命令行直连</span>
              <code class="mono">{{ mstscModal.mstscCmd }}</code>
            </div>
          </div>

          <div style="display: flex; gap: 10px; flex-wrap: wrap; margin-top: 16px">
            <button
              v-if="isDesktop"
              class="btn btn-primary"
              style="flex: 1"
              @click="handleLaunchLocalMstsc"
            >
              🚀 立即拉起本机 mstsc.exe
            </button>
            <a
              :href="mstscModal.downloadUrl"
              class="btn btn-mstsc"
              style="flex: 1; text-decoration: none"
              download
            >
              ⬇️ 下载 .rdp 文件（双击直连）
            </a>
            <button
              class="btn"
              @click="copyText(mstscModal.mstscCmd, '已复制 mstsc 命令')"
            >
              复制命令
            </button>
          </div>
          <p style="margin: 12px 0 0; font-size: 11px; color: #64748b">
            提示：请确保云服务器安全组已放行 13389–13489 TCP 端口，且被控 Windows 已开启系统远程桌面。
          </p>
        </template>

        <div style="margin-top: 18px; text-align: right">
          <button
            class="btn btn-sm"
            @click="mstscModal.visible = false"
          >
            关闭
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref } from 'vue';
import {
  apiRequest,
  getServerBaseUrl,
  getToken,
  type DeviceItem,
} from '../api';
import { desktopBridge, type HostInfo } from '../tauri-bridge';

const emit = defineEmits<{
  (e: 'open-remote', payload: { deviceId: string; password: string; openFiles: boolean }): void;
  (e: 'toast', msg: string): void;
}>();

const isDesktop = desktopBridge.isDesktop();
const hostInfo = ref<HostInfo | null>(null);
const hidePwd = ref(true);
const devices = ref<DeviceItem[]>([]);
const keyword = ref('');
const quickId = ref('');
const quickPwd = ref('');
let pollTimer: number | undefined;

const mstscModal = reactive({
  visible: false,
  loading: false,
  error: '',
  deviceId: '',
  address: '',
  mstscCmd: '',
  downloadUrl: '',
});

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

function formatCode(id: string) {
  return id.length === 8 ? `${id.slice(0, 4)} ${id.slice(4)}` : id;
}

function copyText(text: string, tip: string) {
  navigator.clipboard?.writeText(text).catch(() => {});
  emit('toast', tip);
}

async function loadDevices() {
  try {
    const res = await apiRequest<{ devices: DeviceItem[] }>('/api/devices');
    devices.value = res.devices || [];
  } catch {
    // ignore background refresh error
  }
}

async function refreshHostInfo() {
  if (!isDesktop) return;
  try {
    hostInfo.value = await desktopBridge.getHostInfo();
  } catch {
    hostInfo.value = null;
  }
}

async function toggleAgent() {
  if (!hostInfo.value) return;
  if (hostInfo.value.agent_running) {
    await desktopBridge.stopHostAgent();
    emit('toast', '已暂停本机被控服务');
  } else {
    await desktopBridge.startHostAgent({
      serverUrl: getServerBaseUrl(),
      token: getToken(),
      accessPassword: hostInfo.value.access_password,
    });
    emit('toast', '本机被控服务已启动');
  }
  await refreshHostInfo();
  await loadDevices();
}

async function togglePrivacy() {
  if (!hostInfo.value) return;
  const next = !hostInfo.value.privacy_active;
  await desktopBridge.setPrivacyScreen(next);
  await refreshHostInfo();
  emit('toast', next ? '隐私屏防窥遮罩已开启' : '隐私屏已关闭');
}

async function handleEnableRdp() {
  try {
    const msg = await desktopBridge.enableWindowsRdp();
    emit('toast', msg);
    await refreshHostInfo();
  } catch (e: any) {
    emit('toast', e.message || '开启 RDP 失败，请以管理员身份运行客户端');
  }
}

async function promptUpdatePwd() {
  if (!hostInfo.value) return;
  const next = window.prompt('请输入新的无人值守访问密码（留空则仅允许本人账号免密直连）', hostInfo.value.access_password);
  if (next === null) return;
  await desktopBridge.updateAccessPassword(next.trim());
  await refreshHostInfo();
  emit('toast', '访问密码已更新');
}

function startQuickWeb() {
  const id = quickId.value.replace(/\s+/g, '');
  if (!id) return;
  emit('open-remote', { deviceId: id, password: quickPwd.value, openFiles: false });
}

async function openMstscModal(deviceId: string) {
  mstscModal.visible = true;
  mstscModal.loading = true;
  mstscModal.error = '';
  mstscModal.deviceId = deviceId;
  try {
    const publicHost = new URL(getServerBaseUrl()).hostname;
    const res = await apiRequest(`/api/devices/${encodeURIComponent(deviceId)}/rdp-tunnel`, {
      method: 'POST',
      body: JSON.stringify({ public_host: publicHost, target_port: 3389 }),
    });
    mstscModal.address = res.address;
    mstscModal.mstscCmd = res.mstsc_cmd;
    mstscModal.downloadUrl = `${getServerBaseUrl()}${res.rdp_download_url}`;
  } catch (e: any) {
    mstscModal.error = e.message || '建立 MSTSC 隧道失败';
  } finally {
    mstscModal.loading = false;
  }
}

async function handleLaunchLocalMstsc() {
  try {
    const msg = await desktopBridge.launchMstsc(mstscModal.address);
    emit('toast', msg);
  } catch (e: any) {
    emit('toast', e.message || '拉起 mstsc 失败');
  }
}

async function editRemark(dev: DeviceItem) {
  const next = window.prompt('请输入设备备注名（如：公司主力机 / 家里4090）', dev.remark || dev.name);
  if (next === null) return;
  await apiRequest(`/api/devices/${encodeURIComponent(dev.device_id)}`, {
    method: 'PATCH',
    body: JSON.stringify({ remark: next.trim() }),
  });
  emit('toast', '备注已保存');
  await loadDevices();
}

async function deleteDevice(dev: DeviceItem) {
  if (!window.confirm(`确认移除设备 ${dev.remark || dev.name} (${dev.device_id})？`)) return;
  await apiRequest(`/api/devices/${encodeURIComponent(dev.device_id)}`, { method: 'DELETE' });
  emit('toast', '设备已移除');
  await loadDevices();
}

onMounted(async () => {
  await refreshHostInfo();
  await loadDevices();
  pollTimer = window.setInterval(loadDevices, 8000);
});

onUnmounted(() => {
  if (pollTimer) clearInterval(pollTimer);
});
</script>

<style scoped>
.dash-wrap {
  height: 100%;
  overflow-y: auto;
  padding: 24px 28px 36px;
  display: flex;
  flex-direction: column;
  gap: 18px;
}
.host-card {
  border-color: rgba(59, 130, 246, 0.3);
}
.host-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  margin-bottom: 14px;
}
.host-title {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
  font-weight: 600;
  flex-wrap: wrap;
}
.host-controls {
  display: flex;
  gap: 8px;
}
.host-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 14px;
}
@media (max-width: 720px) {
  .host-grid {
    grid-template-columns: 1fr;
  }
}
.code-box {
  background: rgba(9, 13, 22, 0.7);
  border: 1px solid var(--border);
  border-radius: 12px;
  padding: 12px 16px;
}
.c-label {
  font-size: 11px;
  color: #64748b;
  margin-bottom: 6px;
}
.c-row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.c-val {
  font-size: 22px;
  font-weight: 700;
  letter-spacing: 2px;
  flex: 1;
}
.quick-card h3 {
  margin: 0;
  font-size: 15px;
}
.quick-card p {
  margin: 4px 0 12px;
  font-size: 12px;
  color: #94a3b8;
}
.q-row {
  display: flex;
  gap: 10px;
  flex-wrap: wrap;
}
.sec-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  margin-bottom: 12px;
}
.sec-left,
.sec-right {
  display: flex;
  align-items: center;
  gap: 8px;
}
.sec-left h3 {
  margin: 0;
  font-size: 16px;
}
.dev-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
  gap: 14px;
}
.dev-card {
  display: flex;
  flex-direction: column;
  gap: 14px;
  transition: border-color 0.16s ease, transform 0.16s ease;
}
.dev-card:hover {
  border-color: rgba(59, 130, 246, 0.45);
  transform: translateY(-1px);
}
.dev-card.offline {
  opacity: 0.65;
}
.dev-top {
  display: flex;
  align-items: center;
  gap: 12px;
}
.dev-icon {
  width: 42px;
  height: 42px;
  border-radius: 12px;
  background: rgba(59, 130, 246, 0.14);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 20px;
  flex-shrink: 0;
}
.dev-meta {
  flex: 1;
  min-width: 0;
}
.dev-name-row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.dev-name {
  font-size: 14px;
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.dev-sub {
  margin-top: 4px;
  font-size: 12px;
  color: #94a3b8;
}
.dev-actions {
  display: flex;
  gap: 6px;
}
.empty-box {
  text-align: center;
  padding: 40px 20px;
}
.rdp-info-box {
  background: #090d16;
  border: 1px solid var(--border);
  border-radius: 12px;
  padding: 12px 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.r-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  font-size: 13px;
}
.r-row span {
  color: #94a3b8;
}
.r-row code {
  background: rgba(59, 130, 246, 0.16);
  color: #60a5fa;
  padding: 2px 8px;
  border-radius: 6px;
}
</style>
