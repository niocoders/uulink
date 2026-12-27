<template>
  <div class="remote-home">
    <!-- 顶部未连通服务器柔和引导条 -->
    <div
      v-if="!serverConnected"
      class="server-banner"
    >
      <div class="sb-left">
        <span class="warn-dot"></span>
        <span>尚未连接到 UULink 服务端（当前地址：<b class="mono">{{ serverUrl }}</b>）</span>
      </div>
      <button
        class="btn btn-primary btn-sm"
        @click="emit('go-settings', 'server')"
      >
        前往设置填写服务器地址 →
      </button>
    </div>

    <!-- 核心双卡片区（1:1 对标 UU 远程 / ToDesk 主界面） -->
    <div class="dual-cards">
      <!-- 左卡：此设备 -->
      <section class="card local-card">
        <div class="card-head">
          <div class="ch-title">
            <span class="accent-bar"></span>
            <span>此设备</span>
          </div>
          <span
            v-if="isDesktop && hostInfo"
            class="badge"
            :class="serverConnected && hostInfo.agent_running ? 'badge-online' : 'badge-offline'"
          >
            <span
              class="dot"
              :class="serverConnected && hostInfo.agent_running ? 'dot-green' : 'dot-gray'"
            ></span>
            {{
              !serverConnected
                ? '待连接服务器'
                : hostInfo.agent_running
                  ? '允许被控中'
                  : '被控已暂停'
            }}
          </span>
          <span
            v-else
            class="badge badge-blue"
          >
            Web 控制端
          </span>
        </div>

        <template v-if="isDesktop && hostInfo">
          <div class="cred-block">
            <div class="cred-label">本机设备代码</div>
            <div class="cred-row">
              <span class="big-code mono">{{ formatDeviceCode(hostInfo.device_id) }}</span>
              <button
                class="icon-btn"
                title="复制设备代码"
                @click="copyText(hostInfo.device_id, '设备代码已复制')"
              >
                <svg
                  viewBox="0 0 24 24"
                  width="16"
                  height="16"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="2"
                >
                  <rect
                    x="9"
                    y="9"
                    width="13"
                    height="13"
                    rx="2"
                  />
                  <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
                </svg>
              </button>
            </div>
          </div>

          <div class="cred-block">
            <div class="cred-label">验证码</div>
            <div class="cred-row">
              <span class="pwd-code mono">
                {{ hidePwd ? '••••••' : hostInfo.access_password || '(免密仅限本人账号)' }}
              </span>
              <button
                class="icon-btn"
                :title="hidePwd ? '显示验证码' : '隐藏验证码'"
                @click="hidePwd = !hidePwd"
              >
                <svg
                  viewBox="0 0 24 24"
                  width="16"
                  height="16"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="2"
                >
                  <path d="M1 12s4-7 11-7 11 7 11 7-4 7-11 7-11-7-11-7z" />
                  <circle
                    cx="12"
                    cy="12"
                    r="3"
                  />
                </svg>
              </button>
              <button
                class="icon-btn"
                title="刷新随机验证码"
                @click="regeneratePwd"
              >
                <svg
                  viewBox="0 0 24 24"
                  width="16"
                  height="16"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="2"
                >
                  <path d="M23 4v6h-6M1 20v-6h6" />
                  <path d="M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15" />
                </svg>
              </button>
            </div>
          </div>

          <div class="local-foot">
            <button
              class="btn btn-sm"
              @click="copyInvite"
            >
              复制邀请口令
            </button>
            <span
              v-if="hostInfo.rdp_enabled"
              class="rdp-ready"
            >
              ✓ MSTSC 3389 就绪
            </span>
            <button
              v-else-if="hostInfo.os.toLowerCase().includes('win')"
              class="btn btn-sm"
              @click="enableLocalRdp"
            >
              开启本机 MSTSC
            </button>
          </div>
        </template>

        <div
          v-else
          class="web-host-guide"
        >
          <div class="wh-icon">
            <svg
              viewBox="0 0 24 24"
              width="28"
              height="28"
              fill="none"
              stroke="var(--primary)"
              stroke-width="1.8"
            >
              <rect
                x="2"
                y="3"
                width="20"
                height="14"
                rx="2.5"
              />
              <path d="M8 21h8M12 17v4" />
            </svg>
          </div>
          <div class="wh-title">网页免安装控制台</div>
          <p class="wh-desc">
            当前可在右侧直接输入设备代码发起<strong>网页在线远控</strong>或下载 <strong>.rdp 唤起系统 MSTSC</strong>。如需让本机被他人控制，请安装 1.9MB Windows 客户端。
          </p>
          <div class="wh-meta">
            <span>本机主机名：Web Browser</span>
          </div>
        </div>
      </section>

      <!-- 右卡：远程控制设备 -->
      <section class="card connect-card">
        <div class="card-head">
          <div class="ch-title">
            <span class="accent-bar blue"></span>
            <span>远程控制设备</span>
          </div>
          <span class="hint-tag">支持网页直控 & Windows MSTSC</span>
        </div>

        <div class="connect-form">
          <div>
            <label class="field-label">伙伴设备代码</label>
            <input
              v-model="remoteCode"
              class="input code-input mono"
              placeholder="请输入对方 8 位设备代码"
              maxlength="12"
              @keyup.enter="startWebRemote"
            />
          </div>

          <div>
            <label class="field-label">验证码（登录同一账号可免填）</label>
            <input
              v-model="remotePwd"
              type="password"
              class="input"
              placeholder="选填：对方设备的访问验证码"
              @keyup.enter="startWebRemote"
            />
          </div>

          <div class="action-buttons">
            <button
              class="btn btn-primary btn-lg"
              style="flex: 1.25"
              :disabled="!cleanRemoteCode"
              @click="startWebRemote"
            >
              <svg
                viewBox="0 0 24 24"
                width="17"
                height="17"
                fill="none"
                stroke="currentColor"
                stroke-width="2.2"
              >
                <polygon points="5 3 19 12 5 21 5 3" />
              </svg>
              <span>远程连接</span>
            </button>
            <button
              class="btn btn-mstsc btn-lg"
              style="flex: 1"
              :disabled="!cleanRemoteCode"
              @click="emit('open-mstsc', { deviceId: cleanRemoteCode, password: remotePwd })"
            >
              <span>MSTSC 连接</span>
            </button>
          </div>
        </div>
      </section>
    </div>

    <!-- 下半区：快捷画质胶囊 + 最近连接磁贴 -->
    <section class="card bottom-card">
      <div class="bc-head">
        <div class="bc-title">画质模式与最近连接</div>
        <div class="preset-pills">
          <button
            v-for="p in presets"
            :key="p.key"
            class="pill"
            :class="{ active: activePreset === p.key }"
            @click="choosePreset(p.key)"
          >
            {{ p.label }}
          </button>
        </div>
      </div>

      <div
        v-if="!recentList.length"
        class="recent-empty"
      >
        暂无历史连接记录，输入上方设备代码发起连接后将自动保存在此处
      </div>
      <div
        v-else
        class="recent-grid"
      >
        <div
          v-for="item in recentList"
          :key="item.id"
          class="recent-tile"
          @click="remoteCode = item.id"
        >
          <div class="rt-icon">
            <svg
              viewBox="0 0 24 24"
              width="18"
              height="18"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
            >
              <rect
                x="2"
                y="3"
                width="20"
                height="14"
                rx="2"
              />
              <path d="M8 21h8M12 17v4" />
            </svg>
          </div>
          <div class="rt-body">
            <div class="rt-code mono">{{ formatDeviceCode(item.id) }}</div>
            <div class="rt-links">
              <span @click.stop="quickConnectRecent(item.id)">在线连接</span>
              <i>·</i>
              <span @click.stop="emit('open-mstsc', { deviceId: item.id, password: remotePwd })">
                MSTSC
              </span>
            </div>
          </div>
          <button
            class="rt-del"
            title="移除记录"
            @click.stop="delRecent(item.id)"
          >
            ✕
          </button>
        </div>
      </div>
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import {
  addRecent,
  formatDeviceCode,
  getRecent,
  getServerBaseUrl,
  LS_DEFAULT_PRESET,
  removeRecent,
  type RecentItem,
} from '../api';
import { desktopBridge, type HostInfo } from '../tauri-bridge';

