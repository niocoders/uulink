<template>
  <div class="uu-shell" :class="{ 'is-native':isDesktop, 'is-admin':activeTab==='admin' }">
    <!-- 顶部无边框标题栏（Tauri 桌面端显示窗口控制按钮，Web 端显示清爽顶栏） -->
    <header
      class="uu-titlebar"
      :class="{ desktop: isDesktop }"
      data-tauri-drag-region
      @mousedown="onTitlebarMouseDown"
      @dblclick="onTitlebarDblClick"
    >
      <div
        class="tb-left"
        data-tauri-drag-region
      >
        <div class="uu-logo">
          <svg
            viewBox="0 0 24 24"
            width="15"
            height="15"
            fill="none"
            stroke="#fff"
            stroke-width="2.2"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <rect
              x="2.5"
              y="4"
              width="19"
              height="13"
              rx="2.5"
            />
            <path d="M8 20.5h8M12 17v3.5" />
            <path d="M9.5 10.5l2 2 3.5-4" />
          </svg>
        </div>
        <span class="uu-brand-text">{{ brandName }}</span><span class="titlebar-context" v-if="!isDesktop">远程工作空间</span>
      </div>

      <div class="tb-right">
        <!-- 服务器状态胶囊：点击直接跳「设置 -> 服务器设置」 -->
        <button
          class="server-pill"
          title="点击配置自建服务器地址"
          :aria-label="(serverConnected ? '服务器已连接：' : '服务器未连接：') + serverShortLabel"
          @click="goSettings('server')"
        >
          <span
            class="dot"
            :class="serverConnected ? 'dot-green' : 'dot-gray'"
          ></span>
          <span class="server-state">{{ serverConnected ? '已连接' : '未连接' }}</span><span class="mono">{{ serverShortLabel }}</span><span v-if="plaintextServer" class="http-indicator" title="HTTP 明文，建议 HTTPS 或可信 VPN">HTTP 明文</span>
        </button>

        <template v-if="isDesktop">
          <button
            class="win-ctrl"
            title="最小化"
            @click="desktopBridge.minimizeWindow()"
          >
            <svg
              viewBox="0 0 12 12"
              width="11"
              height="11"
            >
              <rect
                x="1.5"
                y="5.5"
                width="9"
                height="1.2"
                fill="currentColor"
              />
            </svg>
          </button>
          <button
            class="win-ctrl"
            title="最大化"
            @click="desktopBridge.toggleMaximizeWindow()"
          >
            <svg
              viewBox="0 0 12 12"
              width="11"
              height="11"
            >
              <rect
                x="1.8"
                y="1.8"
                width="8.4"
                height="8.4"
                rx="1.2"
                fill="none"
                stroke="currentColor"
                stroke-width="1.2"
              />
            </svg>
          </button>
          <button
            class="win-ctrl close"
            title="最小化到托盘"
            @click="desktopBridge.closeWindow()"
          >
            <svg
              viewBox="0 0 12 12"
              width="11"
              height="11"
            >
              <path
                d="M2.2 2.2L9.8 9.8M9.8 2.2L2.2 9.8"
                stroke="currentColor"
                stroke-width="1.3"
                stroke-linecap="round"
              />
            </svg>
          </button>
        </template>
      </div>
    </header>

    <div v-if="isDesktop && localHost?.running" class="host-visible" :class="{active:localHost.active_viewers>0}" role="status">
      <span><strong>{{localHost.stopping?'正在暂停被控':localHost.active_viewers>0?'本机正在被远程控制':localHost.connected?'本机已允许所属账号控制':'被控已开启，正在连接服务器'}}</strong>
        <span v-if="localHost.active_viewers>0"> · {{localHost.active_viewers}} 个会话</span>
      </span>
      <button class="btn btn-sm" :disabled="localHost.stopping" @click="pauseLocalHost">暂停被控 / 结束连接</button>
    </div>

    <!-- 仅在浏览器打开尚未初始化的新服务端时弹出安装向导 -->
    <div
      v-if="needSetupWizard"
      class="uu-main"
    >
      <SetupWizard @completed="onSetupCompleted" />
    </div>

    <!-- 经典主工作台：左侧图标窄栏 + 右侧内容区 -->
    <div
      v-else
      class="uu-main"
    >
      <aside class="uu-rail">
        <!-- 顶部用户头像 / 登录入口 -->
        <button
          type="button"
          class="user-box"
          :title="currentUser ? `${currentUser.username}（查看我的设备）` : '点击登录账号'"
          @click="handleUserBoxClick"
        >
          <div
            class="avatar"
            :class="{ logged: Boolean(currentUser) }"
          >
            {{ currentUser ? currentUser.username.slice(0, 1).toUpperCase() : '登' }}
          </div>
          <span class="user-copy">
            <span class="u-name" :title="currentUser?.username">{{ currentUser ? currentUser.username : '登录账号' }}</span>
            <small class="u-role">{{ currentUser ? (currentUser.role === 'admin' ? '全局管理员' : '普通用户') : '同步我的设备' }}</small>
          </span>
        </button>

        <!-- 主导航项 -->
        <nav class="rail-nav" aria-label="主导航">
          <div class="rail-label">工作空间</div>
          <button
            class="rail-item"
            :class="{ active: activeTab === 'remote' }"
            :aria-current="activeTab === 'remote' ? 'page' : undefined"
            @click="activeTab = 'remote'"
          >
            <svg
              viewBox="0 0 24 24"
              width="21"
              height="21"
              fill="none"
              stroke="currentColor"
              stroke-width="1.9"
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
            <span>远程控制</span>
          </button>

          <button
            class="rail-item"
            :class="{ active: activeTab === 'devices' }"
            :aria-current="activeTab === 'devices' ? 'page' : undefined"
            @click="activeTab = 'devices'"
          >
            <svg
              viewBox="0 0 24 24"
              width="21"
              height="21"
              fill="none"
              stroke="currentColor"
              stroke-width="1.9"
            >
              <rect
                x="3"
                y="4"
                width="18"
                height="6"
                rx="1.5"
              />
              <rect
                x="3"
                y="14"
                width="18"
                height="6"
                rx="1.5"
              />
              <circle
                cx="7"
                cy="7"
                r="1"
                fill="currentColor"
              />
              <circle
                cx="7"
                cy="17"
                r="1"
                fill="currentColor"
              />
            </svg>
            <span>设备列表</span>
          </button>

          <button
            class="rail-item"
            :class="{ active: activeTab === 'settings' }"
            :aria-current="activeTab === 'settings' ? 'page' : undefined"
            @click="goSettings('server')"
          >
            <svg
              viewBox="0 0 24 24"
              width="21"
              height="21"
              fill="none"
              stroke="currentColor"
              stroke-width="1.9"
            >
              <circle
                cx="12"
                cy="12"
                r="3"
              />
              <path
                d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"
              />
            </svg>
            <span>设置</span>
          </button>
          <div v-if="currentUser?.role==='admin'" class="rail-divider"></div>
          <div v-if="currentUser?.role==='admin'" class="rail-label admin-group-label">平台管理</div>
          <button
            v-if="currentUser?.role === 'admin'"
            class="rail-item"
            :class="{ active: activeTab === 'admin' }"
            :aria-current="activeTab === 'admin' ? 'page' : undefined"
            @click="activeTab = 'admin'"
          >
            <svg
              viewBox="0 0 24 24"
              width="21"
              height="21"
              fill="none"
              stroke="currentColor"
              stroke-width="1.9"
            >
              <path d="M12 2L3 7v6c0 5.25 3.82 10.15 9 11 5.18-.85 9-5.75 9-11V7l-9-5z" />
            </svg>
            <span>管理后台</span>
          </button>
        </nav>

        <div class="rail-foot">
          <span class="rail-version">服务端 {{ serverConnected ? 'v'+serverVersion : '未连接' }}</span>
          <button
            v-if="currentUser"
            class="logout-mini"
            title="退出当前账号"
            @click="logout"
          >
            退出
          </button>
        </div>
      </aside>

      <main class="uu-content">
        <DashboardView
          v-if="activeTab === 'remote'"
          :server-connected="serverConnected"
          @open-remote="openRemoteSession"
          @open-mstsc="openMstscTunnel"
          @go-settings="goSettings"
          @toast="showToast"
        />
        <DeviceListView
          v-else-if="activeTab === 'devices'"
          :current-user="currentUser"
          @open-remote="openRemoteSession"
          @open-mstsc="openMstscTunnel"
          @request-login="showAuthModal = true"
          @go-settings="goSettings"
          @toast="showToast"
        />
        <SettingsView
          v-else-if="activeTab === 'settings'"
          :key="settingsSectionKey"
          :brand-name="brandName"
          :server-connected="serverConnected"
          :server-version="serverVersion"
          :initial-section="settingsSection"
          @server-saved="bootstrap"
          @toast="showToast"
        />
        <AdminSettingsView
          v-else-if="activeTab === 'admin'"
          @open-remote="openRemoteSession"
          @open-mstsc="openMstscTunnel"
          @toast="showToast"
        />
      </main>
    </div>

    <!-- 登录 / 注册弹窗 -->
    <AuthView
      v-if="showAuthModal"
      :brand-name="brandName"
      :allow-register="allowRegister"
      @close="showAuthModal = false"
      @authenticated="onAuthenticated"
      @go-server-settings="
        showAuthModal = false;
        goSettings('server');
      "
    />

    <!-- 全局 MSTSC (RDP 3389) 加密穿透弹窗 -->
    <div
      v-if="mstscModal.visible"
      class="modal-mask"
      @click.self="mstscModal.visible = false"
    >
      <div class="modal-box">
        <h3 class="modal-title">Windows MSTSC 原生远程连接</h3>
        <p class="modal-desc">
          为设备 <b class="mono">{{ formatDeviceCode(mstscModal.deviceId) }}</b> 建立原生 RDP 连接。只在已配置且可信的私有网络中使用。
        </p>

        <div
          v-if="mstscModal.loading"
          style="padding: 22px 0; text-align: center; color: var(--text-3)"
        >
          正在分配专属 MSTSC 隧道端口...
        </div>
        <div
          v-else-if="mstscModal.error"
          style="padding: 12px; border-radius: 8px; background: #fff1f0; color: var(--danger); font-size: 13px"
        >
          {{ mstscModal.error }}
        </div>
        <template v-else>
          <div class="rdp-box">
            <div class="rdp-line">
              <span>连接地址</span>
              <b class="mono">{{ mstscModal.address }}</b>
            </div>
            <div class="rdp-line">
              <span>运行命令</span>
              <code class="mono">{{ mstscModal.mstscCmd }}</code>
            </div>
          </div>

          <div style="display: flex; gap: 10px; flex-wrap: wrap; margin-top: 18px">
            <button
              v-if="isDesktop"
              class="btn btn-primary"
              style="flex: 1"
              @click="launchLocalMstsc"
            >
              立即启动本机 mstsc.exe
            </button>
            <a
              :href="mstscModal.downloadUrl"
              class="btn btn-mstsc"
              style="flex: 1"
              download
            >
              下载 .rdp 文件（双击直连）
            </a>
            <button
              class="btn"
              @click="copyCmd"
            >
              复制命令
            </button>
          </div>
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

    <!-- 全屏在线远程桌面会话层 -->
    <RemoteSessionView
      v-if="activeSession"
      :device-id="activeSession.deviceId"
      :password="activeSession.password"
      :open-files="activeSession.openFiles"
      @close="closeRemoteSession"
      @switch-mstsc="switchSessionToMstsc"
      @toast="showToast"
    />

    <!-- 全局轻量提示气泡 -->
    <div
      v-if="toastMsg"
      class="uu-toast"
    >
      {{ toastMsg }}
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, reactive, ref } from 'vue';
import {
  apiRequest,
  formatDeviceCode,
  getServerBaseUrl,
  needsHttpConsent,
  getToken,
  setToken,
  type SetupStatus,
  type UserInfo,
} from './api';
import { desktopBridge, type LocalHostStatus } from './tauri-bridge';
import AdminSettingsView from './views/AdminSettingsView.vue';
import AuthView from './views/AuthView.vue';
import DashboardView from './views/DashboardView.vue';
import DeviceListView from './views/DeviceListView.vue';
import RemoteSessionView from './views/RemoteSessionView.vue';
import SettingsView from './views/SettingsView.vue';
import SetupWizard from './views/SetupWizard.vue';

