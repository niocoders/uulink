<template>
  <div class="app-root">
    <!-- Tauri 桌面端原生拖拽标题栏 -->
    <header
      v-if="isDesktop"
      class="desktop-titlebar"
      data-tauri-drag-region
    >
      <div
        class="tb-brand"
        data-tauri-drag-region
      >
        <span class="dot dot-green"></span>
        <span>{{ brandName }}</span>
        <span class="badge badge-blue">Rust Native</span>
      </div>
      <div class="tb-controls">
        <button
          class="tb-btn"
          @click="desktopBridge.minimizeWindow()"
        >
          ─
        </button>
        <button
          class="tb-btn"
          @click="desktopBridge.toggleMaximizeWindow()"
        >
          ☐
        </button>
        <button
          class="tb-btn close"
          @click="desktopBridge.closeWindow()"
        >
          ✕
        </button>
      </div>
    </header>

    <div
      class="app-body"
      :class="{ 'has-titlebar': isDesktop }"
    >
      <!-- 1. 服务端首次启动初始化引导 -->
      <SetupWizard
        v-if="stage === 'setup'"
        @completed="onSetupCompleted"
      />

      <!-- 2. 登录 / 注册 -->
      <AuthView
        v-else-if="stage === 'auth'"
        :brand-name="brandName"
        :allow-register="allowRegister"
        @authenticated="onAuthenticated"
        @server-changed="bootstrap"
      />

      <!-- 3. 主工作台（侧边栏 + 主控台/管理台） -->
      <div
        v-else-if="stage === 'app'"
        class="workspace"
      >
        <aside class="sidebar">
          <div class="sb-brand">
            <div class="sb-logo">UU</div>
            <div>
              <div class="sb-name">{{ brandName }}</div>
              <div class="sb-user">{{ currentUser?.username }} ({{ currentUser?.role }})</div>
            </div>
          </div>

          <nav class="sb-nav">
            <button
              class="nav-btn"
              :class="{ active: activeNav === 'dashboard' }"
              @click="activeNav = 'dashboard'"
            >
              🖥️ 远程控制
            </button>
            <button
              v-if="currentUser?.role === 'admin'"
              class="nav-btn"
              :class="{ active: activeNav === 'admin' }"
              @click="activeNav = 'admin'"
            >
              ⚙️ 管理后台
            </button>
          </nav>

          <div class="sb-foot">
            <div class="sb-server mono">{{ serverHostLabel }}</div>
            <button
              class="btn btn-sm"
              style="width: 100%; margin-top: 8px"
              @click="logout"
            >
              退出登录
            </button>
          </div>
        </aside>

        <main class="main-pane">
          <DashboardView
            v-if="activeNav === 'dashboard'"
            @open-remote="openRemoteSession"
            @toast="showToast"
          />
          <AdminSettingsView
            v-else-if="activeNav === 'admin'"
            @open-remote="openRemoteSession"
            @toast="showToast"
          />
        </main>
      </div>

      <!-- 加载中 -->
      <div
        v-else
        class="boot-screen"
      >
        <div style="font-size: 14px; color: #94a3b8">{{ bootMessage }}</div>
      </div>
    </div>

    <!-- 全屏远程会话层 -->
    <RemoteSessionView
      v-if="activeSession"
      :device-id="activeSession.deviceId"
      :password="activeSession.password"
      :open-files="activeSession.openFiles"
      @close="activeSession = null"
      @toast="showToast"
    />

    <!-- 轻量全局 Toast -->
    <div
      v-if="toastMsg"
      class="toast-pill"
    >
      {{ toastMsg }}
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import {
  apiRequest,
  getServerBaseUrl,
  getToken,
  setToken,
  type SetupStatus,
  type UserInfo,
} from './api';
import { desktopBridge } from './tauri-bridge';
import AdminSettingsView from './views/AdminSettingsView.vue';
import AuthView from './views/AuthView.vue';
import DashboardView from './views/DashboardView.vue';
import RemoteSessionView from './views/RemoteSessionView.vue';
import SetupWizard from './views/SetupWizard.vue';

const isDesktop = desktopBridge.isDesktop();
const stage = ref<'boot' | 'setup' | 'auth' | 'app'>('boot');
const bootMessage = ref('正在连接服务端...');
const brandName = ref('UULink 远程');
const allowRegister = ref(true);
const currentUser = ref<UserInfo | null>(null);
const activeNav = ref<'dashboard' | 'admin'>('dashboard');
const activeSession = ref<{ deviceId: string; password: string; openFiles: boolean } | null>(null);
const toastMsg = ref('');
let toastTimer: number | undefined;

