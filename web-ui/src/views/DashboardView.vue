<template>
  <div class="remote-home">
    <header class="workspace-header">
      <div>
        <p class="workspace-kicker">UULink / 工作台</p>
        <h1 class="workspace-heading">远程控制</h1>
        <p class="workspace-subtitle">访问你有权控制的设备，或在本机授权接收远程连接。</p>
      </div>
      <button class="btn" @click="emit('go-settings','display')">画质设置</button>
    </header>
    <!-- 顶部未连通服务器柔和引导条 -->
    <div
      v-if="!serverConnected"
      class="server-banner"
    >
      <div class="sb-left">
        <span class="warn-dot"></span>
        <span><strong>尚未连接服务器</strong><small class="mono">{{ serverUrl }}</small></span>
      </div>
      <button
        class="btn btn-primary btn-sm"
        @click="emit('go-settings', 'server')"
      >
        配置服务器
      </button>
    </div>

    <!-- 核心双卡片区：左侧本机信息，右侧发起远程连接 -->
    <div class="dual-cards">
      <!-- 左卡：此设备 -->
      <section class="card local-card">
        <div class="card-head">
          <div class="ch-title">
            <span class="accent-bar"></span>
            <span>{{ isDesktop ? "本机设备" : "当前控制端" }}</span>
          </div>
          <span
            v-if="isDesktop && hostInfo"
            class="badge"
            :class="hostInfo.agent_connected ? 'badge-online' : 'badge-offline'"
          >
            <span
              class="dot"
              :class="hostInfo.agent_connected ? 'dot-green' : 'dot-gray'"
            ></span>
            {{
              hostInfo.active_viewers>0 ? '正在被控'
                : hostInfo.agent_connected ? '允许被控中'
                : hostInfo.agent_running ? '被控连接中' : '被控已暂停'
            }}
          </span>
          <span
            v-else
            class="badge badge-blue"
          >
            {{ androidShell ? 'Android 控制端' : 'Web 控制端' }}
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
            <div class="cred-label">访问策略</div>
            <div class="cred-row">仅设备所属账号可控制</div>
          </div>
          <div class="local-foot">
            <button class="btn btn-sm" :class="hostInfo.agent_running?'btn-danger':'btn-primary'" @click="toggleLocalHost">{{hostInfo.agent_running?'暂停本机被控':'开启本机被控'}}</button>
            <button
              class="btn btn-sm"
              @click="copyInvite" title="复制设备信息"
            >
              复制信息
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
              开启 MSTSC
            </button>
          </div>
        </template>

        <div v-else-if="isDesktop" class="web-host-guide" role="status">
          <div class="wh-title">正在读取本机设备信息</div>
          <p class="wh-desc">本机状态尚未确认。若一直未显示，请重新打开客户端。</p>
        </div>
        <div v-else class="web-host-guide">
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
          <div class="wh-title">{{ androidShell ? 'Android 移动控制台' : '网页免安装控制台' }}</div>
          <p class="wh-desc" v-if="androidShell">登录设备所属账号后，可发起网页远控。当前仅支持控制电脑，不支持手机被控或 MSTSC。</p>
          <p class="wh-desc" v-else>登录设备所属账号后，可发起网页远控。RDP 须由管理员在可信内网配置；跨账号控制须单独授权。</p>
          <div class="wh-meta">
            <span>{{ androidShell ? 'Android · 仅控制端' : '浏览器 · 仅控制端' }}</span>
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
          <span class="hint-tag">{{androidShell?'网页直控':'网页 / MSTSC'}}</span>
        </div>

        <div class="connect-form">
          <div>
            <label class="field-label" for="remote-device-code">对方设备代码</label>
            <input
              v-model="remoteCode"
              id="remote-device-code"
              autocomplete="off"
              class="input code-input mono"
              placeholder="请输入对方 8 位设备代码"
              maxlength="12"
              @keyup.enter="startWebRemote"
            />
          </div>

          <div class="connect-note">仅能连接登录账号所属、已授权的设备。跨账号远控暂不支持。</div>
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
              <span>发起远控</span>
            </button>
            <button
              v-if="!androidShell"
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
        <div><h2 class="bc-title">最近连接</h2><p class="workspace-subtitle">快速连接历史设备</p></div>
        <div class="preset-pills" aria-label="默认画质模式">
          <button
            v-for="p in presets"
            :key="p.key"
            class="pill"
            :class="{ active: activePreset === p.key }"
            :aria-pressed="activePreset === p.key"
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
        <svg viewBox="0 0 40 40" width="37" height="37" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><rect x="7" y="8" width="26" height="18" rx="3"/><path d="M14 32h12M20 26v6M17 16h6M20 13v6"/></svg>
        <strong>暂无历史连接</strong>
        <span>输入上方设备代码，开始你的第一次连接。</span>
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
              <button class="recent-link" @click.stop="quickConnectRecent(item.id)">在线连接</button>
              <i v-if="!androidShell">·</i>
              <button class="recent-link" v-if="!androidShell" @click.stop="emit('open-mstsc', { deviceId: item.id, password: remotePwd })">MSTSC</button>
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
  insecureHttpApproved,
  getToken,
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
const androidShell=navigator.userAgent.includes('UULinkAndroidController/');
const hostInfo = ref<HostInfo | null>(null);
const hidePwd = ref(true);
const remoteCode = ref('');
const remotePwd = ref('');
const recentList = ref<RecentItem[]>(getRecent());
const activePreset = ref(localStorage.getItem(LS_DEFAULT_PRESET) || 'server_default');
const serverUrl = computed(() => getServerBaseUrl());