const isDesktop = desktopBridge.isDesktop();
const androidShell=navigator.userAgent.includes('UULinkAndroidController/');
const brandName = ref('UULink 远程');
const serverVersion = ref('0.4.0');
const allowRegister = ref(true);
const serverConnected = ref(false);
const serverOrigin=ref(getServerBaseUrl());
const plaintextServer=computed(()=>needsHttpConsent(serverOrigin.value));
const needSetupWizard = ref(false);

const currentUser = ref<UserInfo | null>(null);
const showAuthModal = ref(false);
const activeTab = ref<'remote' | 'devices' | 'settings' | 'admin'>('remote');
const settingsSection = ref<'server' | 'security' | 'display' | 'about'>('server');
const settingsSectionKey = ref(0);

const activeSession = ref<{ deviceId: string; password: string; openFiles: boolean } | null>(null);
let controllerOpening=false;
const toastMsg = ref('');
let toastTimer: number | undefined;

const mstscModal = reactive({
  visible: false,
  loading: false,
  error: '',
  deviceId: '',
  address: '',
  mstscCmd: '',
  downloadUrl: '',
});

const serverShortLabel = computed(() => {
  const raw = serverOrigin.value.replace(/^https?:\/\//, '');
  return raw.length > 26 ? `${raw.slice(0, 24)}…` : raw;
});

function showToast(msg: string) {
  toastMsg.value = msg;
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => {
    toastMsg.value = '';
  }, 2800);
}

