<template>
  <div
    ref="rootRef"
    class="session-root"
  >
    <!-- UU 远程风格顶部居中毛玻璃悬浮 HUD -->
    <div
      class="hud-wrap"
      :class="{ collapsed: hudCollapsed }"
    >
      <div
        v-if="hudCollapsed"
        class="hud-handle"
        @click="hudCollapsed = false"
      >
        <span
          class="dot"
          :style="{ background: rttColor }"
        ></span>
        <span class="mono">{{ rttMs }}ms · {{ fps }}FPS</span>
        <span>展开工具栏 ▾</span>
      </div>

      <div
        v-else
        class="hud-bar"
      >
        <div class="hud-metric">
          <span
            class="dot"
            :style="{ background: rttColor }"
          ></span>
          <span class="mono">{{ rttMs }}ms</span>
          <span class="sep">|</span>
          <span class="mono">{{ fps }} FPS</span>
          <span class="sep">|</span>
          <span class="mono">{{ canvasW }}×{{ canvasH }}</span>
        </div>

        <!-- 多屏切换 -->
        <select
          v-if="monitors.length > 1"
          v-model.number="currentMonitor"
          class="hud-select"
          @change="pushQualityConfig"
        >
          <option
            v-for="m in monitors"
            :key="m.id"
            :value="m.id"
          >
            🖥️ {{ m.name }} ({{ m.width }}×{{ m.height }})
          </option>
        </select>

        <!-- 画质档位（对标 UU 远程：办公真彩/4K超清/144Hz极速/弱网） -->
        <select
          v-model="qualityPreset"
          class="hud-select"
          @change="applyPreset"
        >
          <option value="office444">🎨 办公真彩 4:4:4 (60fps)</option>
          <option value="uhd4k">✨ 4K 超清原画 (60fps)</option>
          <option value="esports144">⚡ 极速高刷 (120/144fps)</option>
          <option value="eco">📶 弱网省流 (30fps)</option>
        </select>

        <button
          class="hud-btn"
          :class="{ active: privacyOn }"
          title="隐私屏：隐藏被控主机物理显示器防窥"
          @click="togglePrivacy"
        >
          🕶️ {{ privacyOn ? '隐私屏开' : '隐私屏' }}
        </button>

        <button
          class="hud-btn"
          :class="{ active: showFiles }"
          @click="toggleFilesDrawer"
        >
          📁 文件
        </button>

        <button
          class="hud-btn"
          @click="syncClipboard"
        >
          📋 剪贴板
        </button>

        <button
          class="hud-btn"
          @click="showShortcuts = !showShortcuts"
        >
          ⌨️ 组合键
        </button>

        <button
          class="hud-btn"
          @click="toggleFullscreen"
        >
          {{ isFullscreen ? '退出全屏' : '⛶ 全屏' }}
        </button>

        <button
          class="hud-btn"
          title="收起悬浮栏"
          @click="hudCollapsed = true"
        >
          ▴
        </button>

        <button
          class="hud-btn danger"
          @click="emit('close')"
        >
          断开
        </button>
      </div>

      <!-- 快捷组合键弹出条 -->
      <div
        v-if="showShortcuts && !hudCollapsed"
        class="shortcut-pop"
      >
        <button
          class="hud-btn"
          @click="sendCombo(['Control', 'Shift', 'Escape'])"
        >
          Ctrl+Shift+Esc (任务管理器)
        </button>
        <button
          class="hud-btn"
          @click="sendCombo(['Alt', 'Tab'])"
        >
          Alt+Tab (切窗口)
        </button>
        <button
          class="hud-btn"
          @click="sendCombo(['Meta', 'd'])"
        >
          Win+D (显示桌面)
        </button>
        <button
          class="hud-btn"
          @click="sendCombo(['Meta', 'l'])"
        >
          Win+L (锁屏)
        </button>
      </div>
    </div>

    <!-- 远程高速渲染画布 -->
    <div class="stage">
      <canvas
        ref="canvasRef"
        class="remote-canvas"
        tabindex="0"
        @mousemove="onMouseMove"
        @mousedown="onMouseDown"
        @mouseup="onMouseUp"
        @wheel.prevent="onWheel"
        @contextmenu.prevent
        @keydown.prevent="onKeyDown"
        @keyup.prevent="onKeyUp"
      ></canvas>

      <div
        v-if="connecting || statusText"
        class="overlay-msg"
      >
        <div class="spinner"></div>
        <div>{{ statusText || '正在建立低延迟加密远程通道...' }}</div>
        <button
          class="btn btn-sm"
          style="margin-top: 12px"
          @click="emit('close')"
        >
          返回设备列表
        </button>
      </div>
    </div>

    <!-- 跨端文件传输侧滑抽屉 -->
    <aside
      v-if="showFiles"
      class="file-drawer"
    >
      <div class="drawer-head">
        <strong>📁 跨端文件传输</strong>
        <button
          class="btn btn-sm"
          @click="showFiles = false"
        >
          关闭
        </button>
      </div>
      <div class="drawer-path">
        <input
          v-model="remoteDir"
          class="input"
          style="height: 32px"
          @keyup.enter="requestFileList(remoteDir)"
        />
        <button
          class="btn btn-sm"
          @click="requestFileList(remoteDir)"
        >
          进入
        </button>
        <label class="btn btn-primary btn-sm">
          上传
          <input
            type="file"
            style="display: none"
            @change="handleUploadFile"
          />
        </label>
      </div>
      <div class="file-list">
        <div
          v-for="f in fileItems"
          :key="f.path"
          class="file-row"
        >
          <span
            class="f-name"
            @click="f.is_dir ? requestFileList(f.path) : downloadRemoteFile(f.path)"
          >
            {{ f.is_dir ? '📂' : '📄' }} {{ f.name }}
          </span>
          <span class="f-size mono">
            {{ f.is_dir ? '目录' : formatBytes(f.size) }}
          </span>
        </div>
        <div
          v-if="!fileItems.length"
          style="padding: 20px; text-align: center; color: #64748b; font-size: 12px"
        >
          点击「进入」加载远程主机目录
        </div>
      </div>
    </aside>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { getToken, getWsBaseUrl } from '../api';