const serverHostLabel = computed(() => getServerBaseUrl().replace(/^https?:\/\//, ''));

function showToast(msg: string) {
  toastMsg.value = msg;
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => {
    toastMsg.value = '';
  }, 3000);
}

async function ensureDesktopHostStarted() {
  if (!isDesktop) return;
  try {
    const info = await desktopBridge.getHostInfo();
    if (info && !info.agent_running) {
      await desktopBridge.startHostAgent({
        serverUrl: getServerBaseUrl(),
        token: getToken(),
        accessPassword: info.access_password,
      });
    }
  } catch {
    // ignore
  }
}

async function bootstrap() {
  stage.value = 'boot';
  bootMessage.value = `正在探测服务端 ${getServerBaseUrl()} ...`;
  try {
    const st = await apiRequest<SetupStatus>('/api/setup/status');
    brandName.value = st.brand_name || 'UULink 远程';
    allowRegister.value = st.allow_register;
    document.title = brandName.value;

    if (!st.initialized) {
      stage.value = 'setup';
      return;
    }

    if (getToken()) {
      try {
        const me = await apiRequest<UserInfo>('/api/auth/me');
        currentUser.value = me;
        stage.value = 'app';
        await ensureDesktopHostStarted();
        return;
      } catch {
        setToken('');
      }
    }
    stage.value = 'auth';
  } catch {
    // 桌面端连不上默认服务端时，仍切到登录页方便用户填写自己的服务器地址
    stage.value = 'auth';
  }
}

async function onSetupCompleted(payload: { user: UserInfo; brandName: string }) {
  currentUser.value = payload.user;
  brandName.value = payload.brandName;
  stage.value = 'app';
  showToast('服务端初始化完成，欢迎使用！');
  await ensureDesktopHostStarted();
}

async function onAuthenticated(user: UserInfo) {
  currentUser.value = user;
  stage.value = 'app';
  showToast(`欢迎回来，${user.username}`);
  await ensureDesktopHostStarted();
}

function openRemoteSession(payload: { deviceId: string; password: string; openFiles: boolean }) {
  activeSession.value = payload;
}

function logout() {
  setToken('');
  currentUser.value = null;
  stage.value = 'auth';
}

onMounted(bootstrap);
</script>

<style scoped>
.app-root {
  width: 100vw;
  height: 100vh;
  display: flex;
  flex-direction: column;
  background: var(--bg-base);
}
.desktop-titlebar {
  height: 36px;
  background: #0b101c;
  border-bottom: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-left: 14px;
  user-select: none;
  flex-shrink: 0;
}
.tb-brand {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  font-weight: 600;
}
.tb-controls {
  display: flex;
  height: 100%;
}
.tb-btn {
  width: 44px;
  height: 100%;
  border: none;
  background: transparent;
  color: #94a3b8;
  cursor: pointer;
}
.tb-btn:hover {
  background: rgba(148, 163, 184, 0.14);
  color: #fff;
}
.tb-btn.close:hover {
  background: #ef4444;
}
.app-body {
  flex: 1;
  min-height: 0;
  width: 100%;
}
.workspace {
  display: flex;
  width: 100%;
  height: 100%;
}
.sidebar {
  width: 210px;
  min-width: 210px;
  background: var(--bg-sidebar);
  border-right: 1px solid var(--border);
  padding: 18px 14px;
  display: flex;
  flex-direction: column;
}
.sb-brand {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px;
  border-radius: 12px;
  background: rgba(255, 255, 255, 0.03);
  border: 1px solid var(--border);
  margin-bottom: 18px;
}
.sb-logo {
  width: 36px;
  height: 36px;
  border-radius: 10px;
  background: linear-gradient(135deg, #3b82f6, #06b6d4);
  display: flex;
  align-items: center;
  justify-content: center;
  font-weight: 800;
  font-size: 14px;
}
.sb-name {
  font-size: 13px;
  font-weight: 700;
}
.sb-user {
  font-size: 11px;
  color: #64748b;
  margin-top: 2px;
}
.sb-nav {
  display: flex;
  flex-direction: column;
  gap: 6px;
  flex: 1;
}
.nav-btn {
  height: 40px;
  padding: 0 12px;
  border-radius: 10px;
  border: 1px solid transparent;
  background: transparent;
  color: #94a3b8;
  font-size: 13px;
  font-weight: 500;
  text-align: left;
  cursor: pointer;
}
.nav-btn:hover {
  background: rgba(148, 163, 184, 0.08);
  color: #f8fafc;
}
.nav-btn.active {
  background: rgba(59, 130, 246, 0.18);
  border-color: rgba(59, 130, 246, 0.35);
  color: #60a5fa;
  font-weight: 600;
}
.sb-foot {
  padding-top: 12px;
  border-top: 1px solid var(--border);
}
.sb-server {
  font-size: 11px;
  color: #64748b;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.main-pane {
  flex: 1;
  min-width: 0;
  height: 100%;
}
.boot-screen {
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
}
.toast-pill {
  position: fixed;
  bottom: 24px;
  left: 50%;
  transform: translateX(-50%);
  z-index: 3000;
  padding: 9px 18px;
  border-radius: 999px;
  background: rgba(15, 23, 42, 0.94);
  border: 1px solid rgba(59, 130, 246, 0.45);
  color: #f8fafc;
  font-size: 13px;
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.5);
}
</style>