function goSettings(sec: 'server' | 'security' | 'display' | 'about') {
  settingsSection.value = sec;
  settingsSectionKey.value += 1;
  activeTab.value = 'settings';
}

function onTitlebarMouseDown(e: MouseEvent) {
  if (!isDesktop || e.button !== 0) return;
  const el = e.target as HTMLElement | null;
  if (el?.closest('button, a, input, select')) return;
  desktopBridge.startDragging().catch(() => {});
}

function onTitlebarDblClick(e: MouseEvent) {
  if (!isDesktop) return;
  const el = e.target as HTMLElement | null;
  if (el?.closest('button, a, input, select')) return;
  desktopBridge.toggleMaximizeWindow().catch(() => {});
}

function handleUserBoxClick() {
  if (!currentUser.value) {
    showAuthModal.value = true;
  } else {
    activeTab.value = 'devices';
  }
}

const localHost=ref<LocalHostStatus|null>(null);
let localHostTimer:number|undefined;
async function readLocalHost(){if(isDesktop)localHost.value=await desktopBridge.getLocalHostStatus().catch(()=>null);}
async function pauseLocalHost(){try{await desktopBridge.stopHostAgent();showToast('已暂停本机被控服务');}catch(e){showToast(String(e));}finally{await readLocalHost();}}

