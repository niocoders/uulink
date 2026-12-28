<template>
  <div
    class="modal-mask"
    @click.self="emit('close')"
  >
    <div class="modal-box auth-modal" role="dialog" aria-modal="true" aria-label="账号登录或注册" ref="dialog" @keydown="onDialogKeydown">
      <div class="am-head">
        <div class="am-brand">
          <div class="am-logo">
            <svg
              viewBox="0 0 24 24"
              width="21"
              height="21"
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
          <div>
            <div class="am-title">{{ brandName }}</div>
            <div class="am-sub">登录你的账号，管理已授权设备</div>
          </div>
        </div>
        <button
          class="close-x"
          aria-label="关闭登录窗口"
          @click="emit('close')"
        >
          ✕
        </button>
      </div>

      <div class="am-tabs">
        <button
          class="am-tab"
          :class="{ active: tab === 'login' }"
          @click="tab = 'login'"
        >
          账号登录
        </button>
        <button
          v-if="allowRegister"
          class="am-tab"
          :class="{ active: tab === 'register' }"
          @click="tab = 'register'"
        >
          注册新账号
        </button>
      </div>

      <p v-if="plaintext" class="am-err">当前服务器使用 HTTP 明文连接。登录与远控数据可能被读取，请仅在可信网络使用。</p>
      <div class="am-form">
        <div>
          <label class="field-label" for="auth-user">用户名</label>
          <input
            v-model="username"
            id="auth-user"
            autocomplete="username"
            class="input"
            placeholder="请输入账号名"
            @keyup.enter="submit"
          />
        </div>
        <div>
          <label class="field-label" for="auth-password">登录密码</label>
          <input
            v-model="password"
            id="auth-password"
            :autocomplete="tab==='register'?'new-password':'current-password'"
            type="password"
            class="input"
            placeholder="请输入密码"
            @keyup.enter="submit"
          />
        </div>
      </div>

      <div
        v-if="err"
        class="am-err"
      >
        {{ err }}
      </div>

      <button
        class="btn btn-primary btn-lg"
        style="width: 100%; margin-top: 18px"
        :disabled="busy"
        @click="submit"
      >
        {{ busy ? '正在验证...' : tab === 'login' ? '登 录' : '注册并登录' }}
      </button>

      <div class="am-foot">
        <span>当前服务器：{{ serverLabel }}</span>
        <a
          href="javascript:;"
          @click="emit('go-server-settings')"
        >
          修改服务器地址 →
        </a>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, onMounted, onUnmounted } from 'vue';
import { apiRequest, getServerBaseUrl, needsHttpConsent, setToken, type UserInfo } from '../api';

const props = defineProps<{
  brandName: string;
  allowRegister: boolean;
}>();

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'authenticated', user: UserInfo): void;
  (e: 'go-server-settings'): void;
}>();

const tab = ref<'login' | 'register'>('login');
const username = ref('');
const password = ref('');
const busy = ref(false);
const dialog = ref<HTMLDivElement|null>(null);
let returnFocus: HTMLElement | null=null;
onMounted(()=>{
  returnFocus=document.activeElement instanceof HTMLElement?document.activeElement:null;
  dialog.value?.querySelector<HTMLInputElement>('#auth-user')?.focus();
});
onUnmounted(()=>{if(returnFocus?.isConnected)returnFocus.focus();});
function onDialogKeydown(event:KeyboardEvent){
  if(event.key==='Escape'){event.preventDefault();emit('close');return;}
  if(event.key!=='Tab'||!dialog.value)return;
  const controls=Array.from(dialog.value.querySelectorAll<HTMLElement>('button:not([disabled]),input:not([disabled]),a[href]'));
  if(!controls.length)return;
  const first=controls[0],last=controls[controls.length-1];
  if(event.shiftKey&&document.activeElement===first){event.preventDefault();last.focus();}
  else if(!event.shiftKey&&document.activeElement===last){event.preventDefault();first.focus();}
}
const err = ref('');

const serverLabel = computed(() => getServerBaseUrl());
const plaintext=computed(()=>needsHttpConsent(getServerBaseUrl()));

async function submit() {
  err.value = '';
  if (!username.value.trim() || !password.value) {
    err.value = '请输入用户名和密码';
    return;
  }
  busy.value = true;
  try {
    const ep = tab.value === 'login' ? '/api/auth/login' : '/api/auth/register';
    const res = await apiRequest(ep, {
      method: 'POST',
      body: JSON.stringify({
        username: username.value.trim(),
        password: password.value,
      }),
    });
    setToken(res.token);
    emit('authenticated', res.user);
  } catch (e: any) {
    err.value = e.message || '登录失败';
  } finally {
    busy.value = false;
  }
}

void props;
</script>

<style scoped>
.auth-modal {
  width: 410px;
}
.am-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 20px;
}
.am-brand {
  display: flex;
  align-items: center;
  gap: 12px;
}
.am-logo {
  width: 42px;
  height: 42px;
  border-radius: 11px;
  background: linear-gradient(135deg, #00b96b, #00c2a8);
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  box-shadow: 0 6px 16px rgba(0, 185, 107, 0.25);
}
.am-title {
  font-size: 17px;
  font-weight: 700;
  color: var(--text-1);
}
.am-sub {
  font-size: 12px;
  color: var(--text-3);
  margin-top: 2px;
}
.close-x {
  border: none;
  background: transparent;
  color: var(--text-3);
  font-size: 16px;
  cursor: pointer;
  padding: 4px;
}
.close-x:hover {
  color: var(--text-1);
}
.am-tabs {
  display: flex;
  padding: 3px;
  border-radius: 9px;
  background: var(--bg-input);
  margin-bottom: 16px;
}
.am-tab {
  flex: 1;
  height: 32px;
  border: none;
  border-radius: 7px;
  background: transparent;
  color: var(--text-2);
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.15s ease;
}
.am-tab.active {
  background: #fff;
  color: var(--primary);
  font-weight: 600;
  box-shadow: 0 1px 4px rgba(16, 24, 40, 0.08);
}
.am-form {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.am-err {
  margin-top: 12px;
  padding: 8px 12px;
  border-radius: 8px;
  background: #fff1f0;
  color: var(--danger);
  font-size: 12px;
}
.am-foot {
  margin-top: 16px;
  padding-top: 12px;
  border-top: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 12px;
  color: var(--text-3);
}
.am-foot a {
  color: var(--primary);
  text-decoration: none;
  font-weight: 500;
}
.am-foot a:hover {
  text-decoration: underline;
}

.am-logo{background:var(--primary);box-shadow:none}
.am-head{gap:10px}
.am-sub{line-height:1.5}
.am-tabs{border:1px solid var(--border)}
.am-tab{min-height:36px}
.am-foot{flex-wrap:wrap;gap:10px;overflow-wrap:anywhere}
.close-x{min-width:32px;min-height:32px;border-radius:7px}
.close-x:hover{background:var(--bg-soft)}
@media(max-width:480px){.auth-modal{padding:19px}.am-head{gap:8px}.am-logo{width:36px;height:36px}}
</style>
