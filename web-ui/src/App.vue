<template>
  <div class="uu-shell">
    <!-- 顶部无边框标题栏（Tauri 桌面端显示窗口控制按钮，Web 端显示清爽顶栏） -->
    <header
      class="uu-titlebar"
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
        <span class="uu-brand-text">{{ brandName }}</span>
      </div>

      <div class="tb-right">
        <!-- 服务器状态胶囊：点击直接跳「设置 -> 服务器设置」 -->
        <button
          class="server-pill"
          title="点击配置自建服务器地址"
          @click="goSettings('server')"
        >
          <span
            class="dot"
            :class="serverConnected ? 'dot-green' : 'dot-gray'"
          ></span>
          <span class="mono">{{ serverShortLabel }}</span><span v-if="plaintextServer" class="http-indicator" title="HTTP 明文，建议 HTTPS 或可信 VPN">HTTP 明文</span>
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

    <div v-if="isDesktop && (localHost?.running || !needSetupWizard)" class="host-visible"
      :class="{active:(localHost?.active_viewers??0)>0,'host-idle':!localHost?.running,'host-reminder':hostReminderPending && !localHost?.running}" role="status">
      <span v-if="localHost?.running"><strong>{{localHost.stopping?'正在暂停被控':localHost.active_viewers>0?'本机正在被远程控制':localHost.connected?'本机已允许所属账号控制':'被控已开启，正在连接服务器'}}</strong>
        <span v-if="localHost.active_viewers>0"> · {{localHost.active_viewers}} 个会话</span>
      </span>
      <span v-else class="host-copy">
        <strong>{{ !localHost ? '本机被控状态读取中' : localHost.stopping ? '正在暂停本机被控' : '本机被控已暂停' }}</strong>
        <small v-if="hostReminderPending && currentUser">登录后待命提醒：确认后本次运行期间允许所属账号远控。</small>
        <small v-else-if="currentUser">在本机明确授权后即可待命，无需再进入设置。</small>
        <small v-else>登录设备所属账号后可开启；重启不会自动授权。</small>
      </span>
      <div class="host-actions">
        <label v-if="!localHost?.running && currentUser" title="仅保存提醒偏好，不保存长期授权或登录凭据"><input type="checkbox" :checked="hostReminder" @change="onHostReminderChange"/> 登录后提醒</label>
        <button v-if="hostReminderPending && !localHost?.running" class="btn btn-sm" type="button" @click="hostReminderPending=false">本次稍后</button>
        <button v-if="localHost?.running" class="btn btn-sm" type="button" :disabled="localHost.stopping || hostActionBusy" @click="pauseLocalHost">暂停被控 / 结束连接</button>
        <button v-else-if="currentUser" class="btn btn-sm" type="button" :disabled="!localHost || localHost.stopping || hostActionBusy" @click="quickStartLocalHost">开启被控待命</button>
        <button v-else class="btn btn-sm" type="button" @click="showAuthModal=true">登录以开启</button>
      </div>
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
        <div
          class="user-box"
          :title="currentUser ? `${currentUser.username}（点击切换或退出）` : '点击登录账号'"
          @click="handleUserBoxClick"
        >
          <div
            class="avatar"
            :class="{ logged: Boolean(currentUser) }"
          >
            {{ currentUser ? currentUser.username.slice(0, 1).toUpperCase() : '登' }}
          </div>
          <div class="u-name">
            {{ currentUser ? currentUser.username : '未登录' }}
          </div>
        </div>

        <!-- 主导航项 -->
        <nav class="rail-nav">
          <button
            class="rail-item"
            :class="{ active: activeTab === 'remote' }"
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

          <button
            v-if="currentUser?.role === 'admin'"
            class="rail-item"
            :class="{ active: activeTab === 'admin' }"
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
            <span>管理台</span>
          </button>
        </nav>

        <div class="rail-foot">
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
          已为设备 <b class="mono">{{ formatDeviceCode(mstscModal.deviceId) }}</b> 建立专属加密转发端口，享受微软原生 RDP 矢量清晰度与极低延迟。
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
  insecureHttpApproved,
  setToken,
  type SetupStatus,
  type UserInfo,
} from './api';
import { desktopBridge, type LocalHostStatus } from './tauri-bridge';
import { loadHostReminder, saveHostReminder, requestHostStart, withHostStartBlocked } from './host-readiness.mjs';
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
const hostActionBusy=ref(false);
const hostReminder=ref(isDesktop && loadHostReminder(localStorage));
const hostReminderPending=ref(false);
let localHostTimer:number|undefined;
let hostStatusSequence=0;
async function readLocalHost(){
  if(!isDesktop)return;
  const sequence=++hostStatusSequence;
  const status=await desktopBridge.getLocalHostStatus().catch(()=>null);
  if(sequence===hostStatusSequence){localHost.value=status;if(status?.running)hostReminderPending.value=false;}
}
function onHostReminderChange(event:Event){
  const enabled=(event.target as HTMLInputElement).checked;
  if(!isDesktop)return;
  if(!saveHostReminder(localStorage,enabled)){
    (event.target as HTMLInputElement).checked=hostReminder.value;showToast('无法保存提醒设置');return;
  }
  hostReminder.value=enabled;hostReminderPending.value=enabled&&Boolean(currentUser.value)&&!localHost.value?.running;
}
function showHostReminderAfterLogin(){
  if(isDesktop&&hostReminder.value&&currentUser.value&&!localHost.value?.running)hostReminderPending.value=true;
}
async function quickStartLocalHost(){
  if(!isDesktop||!currentUser.value||hostActionBusy.value)return;
  hostActionBusy.value=true;
  try{
    const result=await requestHostStart({
      session:()=>{const serverUrl=getServerBaseUrl();return currentUser.value?{serverUrl,token:getToken(),allowInsecureHttp:insecureHttpApproved(serverUrl)}:null;},
      status:()=>desktopBridge.getLocalHostStatus(),
      confirm:origin=>window.confirm('允许当前所属账号在本次应用运行期间远程控制本机？\n服务器：'+origin+'\n开始远控时会显示提示；关闭至托盘仍保持本次授权，可随时暂停或完全退出。'),
      start:params=>desktopBridge.startHostAgent(params),
    });
    if(result==='started'){hostReminderPending.value=false;showToast('已授权本机被控，正在连接服务器');}
    else if(result==='login_required')showToast('请先登录设备所属账号');
    else if(result==='origin_unapproved')showToast('请先确认当前服务地址的 HTTP 明文风险');
    else if(result==='not_idle')showToast('本机状态变化或未知，请稍后重试');
    else if(result==='busy'||result==='session_changed')showToast('当前登录或本机状态正在变化，请稍后重试');
  }catch(e){showToast(String(e));}
  finally{hostActionBusy.value=false;await readLocalHost();}
}
async function pauseLocalHost(){
  if(hostActionBusy.value)return;
  hostActionBusy.value=true;
  try{await withHostStartBlocked(()=>desktopBridge.stopHostAgent());hostReminderPending.value=false;showToast('已暂停本机被控服务');}
  catch(e){showToast(String(e));}
  finally{hostActionBusy.value=false;await readLocalHost();}
}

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

    if (!getToken()){
      currentUser.value=null;hostReminderPending.value=false;if(activeTab.value==='admin')activeTab.value='remote';
      if(isDesktop)await withHostStartBlocked(()=>desktopBridge.stopHostAgent()).catch(e=>showToast('暂停本机被控未完成：'+String(e)));
    }else{
      const hadUser=Boolean(currentUser.value);
      try{
        currentUser.value=await apiRequest<UserInfo>('/api/auth/me');
        if(!hadUser)showHostReminderAfterLogin();
      }catch{
        setToken('');currentUser.value=null;hostReminderPending.value=false;
        if(isDesktop)await withHostStartBlocked(()=>desktopBridge.stopHostAgent()).catch(e=>showToast('暂停本机被控未完成：'+String(e)));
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
  showHostReminderAfterLogin();
}

async function onAuthenticated(user: UserInfo) {
  currentUser.value = user;
  if (user.role === 'admin') activeTab.value = 'admin';
  showAuthModal.value = false;
  showToast(`已登录账号：${user.username}`);
  showHostReminderAfterLogin();
}

async function logout() {
  try{
    await withHostStartBlocked(async()=>{
      await closeRemoteSession();
      if(isDesktop)await desktopBridge.stopHostAgent();
      setToken('');
      currentUser.value=null;hostReminderPending.value=false;
      if(activeTab.value==='admin')activeTab.value='remote';
    });
    showToast('已退出登录');
  }catch(e){showToast('退出未完成，请先暂停本机被控：'+String(e));}
  finally{await readLocalHost();}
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
.host-visible{flex-wrap:wrap}.host-visible.host-idle{background:var(--panel,#f5f7fb);color:var(--text-primary,#475569);border-bottom:1px solid var(--border,#dce2ec)}
.host-visible.host-reminder{background:#e9f2ff;color:#254f86}.host-copy{display:flex;flex-wrap:wrap;align-items:baseline;gap:5px 10px}.host-copy small{font-size:12px}
.host-actions{display:flex;flex-wrap:wrap;gap:8px;align-items:center}.host-actions label{display:flex;gap:4px;align-items:center;font-size:12px;white-space:nowrap}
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
</style>