async function bootstrap() {
  serverOrigin.value=getServerBaseUrl();
  try {
    const st = await apiRequest<SetupStatus>('/api/setup/status');
    serverConnected.value = true;
    brandName.value = st.brand_name || 'UULink 远程';
    serverVersion.value = st.version || '0.2.0';
    allowRegister.value = st.allow_register;
    document.title = brandName.value;

    if (!st.initialized) {
      needSetupWizard.value = true;
      return;
    }
    needSetupWizard.value = false;

    if (!getToken()){currentUser.value=null;if(activeTab.value==='admin')activeTab.value='remote';}
    if (getToken()) {
      try {
        currentUser.value = await apiRequest<UserInfo>('/api/auth/me');
      } catch {
        setToken('');
        currentUser.value = null;
        if (isDesktop) await desktopBridge.stopHostAgent().catch(() => {});
      }
    }
    if (currentUser.value?.role === 'admin') activeTab.value = 'admin';
  } catch {
    serverConnected.value = false;
    needSetupWizard.value = false;
  }
}

async function onSetupCompleted(payload: { user: UserInfo; brandName: string }) {
  needSetupWizard.value = false;
  serverConnected.value = true;
  currentUser.value = payload.user;
  if (payload.user.role === 'admin') activeTab.value = 'admin';
  brandName.value = payload.brandName;
  showToast('服务端初始化成功！');
}

async function onAuthenticated(user: UserInfo) {
  currentUser.value = user;
  if (user.role === 'admin') activeTab.value = 'admin';
  showAuthModal.value = false;
  showToast(`已登录账号：${user.username}`);
}

async function logout() {
  await closeRemoteSession();
  if (isDesktop) await desktopBridge.stopHostAgent().catch(() => {});
  setToken('');
  currentUser.value = null;
  if (activeTab.value === 'admin') activeTab.value = 'remote';
  showToast('已退出登录');
}

async function openRemoteSession(payload: { deviceId: string; password: string; openFiles: boolean }) {
  if(controllerOpening || activeSession.value)return;
  if(androidShell&&payload.openFiles){showToast('Android 文件选择和下载尚未支持');return;}
  controllerOpening=true;
  try{await desktopBridge.setControllerBusy(true);activeSession.value=payload;}
  catch(e){showToast(String(e))}
  finally{controllerOpening=false;}
}
async function closeRemoteSession(){
  activeSession.value=null;
  await nextTick(); // unmount and close the controller transport before clearing its native busy flag
  if(!activeSession.value&&!controllerOpening)await desktopBridge.setControllerBusy(false).catch(e=>showToast(String(e)));
}