const presets = [
  { key: 'server_default', label: '服务端默认' },
  { key: 'office444', label: '办公高画质' },
  { key: 'uhd4k', label: '原始分辨率' },
  { key: 'esports144', label: '高帧率目标' },
  { key: 'eco', label: '弱网流畅' },
];

const cleanRemoteCode = computed(() => remoteCode.value.replace(/\s+/g, ''));

function copyText(text: string, tip: string) {
  if (!navigator.clipboard) { emit('toast', '当前环境无法自动复制，请手动复制设备代码'); return; }
  navigator.clipboard.writeText(text).then(() => emit('toast', tip)).catch(() => emit('toast', '复制失败，请手动复制设备代码'));
}

function copyInvite() {
  if (!hostInfo.value) return;
  const msg = `UULink 远程协助\n设备代码：${formatDeviceCode(hostInfo.value.device_id)}\n访问策略：设备所属账号`;
  copyText(msg, '已复制设备信息');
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

async function toggleLocalHost(){
  if(!hostInfo.value)return;
  try{
    if(hostInfo.value.agent_running){await desktopBridge.stopHostAgent();emit('toast','已暂停本机被控');}
    else{
      if(!getToken()){emit('toast','请先登录设备所属账号');return;}
      if(!window.confirm('允许当前账号在本次应用运行期间控制本机？远控开始时会显示本机提示，可随时暂停或完全退出。'))return;
      await desktopBridge.startHostAgent({serverUrl:getServerBaseUrl(),token:getToken(),accessPassword:'',confirmed:true,allowInsecureHttp:insecureHttpApproved(getServerBaseUrl())});emit('toast','已授权本机被控，正在连接');
    }
  }catch(e){emit('toast',String(e));}finally{await refreshLocalHost();}
}

async function enableLocalRdp() {
  if(!window.confirm('开启 Windows 自带 RDP 服务？请仅在可信内网使用，并检查防火墙。'))return;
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

.remote-home { padding: 26px 28px 36px; gap: 20px; }
.dual-cards { gap: 18px; grid-template-columns: repeat(2,minmax(0,1fr)); }
.local-card,.connect-card { min-height: 272px; padding: 23px; }
.connect-card { border-top: 3px solid var(--primary); }
.card-head { align-items: flex-start; gap: 8px; margin-bottom: 22px; flex-wrap:wrap; }
.ch-title { font-size: 17px; font-weight: 650; }
.accent-bar { display:none; }
.hint-tag { color: var(--text-3); font-weight: 500; }
.cred-block { border: 1px solid var(--border); background:var(--bg-soft); padding: 13px 14px; }
.cred-label { color:var(--text-2); }
.big-code { font-size: 25px; letter-spacing: .025em; }
.local-foot { justify-content:flex-start; flex-wrap:wrap; gap:8px; }
.wh-icon { width:58px; height:58px; border-radius:15px; background:var(--primary-soft); }
.wh-title { font-size:16px; }
.wh-desc { font-size:13px; }
.wh-meta { color:var(--text-3); background:var(--bg-soft); padding:8px 10px; width:fit-content; border:1px solid var(--border); border-radius:6px; margin-top: 5px; }
.connect-form { gap:16px; }
.connect-note { color:var(--text-3); font-size:12px; line-height:1.6; }
.code-input { height:54px; letter-spacing:.02em; font-size:20px; }
.code-input::placeholder { font-size:15px; font-weight:400; letter-spacing:0; }
.action-buttons { gap:8px; flex-wrap: wrap; }
.action-buttons .btn { flex-grow:1; min-width:max-content; }
.bottom-card { padding:23px; }
.bc-title { margin:0; font-size:16px; }
.bc-head { align-items:flex-start; gap:10px; margin-bottom:18px; }
.bc-head .workspace-subtitle { margin-top:4px; font-size:12px; }
.preset-pills { gap:5px; }
.pill { border-radius: 7px; min-height:32px; color:var(--text-2); background:#fff; font-size:11px; }
.pill.active { color:var(--primary); }
.recent-empty { min-height:134px; padding:24px 12px; background:var(--bg-soft); display:flex; flex-direction:column; align-items:center; justify-content:center; gap:7px; border:1px dashed var(--border-strong); }
.recent-empty strong { color:var(--text-2); font-size:13px; }
.recent-empty svg { color:#96abc7; }
.recent-grid { grid-template-columns:repeat(auto-fill,minmax(min(230px,100%),1fr)); }
.recent-tile { background:#fff; }
.rt-icon { background:var(--primary-soft); }
.recent-link { padding:3px 0; border:0; background:transparent; color:var(--primary); cursor:pointer; font-size:12px; }
.rt-del { opacity:1; min-height:32px; min-width:28px; }
.server-banner { background:#fff8ed; border-color:#f0d7b4; color:#75430d; flex-wrap:wrap; }
.sb-left { flex-wrap:wrap; min-width:0; }
.sb-left small { color:#875e2c; overflow-wrap:anywhere; }
.warn-dot { flex-shrink:0; }
@media (max-width:940px) and (min-width:701px){.remote-home{padding:22px 18px}.local-card,.connect-card{padding:17px}.hint-tag{font-size:10px}.big-code{font-size:22px}}
@media (max-width:780px){.dual-cards{grid-template-columns:1fr}.remote-home{padding:18px 14px;gap:14px}.local-card,.connect-card,.bottom-card{padding:17px}.local-card,.connect-card{min-height:0}.connect-card{grid-row:1}.wh-desc{margin-top:8px}.card-head{margin-bottom:14px}.code-input{height:48px}.preset-pills{gap:4px}.bc-head{margin-bottom:12px}}
@media (max-height:700px) and (min-width:781px){
  .remote-home{padding:19px 22px 25px;gap:14px}
  .local-card,.connect-card,.bottom-card{padding:17px}
  .card-head{margin-bottom:14px}
  .cred-block{padding:10px 12px;margin-bottom:8px}
  .local-foot{gap:6px}
  .recent-empty{min-height:105px;padding:13px}
}
</style>