const props = defineProps<{
  serverConnected: boolean;
}>();

const emit = defineEmits<{
  (e: 'open-remote', payload: { deviceId: string; password: string; openFiles: boolean }): void;
  (e: 'open-mstsc', payload: { deviceId: string; password: string }): void;
  (e: 'go-settings', section: 'server' | 'security' | 'display' | 'about'): void;
  (e: 'toast', msg: string): void;
}>();

const isDesktop = desktopBridge.isDesktop();
const hostInfo = ref<HostInfo | null>(null);
const hidePwd = ref(true);
const remoteCode = ref('');
const remotePwd = ref('');
const recentList = ref<RecentItem[]>(getRecent());
const activePreset = ref(localStorage.getItem(LS_DEFAULT_PRESET) || 'office444');
const serverUrl = computed(() => getServerBaseUrl());

const presets = [
  { key: 'office444', label: '办公真彩 4:4:4' },
  { key: 'uhd4k', label: '4K 60帧超清' },
  { key: 'esports144', label: '144Hz 极速高刷' },
  { key: 'eco', label: '弱网流畅' },
];

const cleanRemoteCode = computed(() => remoteCode.value.replace(/\s+/g, ''));

function copyText(text: string, tip: string) {
  navigator.clipboard?.writeText(text).catch(() => {});
  emit('toast', tip);
}