async function openMstscTunnel(payload: { deviceId: string; password: string }) {
  if(androidShell){showToast('Android 控制端暂不支持 MSTSC');return;}
  try{await desktopBridge.markRdpUsed();}catch(e){showToast(String(e));return;}
  mstscModal.visible = true;
  mstscModal.loading = true;
  mstscModal.error = '';
  mstscModal.deviceId = payload.deviceId;
  try {
    const publicHost = new URL(getServerBaseUrl()).hostname;
    const res = await apiRequest(`/api/devices/${encodeURIComponent(payload.deviceId)}/rdp-tunnel`, {
      method: 'POST',
      body: JSON.stringify({
        public_host: publicHost,
        target_port: 3389,
        password: payload.password || '',
      }),
    });
    mstscModal.address = res.address;
    mstscModal.mstscCmd = res.mstsc_cmd;
    mstscModal.downloadUrl = `${getServerBaseUrl()}${res.rdp_download_url}`;
  } catch (e: any) {
    mstscModal.error = e.message || '创建 MSTSC 隧道失败';
  } finally {
    mstscModal.loading = false;
  }
}

async function switchSessionToMstsc(payload: { deviceId: string; password: string }) {
  // Mark external RDP use before clearing the built-in connection flag.
  try{await desktopBridge.markRdpUsed();}catch(e){showToast(String(e));return;}
  await closeRemoteSession();void openMstscTunnel(payload);
}

async function launchLocalMstsc() {
  try {
    const msg = await desktopBridge.launchMstsc(mstscModal.address);
    showToast(msg);
  } catch (e: any) {
    showToast(e.message || '启动 mstsc.exe 失败');
  }
}

function copyCmd() {
  navigator.clipboard?.writeText(mstscModal.mstscCmd).catch(() => {});
  showToast('已复制 mstsc 连接命令');
}

onMounted(()=>{void bootstrap();if(isDesktop){void desktopBridge.setControllerBusy(false).catch(e=>showToast(String(e)));void readLocalHost();localHostTimer=window.setInterval(readLocalHost,750);}});
onUnmounted(()=>{if(localHostTimer)clearInterval(localHostTimer);});
</script>