const props = defineProps<{
  deviceId: string;
  password: string;
  openFiles?: boolean;
}>();

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'toast', msg: string): void;
}>();

interface MonitorItem {
  id: number;
  name: string;
  width: number;
  height: number;
}
interface RemoteFileItem {
  name: string;
  path: string;
  is_dir: boolean;
  size: number;
}

const rootRef = ref<HTMLElement | null>(null);
const canvasRef = ref<HTMLCanvasElement | null>(null);
const connecting = ref(true);
const statusText = ref('正在连接远程主机...');
const hudCollapsed = ref(false);
const showShortcuts = ref(false);
const showFiles = ref(Boolean(props.openFiles));
const isFullscreen = ref(false);
const privacyOn = ref(false);

const monitors = ref<MonitorItem[]>([]);
const currentMonitor = ref(0);
const qualityPreset = ref('office444');
const rttMs = ref(0);
const fps = ref(0);
const canvasW = ref(1920);
const canvasH = ref(1080);

const remoteDir = ref('.');
const fileItems = ref<RemoteFileItem[]>([]);

let ws: WebSocket | null = null;
let pingTimer: number | undefined;
let fpsCounter = 0;
let fpsTimer: number | undefined;
let lastMoveTs = 0;
let rendering = false;

const rttColor = computed(() => {
  if (rttMs.value <= 0) return '#64748b';
  if (rttMs.value < 40) return '#22c55e';
  if (rttMs.value < 100) return '#f59e0b';
  return '#ef4444';
});