function copyInvite() {
  if (!hostInfo.value) return;
  const msg = `UULink 远程协助\n设备代码：${formatDeviceCode(hostInfo.value.device_id)}\n验证码：${hostInfo.value.access_password}`;
  copyText(msg, '已复制设备代码与验证码邀请口令');
}

async function regeneratePwd() {
  if (!hostInfo.value) return;
  const chars = 'abcdefghjkmnpqrstuvwxyz23456789';
  let next = '';
  for (let i = 0; i < 6; i += 1) {
    next += chars[Math.floor(Math.random() * chars.length)];
  }
  await desktopBridge.updateAccessPassword(next);
  hostInfo.value = await desktopBridge.getHostInfo();
  hidePwd.value = false;
  emit('toast', '已生成新验证码');
}

async function enableLocalRdp() {
  try {
    const msg = await desktopBridge.enableWindowsRdp();
    emit('toast', msg);
    hostInfo.value = await desktopBridge.getHostInfo();
  } catch (e: any) {
    emit('toast', e.message || '请右键以管理员身份运行客户端后开启');
  }
}

function choosePreset(key: string) {
  activePreset.value = key;
  localStorage.setItem(LS_DEFAULT_PRESET, key);
  emit('toast', '已切换默认串流画质档位');
}

function startWebRemote() {
  const id = cleanRemoteCode.value;
  if (!id) return;
  addRecent(id);
  recentList.value = getRecent();
  emit('open-remote', { deviceId: id, password: remotePwd.value, openFiles: false });
}

function quickConnectRecent(id: string) {
  remoteCode.value = id;
  startWebRemote();
}

function delRecent(id: string) {
  removeRecent(id);
  recentList.value = getRecent();
}

let hostPollTimer: number | undefined;

async function refreshLocalHost() {
  if (!isDesktop) return;
  hostInfo.value = await desktopBridge.getHostInfo().catch(() => null);
}

watch(
  () => props.serverConnected,
  () => {
    window.setTimeout(refreshLocalHost, 350);
  }
);

onMounted(async () => {
  if (isDesktop) {
    await refreshLocalHost();
    hostPollTimer = window.setInterval(refreshLocalHost, 4000);
  }
});

onUnmounted(() => {
  if (hostPollTimer) clearInterval(hostPollTimer);
});
</script>

<style scoped>
.remote-home {
  height: 100%;
  overflow-y: auto;
  padding: 22px 26px 32px;
  display: flex;
  flex-direction: column;
  gap: 16px;
}
.server-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 16px;
  border-radius: 10px;
  background: #fff7e8;
  border: 1px solid #ffe0b2;
  font-size: 13px;
  color: #8a5300;
}
.sb-left {
  display: flex;
  align-items: center;
  gap: 8px;
}
.warn-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--warning);
}

.dual-cards {
  display: grid;
  grid-template-columns: 1fr 1.05fr;
  gap: 16px;
}
@media (max-width: 780px) {
  .dual-cards {
    grid-template-columns: 1fr;
  }
}

.local-card,
.connect-card {
  padding: 22px 24px;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  min-height: 256px;
}
.card-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 18px;
}
.ch-title {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 16px;
  font-weight: 700;
  color: var(--text-1);
}
.accent-bar {
  width: 4px;
  height: 16px;
  border-radius: 99px;
  background: var(--primary);
}
.accent-bar.blue {
  background: var(--mstsc);
}
.hint-tag {
  font-size: 11px;
  color: var(--text-3);
}