<style scoped>
.http-indicator{color:#92400e;background:#fff1cb;padding:2px 5px;border-radius:5px;font-size:10px;white-space:nowrap;}
.host-visible{display:flex;align-items:center;justify-content:space-between;padding:8px 18px;background:#fff4dc;color:#815a08;font-size:13px;gap:12px;flex-shrink:0}.host-visible.active{background:#ffe5dd;color:#923118}.host-visible .btn{white-space:nowrap}
.uu-shell {
  width: 100vw;
  height: 100vh;
  display: flex;
  flex-direction: column;
  background: var(--bg-base);
}

.uu-titlebar {
  height: 38px;
  background: #ffffff;
  border-bottom: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-left: 16px;
  flex-shrink: 0;
}
.tb-left {
  display: flex;
  align-items: center;
  gap: 9px;
}
.uu-logo {
  width: 24px;
  height: 24px;
  border-radius: 7px;
  background: linear-gradient(135deg, #00b96b, #00c2a8);
  display: flex;
  align-items: center;
  justify-content: center;
}
.uu-brand-text {
  font-size: 13px;
  font-weight: 700;
  color: var(--text-1);
}
.tb-right {
  display: flex;
  align-items: center;
  height: 100%;
  gap: 4px;
}
.server-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 24px;
  padding: 0 10px;
  margin-right: 6px;
  border-radius: 999px;
  border: 1px solid var(--border);
  background: var(--bg-soft);
  color: var(--text-2);
  font-size: 11px;
  cursor: pointer;
  transition: all 0.15s ease;
}
.server-pill:hover {
  border-color: var(--primary);
  color: var(--primary);
}
.win-ctrl {
  width: 42px;
  height: 100%;
  border: none;
  background: transparent;
  color: var(--text-2);
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}
.win-ctrl:hover {
  background: #eff1f5;
  color: var(--text-1);
}
.win-ctrl.close:hover {
  background: #f53f3f;
  color: #fff;
}

.uu-main {
  flex: 1;
  min-height: 0;
  display: flex;
}

.uu-rail {
  width: 82px;
  min-width: 82px;
  background: var(--bg-side);
  border-right: 1px solid var(--border);
  padding: 16px 8px 14px;
  display: flex;
  flex-direction: column;
  align-items: center;
}
.user-box {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 5px;
  margin-bottom: 18px;
  cursor: pointer;
}
.avatar {
  width: 38px;
  height: 38px;
  border-radius: 50%;
  background: #eef1f6;
  color: var(--text-2);
  font-size: 14px;
  font-weight: 700;
  display: flex;
  align-items: center;
  justify-content: center;
  transition: all 0.15s ease;
}
.avatar.logged {
  background: var(--primary-soft);
  color: var(--primary);
  border: 1.5px solid var(--primary);
}
.user-box:hover .avatar {
  transform: scale(1.04);
}
.u-name {
  font-size: 11px;
  color: var(--text-2);
  max-width: 68px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rail-nav {
  display: flex;
  flex-direction: column;
  gap: 6px;
  width: 100%;
  flex: 1;
}
.rail-item {
  width: 100%;
  padding: 10px 4px;
  border: none;
  border-radius: 10px;
  background: transparent;
  color: var(--text-2);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 5px;
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.15s ease;
}
.rail-item:hover {
  background: var(--bg-soft);
  color: var(--text-1);
}
.rail-item.active {
  background: var(--primary-soft);
  color: var(--primary);
  font-weight: 600;
}

.rail-foot {
  padding-top: 8px;
}
.logout-mini {
  border: none;
  background: transparent;
  color: var(--text-3);
  font-size: 11px;
  cursor: pointer;
}
.logout-mini:hover {
  color: var(--danger);
}

.uu-content {
  flex: 1;
  min-width: 0;
  height: 100%;
}

.rdp-box {
  padding: 12px 14px;
  border-radius: 10px;
  background: var(--bg-soft);
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.rdp-line {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 13px;
}
.rdp-line span {
  color: var(--text-3);
}
.rdp-line code {
  padding: 2px 8px;
  border-radius: 6px;
  background: var(--mstsc-soft);
  color: var(--mstsc);
}

.uu-toast {
  position: fixed;
  bottom: 24px;
  left: 50%;
  transform: translateX(-50%);
  z-index: 3000;
  padding: 9px 20px;
  border-radius: 999px;
  background: #1d2129;
  color: #fff;
  font-size: 13px;
  box-shadow: 0 10px 28px rgba(0, 0, 0, 0.22);
}
@media(max-width:700px){.uu-shell{height:100dvh}.uu-titlebar{height:46px;padding-left:12px}.tb-right{min-width:0}.server-pill{max-width:135px;overflow:hidden}.server-pill .mono{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.uu-main{flex-direction:column}.uu-content{min-height:0;height:auto;overflow:auto}.uu-rail{order:2;min-width:0;width:100%;flex-direction:row;padding:6px 8px max(6px,env(safe-area-inset-bottom));border-right:0;border-top:1px solid var(--border);flex-shrink:0}.user-box{margin:0 7px 0 0;flex-shrink:0}.avatar{width:30px;height:30px}.u-name{max-width:42px;font-size:10px}.rail-nav{flex-direction:row;gap:3px;min-width:0}.rail-item{font-size:11px;padding:8px 3px;min-width:0}.rail-foot{padding:0 0 0 5px}.logout-mini{min-height:36px}.uu-toast{bottom:85px;width:max-content;max-width:92vw}}

/* Desktop app shell and responsive bottom navigation. */
.uu-titlebar { height: 56px; padding: 0 20px; }
.uu-titlebar.desktop { height: 40px; padding: 0 0 0 14px; }
.tb-left { gap: 10px; min-width: 0; }
.uu-logo { width: 30px; height: 30px; border-radius: 8px; background: var(--primary); flex-shrink: 0; }
.desktop .uu-logo { width: 25px; height: 25px; }
.uu-brand-text { font-size: 15px; letter-spacing: -.015em; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.titlebar-context { padding-left: 12px; border-left: 1px solid var(--border); font-size: 12px; color: var(--text-3); white-space: nowrap; }
.server-pill { height: 30px; font-size: 12px; padding: 0 11px; gap: 8px; }
.server-state { font-weight: 600; white-space: nowrap; }
.server-pill .mono { max-width: 180px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.uu-rail { width: 198px; min-width: 198px; padding: 16px 12px; align-items: stretch; }
.user-box { display: flex; align-items: center; flex-direction: row; gap: 10px; margin: 0 0 24px; padding: 10px 8px; width: 100%; background: var(--bg-soft); border: 1px solid var(--border); border-radius: 10px; text-align: left; }
.user-box:hover { border-color: var(--border-strong); }
.avatar { width: 36px; height: 36px; flex-shrink: 0; border-radius: 9px; background: #e4eaf4; color: #3f5679; }
.avatar.logged { border: 0; background: var(--primary-soft); color: var(--primary); }
.user-copy { display:flex; flex-direction: column; gap: 3px; min-width: 0; }
.u-name { display: block; font-size: 13px; color: var(--text-1); font-weight: 650; max-width: 110px; overflow: hidden; text-overflow: ellipsis; }
.u-role { font-size: 11px; color: var(--text-3); white-space: nowrap; }
.rail-label { padding: 0 10px 6px; font-size: 11px; font-weight: 600; letter-spacing: .08em; color: var(--text-3); }
.rail-nav { gap: 4px; }
.rail-item { display: flex; flex-direction: row; justify-content: flex-start; gap: 12px; padding: 11px 12px; font-size: 14px; border: 1px solid transparent; border-radius: 8px; }
.rail-item svg { width: 18px; height: 18px; flex-shrink: 0; }
.rail-item.active { border-color: #d7e5ff; }
.rail-foot { display:flex; flex-direction: column; align-items: flex-start; gap: 12px; padding: 12px 8px 2px; border-top: 1px solid var(--border); }
.rail-version { font-size: 11px; color: var(--text-3); }
.logout-mini { font-size: 12px; padding: 0; }
.uu-content { min-height: 0; }
.host-visible { flex-wrap: wrap; }
.uu-toast { border-radius: 10px; min-width: 150px; max-width: min(520px, 92vw); white-space: normal; text-align: center; }
@media (min-width:701px) and (max-width:1090px) {
  .uu-rail { width: 166px; min-width:166px; padding: 14px 10px; }
  .u-name { max-width: 82px; }
}
@media (max-width:700px) {
  .uu-titlebar, .uu-titlebar.desktop { padding-left:12px; padding-right:8px; height: 46px; }
  .titlebar-context, .server-state { display:none; }
  .uu-brand-text { max-width: 150px; }
  .uu-rail { min-width:0; width:100%; flex-direction:row; align-items:center; padding:5px 7px max(5px,env(safe-area-inset-bottom)); }
  .user-box { display:flex; flex-direction:column; gap:3px; margin:0 5px 0 0; padding:5px 3px; width:56px; min-width:0; border:0; background:transparent; }
  .user-copy { text-align:center; }
  .u-role,.rail-label,.rail-version { display:none; }
  .u-name { max-width:52px;font-size:10px; }
  .avatar { width:28px;height:28px; }
  .rail-nav { gap: 2px; }
  .rail-item { flex-direction:column; gap:4px; padding:7px 2px; justify-content:center; font-size:11px; }
  .rail-item svg { width:19px; height:19px; }
  .rail-foot { padding:0 0 0 4px; border:0; }
  .logout-mini { padding:0 4px; }
  .server-pill { max-width: 168px; gap:5px; margin-right:0; padding:0 7px; }
  .uu-content { overflow: hidden; }
}

/* Second-pass product shell: one primary rail, no floating navigation cards. */
.uu-shell{background:#fff}
.uu-titlebar { height:54px; border-color:#e5e8ef; padding:0 22px; }
.uu-titlebar.desktop { height:36px; padding-left:12px; }
.uu-titlebar .uu-logo{width:26px;height:26px;border-radius:6px;background:#244cd7}
.uu-titlebar.desktop .uu-logo{width:23px;height:23px}
.uu-brand-text{font-size:14px;font-weight:700;letter-spacing:-.02em}
.titlebar-context{font-size:12px;color:#617087}
.server-pill{background:transparent;border-color:#dce1e8;border-radius:6px;color:#526279;min-height:28px}
.server-pill .dot-green{box-shadow:none}
.server-state{font-size:11px;font-weight:500}
.uu-rail{background:#14233d;border-right:0;width:180px;min-width:180px;padding:19px 12px 13px;color:#c8d2e5;gap:12px}
.rail-nav{order:1;gap:5px}
.rail-label{font-size:10px;color:#8294b3;letter-spacing:.09em;padding:4px 9px}
.rail-item{font-size:13px;color:#b8c5db;font-weight:500;border:0;border-radius:6px;padding:11px 10px;gap:11px}
.rail-item:hover:not(.active){color:#fff;background:#233553}
.rail-item.active{background:#294367;color:#fff;font-weight:600;border:0;box-shadow:inset 3px 0 0 #7f9dff}
.rail-item svg{width:19px;height:19px;opacity:.92}
.rail-divider{height:1px;background:#30405d; margin:12px 0 4px}
.user-box{order:2;border:0;border-radius:6px;background:#20314e;margin:0;padding:10px 8px;color:#fff}
.user-box:hover{background:#273c60}
.avatar,.avatar.logged{border-radius:7px;background:#385075;color:#fff;border:0;width:32px;height:32px}
.user-copy{gap:3px}
.u-name{font-size:12px;color:#fff;font-weight:550}
.u-role{color:#91a3be;font-size:10px}
.rail-foot{order:3;border-top:1px solid #30405d;padding:10px 7px 0;gap:7px}
.rail-version,.logout-mini{color:#91a3be;font-size:11px}
.logout-mini:hover{color:#fff}
.uu-shell.is-admin .uu-rail,.uu-shell.is-native .uu-rail {width:78px;min-width:78px;padding:16px 7px 11px}
.uu-shell.is-admin .rail-label,.uu-shell.is-native .rail-label{display:none}
.uu-shell.is-admin .rail-item,.uu-shell.is-native .rail-item{height:61px;flex-direction:column;justify-content:center;align-items:center;gap:6px;font-size:11px;padding:7px 2px}
.uu-shell.is-admin .rail-item svg,.uu-shell.is-native .rail-item svg{width:21px;height:21px}
.uu-shell.is-admin .user-box,.uu-shell.is-native .user-box{flex-direction:column;align-items:center;background:transparent;padding:5px 0;gap:4px}
.uu-shell.is-admin .user-copy,.uu-shell.is-native .user-copy{text-align:center}
.uu-shell.is-admin .u-name,.uu-shell.is-native .u-name{max-width:62px;font-size:11px}
.uu-shell.is-admin .u-role,.uu-shell.is-native .u-role,.uu-shell.is-admin .rail-version,.uu-shell.is-native .rail-version{display:none}
.uu-shell.is-admin .rail-foot,.uu-shell.is-native .rail-foot{align-items:center;padding:7px 0 0}
.uu-shell.is-admin .rail-divider,.uu-shell.is-native .rail-divider{margin:9px 5px}
.u-name{line-height:1.5}
.uu-content{background:var(--bg-base)}
@media(max-width:700px){
 .uu-titlebar,.uu-titlebar.desktop{height:46px;padding:0 12px}
 .uu-titlebar .uu-logo{width:24px;height:24px}
 .uu-rail,.uu-shell.is-admin .uu-rail,.uu-shell.is-native .uu-rail{width:100%;min-width:0;background:#fff;gap:3px;padding:4px 8px max(4px,env(safe-area-inset-bottom));border-top:1px solid #e6e9f0}
 .rail-nav{order:1;justify-content:space-around;gap:2px}
 .rail-label,.rail-divider,.admin-group-label{display:none}
 .rail-item,.uu-shell.is-admin .rail-item,.uu-shell.is-native .rail-item{width:auto;flex:1;min-height:52px;height:auto;flex-direction:column;justify-content:center;gap:4px;padding:5px 3px;font-size:10px;color:#61718a}
 .rail-item svg,.uu-shell.is-admin .rail-item svg,.uu-shell.is-native .rail-item svg{width:21px;height:21px}
 .rail-item.active{box-shadow:none;background:#edf1fc;color:#244cd7}
 .rail-item:hover:not(.active){background:#f6f7fb;color:#294367}
 .user-box,.uu-shell.is-admin .user-box,.uu-shell.is-native .user-box{order:2;background:transparent;color:var(--text-1);width:53px;flex-direction:column;gap:3px;padding:3px 0;margin:0;flex-shrink:0}
 .avatar,.avatar.logged{width:25px;height:25px;background:#e6ebfa;color:#244cd7;font-size:11px}
 .u-name,.uu-shell.is-admin .u-name,.uu-shell.is-native .u-name{color:#475872;font-size:10px;max-width:51px}
 .rail-foot,.uu-shell.is-admin .rail-foot,.uu-shell.is-native .rail-foot{order:3;border-top:0;align-items:center;padding:0;flex-shrink:0}
 .logout-mini{color:#66768d;font-size:10px;min-height:40px}
 .logout-mini:hover{color:var(--danger)}
}
</style>