function sendJson(obj: Record<string, unknown>) {
  if (ws && ws.readyState === WebSocket.OPEN) {
    ws.send(JSON.stringify(obj));
  }
}

function getNormCoords(e: MouseEvent) {
  const canvas = canvasRef.value;
  if (!canvas) return { x: 0, y: 0 };
  const rect = canvas.getBoundingClientRect();
  const x = Math.max(0, Math.min(1, (e.clientX - rect.left) / Math.max(1, rect.width)));
  const y = Math.max(0, Math.min(1, (e.clientY - rect.top) / Math.max(1, rect.height)));
  return { x, y };
}

function onMouseMove(e: MouseEvent) {
  const now = performance.now();
  if (now - lastMoveTs < 12) return;
  lastMoveTs = now;
  const { x, y } = getNormCoords(e);
  sendJson({ type: 'mouse_move', x, y, monitor: currentMonitor.value });
}

function mapButton(btn: number): string {
  if (btn === 2) return 'right';
  if (btn === 1) return 'middle';
  return 'left';
}

function onMouseDown(e: MouseEvent) {
  canvasRef.value?.focus();
  const { x, y } = getNormCoords(e);
  sendJson({ type: 'mouse_down', x, y, button: mapButton(e.button), monitor: currentMonitor.value });
}

function onMouseUp(e: MouseEvent) {
  const { x, y } = getNormCoords(e);
  sendJson({ type: 'mouse_up', x, y, button: mapButton(e.button), monitor: currentMonitor.value });
}

function onWheel(e: WheelEvent) {
  sendJson({ type: 'mouse_wheel', dx: Math.round(e.deltaX), dy: Math.round(e.deltaY) });
}

function onKeyDown(e: KeyboardEvent) {
  sendJson({ type: 'key_down', key: e.key, code: e.code });
}

function onKeyUp(e: KeyboardEvent) {
  sendJson({ type: 'key_up', key: e.key, code: e.code });
}

function sendCombo(keys: string[]) {
  sendJson({ type: 'key_combo', keys });
  showShortcuts.value = false;
}

function applyPreset() {
  pushQualityConfig();
  emit('toast', '画质与帧率策略已实时下发');
}

function pushQualityConfig() {
  const map: Record<string, { fps: number; quality: number; scale: number }> = {
    office444: { fps: 60, quality: 88, scale: 1.0 },
    uhd4k: { fps: 60, quality: 95, scale: 1.0 },
    esports144: { fps: 120, quality: 78, scale: 1.0 },
    eco: { fps: 30, quality: 55, scale: 0.75 },
  };
  const cfg = map[qualityPreset.value] || map.office444;
  sendJson({
    type: 'stream_config',
    monitor: currentMonitor.value,
    fps: cfg.fps,
    quality: cfg.quality,
    scale: cfg.scale,
  });
}

function togglePrivacy() {
  privacyOn.value = !privacyOn.value;
  sendJson({ type: 'privacy_screen', enabled: privacyOn.value });
  emit('toast', privacyOn.value ? '已请求开启被控端隐私屏' : '已关闭被控端隐私屏');
}

async function syncClipboard() {
  try {
    const text = await navigator.clipboard.readText();
    if (text) {
      sendJson({ type: 'clipboard_set', text });
      emit('toast', '已将本地剪贴板发送到远程主机');
    } else {
      sendJson({ type: 'clipboard_get' });
    }
  } catch {
    sendJson({ type: 'clipboard_get' });
  }
}

function toggleFilesDrawer() {
  showFiles.value = !showFiles.value;
  if (showFiles.value) {
    requestFileList(remoteDir.value);
  }
}

function requestFileList(dir: string) {
  remoteDir.value = dir;
  sendJson({ type: 'file_list', path: dir });
}

function downloadRemoteFile(path: string) {
  sendJson({ type: 'file_download', path });
  emit('toast', '正在从远程主机拉取文件...');
}