.cred-block {
  padding: 12px 14px;
  border-radius: 10px;
  background: var(--bg-soft);
  margin-bottom: 12px;
}
.cred-label {
  font-size: 12px;
  color: var(--text-3);
  margin-bottom: 4px;
}
.cred-row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.big-code {
  flex: 1;
  font-size: 27px;
  font-weight: 700;
  letter-spacing: 1.5px;
  color: var(--text-1);
  user-select: text;
}
.pwd-code {
  flex: 1;
  font-size: 20px;
  font-weight: 600;
  letter-spacing: 2px;
  color: var(--text-1);
  user-select: text;
}
.icon-btn {
  width: 30px;
  height: 30px;
  border-radius: 7px;
  border: none;
  background: #fff;
  color: var(--text-2);
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  box-shadow: 0 1px 2px rgba(16, 24, 40, 0.05);
  transition: all 0.15s ease;
}
.icon-btn:hover {
  color: var(--primary);
  background: var(--primary-soft);
}

.local-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-top: 4px;
}
.rdp-ready {
  font-size: 12px;
  font-weight: 500;
  color: var(--primary);
}

.web-host-guide {
  flex: 1;
  display: flex;
  flex-direction: column;
  justify-content: center;
  padding: 12px 6px;
}
.wh-icon {
  width: 48px;
  height: 48px;
  border-radius: 12px;
  background: var(--primary-soft);
  display: flex;
  align-items: center;
  justify-content: center;
  margin-bottom: 12px;
}
.wh-title {
  font-size: 15px;
  font-weight: 600;
  color: var(--text-1);
}
.wh-desc {
  margin: 6px 0 12px;
  font-size: 12px;
  line-height: 1.65;
  color: var(--text-2);
}
.wh-meta {
  font-size: 11px;
  color: var(--text-3);
}

.connect-form {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.code-input {
  height: 44px;
  font-size: 18px;
  font-weight: 600;
  letter-spacing: 1px;
}
.action-buttons {
  display: flex;
  gap: 10px;
  margin-top: 4px;
}

.bottom-card {
  padding: 18px 22px;
}
.bc-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  margin-bottom: 14px;
}
.bc-title {
  font-size: 14px;
  font-weight: 600;
  color: var(--text-1);
}
.preset-pills {
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
}
.pill {
  height: 28px;
  padding: 0 12px;
  border-radius: 999px;
  border: 1px solid var(--border);
  background: var(--bg-soft);
  color: var(--text-2);
  font-size: 12px;
  cursor: pointer;
  transition: all 0.15s ease;
}
.pill:hover {
  border-color: var(--primary);
  color: var(--primary);
}
.pill.active {
  background: var(--primary-soft);
  border-color: var(--primary);
  color: var(--primary);
  font-weight: 600;
}

.recent-empty {
  padding: 20px;
  text-align: center;
  color: var(--text-3);
  font-size: 12px;
  background: var(--bg-soft);
  border-radius: 8px;
}
.recent-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
  gap: 10px;
}
.recent-tile {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border-radius: 10px;
  border: 1px solid var(--border);
  background: var(--bg-soft);
  cursor: pointer;
  transition: all 0.15s ease;
}
.recent-tile:hover {
  background: #fff;
  border-color: var(--primary);
  box-shadow: var(--shadow);
}
.rt-icon {
  width: 34px;
  height: 34px;
  border-radius: 8px;
  background: #fff;
  color: var(--primary);
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}
.rt-code {
  font-size: 14px;
  font-weight: 600;
  color: var(--text-1);
}
.rt-links {
  margin-top: 2px;
  font-size: 11px;
  color: var(--primary);
  display: flex;
  gap: 5px;
}
.rt-links span:hover {
  text-decoration: underline;
}
.rt-links i {
  font-style: normal;
  color: var(--text-3);
}
.rt-del {
  margin-left: auto;
  border: none;
  background: transparent;
  color: var(--text-3);
  font-size: 12px;
  cursor: pointer;
  opacity: 0;
  transition: opacity 0.15s ease;
}
.recent-tile:hover .rt-del {
  opacity: 1;
}
.rt-del:hover {
  color: var(--danger);
}
</style>
