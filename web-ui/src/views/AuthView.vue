<template>
  <div class="auth-bg">
    <div class="auth-card">
      <div class="brand-row">
        <div class="logo">UU</div>
        <div>
          <h2>{{ brandName }}</h2>
          <p>超低延迟远程控制 · Web 在线直连 + Windows MSTSC 双模</p>
        </div>
      </div>

      <div
        v-if="showServerInput || isDesktop"
        class="server-box"
      >
        <label>自建服务端地址</label>
        <div style="display: flex; gap: 8px">
          <input
            v-model="serverUrl"
            class="input"
            placeholder="http://你的服务器IP:9527"
          />
          <button
            class="btn"
            @click="applyServerUrl"
          >
            连接
          </button>
        </div>
      </div>

      <div class="auth-tabs">
        <button
          class="a-tab"
          :class="{ active: tab === 'login' }"
          @click="tab = 'login'"
        >
          账号登录
        </button>
        <button
          v-if="allowRegister"
          class="a-tab"
          :class="{ active: tab === 'register' }"
          @click="tab = 'register'"
        >
          注册新账号
        </button>
      </div>

      <div class="fields">
        <input
          v-model="username"
          class="input"
          placeholder="请输入用户名"
          @keyup.enter="submit"
        />
        <input
          v-model="password"
          type="password"
          class="input"
          placeholder="请输入密码"
          @keyup.enter="submit"
        />
      </div>

      <div
        v-if="err"
        class="err"
      >
        {{ err }}
      </div>

      <button
        class="btn btn-primary"
        style="width: 100%; height: 42px; margin-top: 16px"
        :disabled="busy"
        @click="submit"
      >
        {{ busy ? '请稍候...' : tab === 'login' ? '立即登录' : '创建账号并登录' }}
      </button>

      <div
        v-if="!isDesktop"
        class="foot-link"
        @click="showServerInput = !showServerInput"
      >
        {{ showServerInput ? '隐藏服务器地址设置' : '切换连接的自建服务器' }}
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue';
import {
  apiRequest,
  getServerBaseUrl,
  setServerBaseUrl,
  setToken,
  type UserInfo,
} from '../api';
import { desktopBridge } from '../tauri-bridge';

const props = defineProps<{
  brandName: string;
  allowRegister: boolean;
}>();

const emit = defineEmits<{
  (e: 'authenticated', user: UserInfo): void;
  (e: 'server-changed'): void;
}>();

const isDesktop = desktopBridge.isDesktop();
const showServerInput = ref(false);
const serverUrl = ref(getServerBaseUrl());
const tab = ref<'login' | 'register'>('login');
const username = ref('');
const password = ref('');
const busy = ref(false);
const err = ref('');

function applyServerUrl() {
  setServerBaseUrl(serverUrl.value);
  emit('server-changed');
}

async function submit() {
  err.value = '';
  if (!username.value.trim() || !password.value) {
    err.value = '请输入用户名和密码';
    return;
  }
  if (isDesktop) {
    setServerBaseUrl(serverUrl.value);
  }
  busy.value = true;
  try {
    const endpoint = tab.value === 'login' ? '/api/auth/login' : '/api/auth/register';
    const res = await apiRequest(endpoint, {
      method: 'POST',
      body: JSON.stringify({
        username: username.value.trim(),
        password: password.value,
      }),
    });
    setToken(res.token);
    emit('authenticated', res.user);
  } catch (e: any) {
    err.value = e.message || '操作失败';
  } finally {
    busy.value = false;
  }
}

void props;
</script>

<style scoped>
.auth-bg {
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 20px;
  background: radial-gradient(circle at 80% 15%, rgba(59, 130, 246, 0.16), transparent 45%),
    #090d16;
}
.auth-card {
  width: 420px;
  max-width: 100%;
  background: #121a2b;
  border: 1px solid rgba(148, 163, 184, 0.2);
  border-radius: 18px;
  padding: 28px;
  box-shadow: 0 24px 60px rgba(0, 0, 0, 0.55);
}
.brand-row {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-bottom: 20px;
}
.logo {
  width: 44px;
  height: 44px;
  border-radius: 12px;
  background: linear-gradient(135deg, #3b82f6, #06b6d4);
  display: flex;
  align-items: center;
  justify-content: center;
  font-weight: 800;
  color: #fff;
}
.brand-row h2 {
  margin: 0;
  font-size: 18px;
}
.brand-row p {
  margin: 4px 0 0;
  font-size: 12px;
  color: #94a3b8;
}
.server-box {
  margin-bottom: 16px;
  padding: 12px;
  border-radius: 12px;
  background: rgba(9, 13, 22, 0.65);
  border: 1px solid var(--border);
}
.server-box label {
  display: block;
  font-size: 11px;
  color: #94a3b8;
  margin-bottom: 6px;
}
.auth-tabs {
  display: flex;
  gap: 8px;
  margin-bottom: 16px;
}
.a-tab {
  flex: 1;
  height: 36px;
  border-radius: 9px;
  border: 1px solid var(--border);
  background: transparent;
  color: #94a3b8;
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
}
.a-tab.active {
  background: rgba(59, 130, 246, 0.16);
  border-color: #3b82f6;
  color: #f8fafc;
}
.fields {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.err {
  margin-top: 12px;
  color: #fca5a5;
  font-size: 12px;
}
.foot-link {
  margin-top: 14px;
  text-align: center;
  font-size: 12px;
  color: #64748b;
  cursor: pointer;
}
.foot-link:hover {
  color: #60a5fa;
}
</style>