function handleUploadFile(e: Event) {
  const input = e.target as HTMLInputElement;
  const file = input.files?.[0];
  if (!file) return;
  const reader = new FileReader();
  reader.onload = () => {
    const b64 = String(reader.result || '').split(',')[1] || '';
    sendJson({
      type: 'file_upload',
      dir: remoteDir.value,
      name: file.name,
      content_base64: b64,
    });
    emit('toast', `正在上传 ${file.name} ...`);
  };
  reader.readAsDataURL(file);
  input.value = '';
}

function formatBytes(n: number) {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}

function toggleFullscreen() {
  if (!document.fullscreenElement) {
    rootRef.value?.requestFullscreen?.().then(() => {
      isFullscreen.value = true;
    }).catch(() => {});
  } else {
    document.exitFullscreen?.().then(() => {
      isFullscreen.value = false;
    }).catch(() => {});
  }
}

async function renderFrame(blob: Blob) {
  if (rendering) return;
  rendering = true;
  try {
    const bmp = await createImageBitmap(blob);
    const canvas = canvasRef.value;
    if (canvas) {
      if (canvas.width !== bmp.width || canvas.height !== bmp.height) {
        canvas.width = bmp.width;
        canvas.height = bmp.height;
        canvasW.value = bmp.width;
        canvasH.value = bmp.height;
      }
      const ctx = canvas.getContext('2d');
      ctx?.drawImage(bmp, 0, 0);
      connecting.value = false;
      statusText.value = '';
      fpsCounter += 1;
    }
    bmp.close();
  } catch {
    // skip corrupt frame
  } finally {
    rendering = false;
  }
}

onMounted(() => {
  const qs = new URLSearchParams();
  const tok = getToken();
  if (tok) qs.set('token', tok);
  if (props.password) qs.set('password', props.password);

  const url = `${getWsBaseUrl()}/ws/control/${encodeURIComponent(props.deviceId)}?${qs.toString()}`;
  ws = new WebSocket(url);
  ws.binaryType = 'blob';

  ws.onopen = () => {
    pingTimer = window.setInterval(() => {
      sendJson({ type: 'ping', ts: Date.now() });
    }, 2000);
    fpsTimer = window.setInterval(() => {
      fps.value = fpsCounter;
      fpsCounter = 0;
    }, 1000);
  };

  ws.onmessage = (ev) => {
    if (ev.data instanceof Blob) {
      renderFrame(ev.data);
      return;
    }
    try {
      const msg = JSON.parse(String(ev.data));
      if (msg.type === 'pong') {
        rttMs.value = Math.max(1, Date.now() - Number(msg.ts || Date.now()));
      } else if (msg.type === 'session_ready') {
        monitors.value = msg.monitors || [];
        statusText.value = '已握手，等待远程画面首帧...';
        pushQualityConfig();
        if (props.openFiles) requestFileList('.');
      } else if (msg.type === 'monitors') {
        monitors.value = msg.monitors || [];
      } else if (msg.type === 'file_list_res') {
        remoteDir.value = msg.path || remoteDir.value;
        fileItems.value = msg.items || [];
      } else if (msg.type === 'file_upload_res') {
        emit('toast', msg.ok ? '文件上传成功' : `上传失败: ${msg.error}`);
        requestFileList(remoteDir.value);
      } else if (msg.type === 'file_download_res') {
        if (msg.ok && msg.content_base64) {
          const bin = atob(msg.content_base64);
          const arr = new Uint8Array(bin.length);
          for (let i = 0; i < bin.length; i += 1) arr[i] = bin.charCodeAt(i);
          const urlObj = URL.createObjectURL(new Blob([arr]));
          const a = document.createElement('a');
          a.href = urlObj;
          a.download = msg.name || 'download.bin';
          a.click();
          URL.revokeObjectURL(urlObj);
        } else {
          emit('toast', `下载失败: ${msg.error || '未知错误'}`);
        }
      } else if (msg.type === 'clipboard_data' && msg.text) {
        navigator.clipboard?.writeText(msg.text).catch(() => {});
        emit('toast', '已拉取远程剪贴板到本地');
      } else if (msg.type === 'error' || msg.type === 'host_offline') {
        statusText.value = msg.message || '远程主机已断开连接';
        connecting.value = true;
      }
    } catch {
      // ignore
    }
  };

  ws.onerror = () => {
    statusText.value = '连接中断，请检查网络或服务器状态';
    connecting.value = true;
  };
});

onUnmounted(() => {
  if (pingTimer) clearInterval(pingTimer);
  if (fpsTimer) clearInterval(fpsTimer);
  if (ws) ws.close();
});
</script>

<style scoped>
.session-root {
  position: fixed;
  inset: 0;
  z-index: 1500;
  background: #04070e;
  display: flex;
  flex-direction: column;
}
.hud-wrap {
  position: fixed;
  top: 10px;
  left: 50%;
  transform: translateX(-50%);
  z-index: 1600;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
}
.hud-handle,
.hud-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 5px 12px;
  border-radius: 999px;
  background: rgba(15, 23, 42, 0.86);
  backdrop-filter: blur(16px);
  border: 1px solid rgba(148, 163, 184, 0.25);
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.5);
  font-size: 12px;
  color: #e2e8f0;
}
.hud-handle {
  cursor: pointer;
}
.hud-metric {
  display: flex;
  align-items: center;
  gap: 6px;
  padding-right: 6px;
}
.sep {
  color: #475569;
}
.hud-select {
  height: 26px;
  border-radius: 999px;
  background: rgba(30, 41, 59, 0.9);
  border: 1px solid rgba(148, 163, 184, 0.2);
  color: #f1f5f9;
  font-size: 11px;
  padding: 0 8px;
  outline: none;
}
.hud-btn {
  height: 26px;
  padding: 0 10px;
  border-radius: 999px;
  border: none;
  background: rgba(51, 65, 85, 0.6);
  color: #f1f5f9;
  font-size: 11px;
  cursor: pointer;
}
.hud-btn:hover {
  background: rgba(59, 130, 246, 0.5);
}
.hud-btn.active {
  background: #3b82f6;
}
.hud-btn.danger {
  background: rgba(239, 68, 68, 0.85);
}
.shortcut-pop {
  display: flex;
  gap: 6px;
  padding: 8px 10px;
  border-radius: 12px;
  background: rgba(15, 23, 42, 0.94);
  border: 1px solid rgba(148, 163, 184, 0.22);
}
.stage {
  flex: 1;
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  position: relative;
  overflow: hidden;
}
.remote-canvas {
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
  outline: none;
  cursor: default;
}
.overlay-msg {
  position: absolute;
  inset: 0;
  background: rgba(4, 7, 14, 0.86);
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  color: #cbd5e1;
  font-size: 14px;
}
.spinner {
  width: 34px;
  height: 34px;
  border-radius: 50%;
  border: 3px solid rgba(59, 130, 246, 0.25);
  border-top-color: #3b82f6;
  animation: spin 0.8s linear infinite;
}
@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
.file-drawer {
  position: fixed;
  top: 60px;
  right: 16px;
  bottom: 16px;
  width: 360px;
  max-width: 92vw;
  z-index: 1650;
  background: rgba(16, 23, 39, 0.96);
  backdrop-filter: blur(18px);
  border: 1px solid rgba(148, 163, 184, 0.22);
  border-radius: 14px;
  padding: 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.drawer-head,
.drawer-path {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}
.file-list {
  flex: 1;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.file-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 7px 10px;
  border-radius: 8px;
  background: rgba(9, 13, 22, 0.55);
  font-size: 12px;
}
.f-name {
  cursor: pointer;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  flex: 1;
}
.f-name:hover {
  color: #60a5fa;
}
.f-size {
  color: #64748b;
  font-size: 11px;
  margin-left: 8px;
}
</style>
