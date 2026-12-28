<template>
  <div class="devlist-page">
    <header class="workspace-header devices-header">
      <div><p class="workspace-kicker">UULink / 工作空间</p><h1 class="workspace-heading">我的设备</h1><p class="workspace-subtitle">管理当前账号下的设备，便捷发起已授权远控。</p></div>
      <button v-if="currentUser" class="btn" :disabled="loading" @click="loadDevices">{{ loading ? '刷新中…' : '刷新列表' }}</button>
    </header>
    <div v-if="currentUser" class="device-toolbar">
      <div class="device-filters" aria-label="设备状态">
        <button v-for="filter of filters" :key="filter.key" class="filter-chip" :class="{selected:statusFilter===filter.key}" :aria-pressed="statusFilter===filter.key" @click="statusFilter=filter.key">
          {{filter.label}} <span v-if="loaded && !loadError">{{filter.key==='all'?devices.length:filter.key==='online'?onlineCount:devices.length-onlineCount}}</span>
        </button>
      </div>
      <input v-model="keyword" class="input device-search" aria-label="搜索设备" placeholder="搜索备注 / 主机名 / 设备代码" />
    </div>
    <div v-if="currentUser && loadError" class="device-error" role="alert">{{loadError}}。{{loaded?'下方为上次成功读取的数据。':'设备状态尚未确认。'}}</div>
    <div v-if="currentUser && !loaded && !loadError" class="card login-guide" role="status"><h3>正在加载设备…</h3><p>请稍候，正在读取账号下的设备列表。</p></div>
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
      v-else-if="loaded && !filteredDevices.length"
      class="card login-guide"
    >
      <h3>{{ keyword || statusFilter!=='all' ? '没有找到匹配的设备' : '当前账号下暂无已绑定设备' }}</h3>
      <p>{{ keyword || statusFilter!=='all' ? '尝试更换搜索词或状态筛选。' : '在被控电脑安装 UULink 客户端，登录当前账号并明确授权本机被控后，即可在此查看设备。' }}</p>
    </div>

    <!-- 设备卡片网格 -->
    <div
      v-else-if="loaded"
      class="device-wall"
    >
      <div class="device-list-labels"><span>设备信息</span><span>状态</span><span>操作</span></div>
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

        <div class="dev-status"><span class="badge" :class="dev.online&&!loadError?'badge-online':'badge-offline'"><span class="dot" :class="dev.online&&!loadError?'dot-green':'dot-gray'"></span>{{loadError?'状态未确认':dev.online?'在线':'离线'}}</span></div>
        <div class="di-foot">
          <button
            class="btn btn-primary btn-sm"
            style="flex: 1.15"
            :disabled="!dev.online || !!loadError"
            @click="emit('open-remote', { deviceId: dev.device_id, password: '', openFiles: false })"
          >
            远程控制
          </button>
          <button
            v-if="!androidShell"
            class="btn btn-mstsc btn-sm"
            style="flex: 1"
            :disabled="!dev.online || !!loadError"
            @click="emit('open-mstsc', { deviceId: dev.device_id, password: '' })"
          >
            MSTSC 直连
          </button>
          <button
            class="btn btn-sm"
            :disabled="!dev.online || !!loadError"
            v-if="!androidShell"
            title="远程文件传输"
            @click="emit('open-remote', { deviceId: dev.device_id, password: '', openFiles: true })"
          >
            文件
          </button>
          <button
            class="btn btn-sm btn-ghost"
            title="修改备注"
            :disabled="!!loadError"
            @click="editRemark(dev)"
          >
            备注
          </button>
          <button
            class="btn btn-sm btn-ghost"
            style="color: var(--danger)"
            title="移除设备"
            :disabled="!!loadError"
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
}>();

const emit = defineEmits<{
  (e: 'open-remote', payload: { deviceId: string; password: string; openFiles: boolean }): void;
  (e: 'open-mstsc', payload: { deviceId: string; password: string }): void;
  (e: 'request-login'): void;
  (e: 'go-settings', section: 'server' | 'security' | 'display' | 'about'): void;
  (e: 'toast', msg: string): void;
}>();

const devices = ref<DeviceItem[]>([]);
const keyword = ref('');
const statusFilter = ref('all');
const filters = [{key:'all',label:'全部'},{key:'online',label:'在线'},{key:'offline',label:'离线'}];
const loading=ref(false),loaded=ref(false),loadError=ref('');
let requestId=0;
let timer: number | undefined;

const onlineCount = computed(() => devices.value.filter((d) => d.online).length);
const filteredDevices = computed(() => {
  const kw = keyword.value.trim().toLowerCase();
  return devices.value.filter(
    (d) => (statusFilter.value==='all'||(statusFilter.value==='online'?d.online:!d.online)) &&
      (!kw || d.device_id.toLowerCase().includes(kw) ||
      d.name.toLowerCase().includes(kw) ||
      (d.remark || '').toLowerCase().includes(kw))
  );
});

async function loadDevices() {
  if (!props.currentUser || loading.value) return;
  const id = ++requestId;
  loading.value=true;
  try {
    const res = await apiRequest<{ devices: DeviceItem[] }>('/api/devices');
    if(id!==requestId)return;
    devices.value = res.devices || [];
    loaded.value=true;loadError.value='';
  } catch(e:any) {
    if(id===requestId)loadError.value=e.message||'设备列表读取失败';
  } finally {
    if(id===requestId)loading.value=false;
  }
}

async function editRemark(dev: DeviceItem) {
  const next = window.prompt('修改设备备注名称（如：办公室主力机）', dev.remark || dev.name);
  if (next === null) return;
  try {
    await apiRequest(`/api/devices/${encodeURIComponent(dev.device_id)}`, {
      method: 'PATCH',
      body: JSON.stringify({ remark: next.trim() }),
    });
    emit('toast', '设备备注已更新');
    await loadDevices();
  }catch(e:any){emit('toast', e.message||'设备备注修改失败');}
}

async function deleteDevice(dev: DeviceItem) {
  if (!window.confirm(`确定从列表移除设备「${dev.remark || dev.name}」吗？`)) return;
  try{
    await apiRequest(`/api/devices/${encodeURIComponent(dev.device_id)}`, { method: 'DELETE' });
    emit('toast', '已移除设备');
    await loadDevices();
  }catch(e:any){emit('toast',e.message||'移除设备失败');}
}

watch(() => props.currentUser, () => {
  ++requestId; loading.value=false; loaded.value=false; loadError.value=''; devices.value=[]; statusFilter.value='all';
  void loadDevices();
});

onMounted(() => {
  loadDevices();
  timer = window.setInterval(loadDevices, 8000);
});

onUnmounted(() => {
  ++requestId;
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

.devlist-page{padding:26px 28px 34px}
.devices-header{margin-bottom:22px}
.device-toolbar{display:flex; align-items:center; justify-content:space-between; gap:12px; flex-wrap:wrap; margin-bottom:18px}
.device-filters{display:flex; gap:4px; background:#fff; border:1px solid var(--border); padding:4px; border-radius:9px; min-width:0}
.filter-chip{border:1px solid transparent; border-radius:6px; color:var(--text-2); background:transparent; padding:7px 10px; font-size:13px; cursor:pointer; white-space:nowrap}
.filter-chip span{font-size:11px; padding:2px 5px; background:var(--bg-soft); color:var(--text-3); border-radius:4px; margin-left:3px}
.filter-chip.selected{background:var(--primary-soft); color:var(--primary); border-color:#d7e5ff; font-weight:600}
.filter-chip.selected span{color:var(--primary); background:#fff}
.device-search{max-width:290px}
.device-error{margin:0 0 16px;padding:12px 14px; background:#fff2f2; color:var(--danger); border:1px solid #f4d1d7; border-radius:9px; font-size:13px}
.login-guide{margin:24px auto 0;max-width:600px}
.device-wall{grid-template-columns:repeat(auto-fill,minmax(min(350px,100%),1fr));gap:16px}
.dev-item{padding:18px;gap:12px}
.dev-item:hover{transform:none;box-shadow:0 4px 15px rgba(32,58,105,.055)}
.dev-item.is-offline{opacity:1}
.dev-item.is-offline .pc-avatar{background:var(--bg-soft);color:var(--text-3)}
.dev-item.is-offline .status-corner{background:#9cabbc}
.status-corner.on{background:#159462}
.di-name-row{flex-wrap:wrap}
.di-name{max-width:100%}
.di-meta{flex-wrap:wrap}
.di-foot{flex-wrap:wrap}
.di-foot .btn{flex-grow:1}
.dev-status{display:flex;justify-content:flex-start}
@media (max-width:780px){.devlist-page{padding:18px 14px}.devices-header{margin-bottom:14px}.device-search{max-width:none}.device-toolbar{gap:9px}.login-guide{padding:25px 16px;margin-top:18px}.login-guide>div:last-child{flex-wrap:wrap}.dev-item{padding:15px}.device-filters{max-width:100%;overflow:auto}}

/* Equipment inventory uses compact rows rather than independent marketing cards. */
.devlist-page{background:#f7f8fa;padding:28px 32px 32px}
.devices-header{margin-bottom:25px}
.device-toolbar{margin-bottom:13px}
.device-filters{padding:0;background:transparent;border:0;border-radius:0;gap:2px}
.filter-chip{border:0;border-radius:5px;padding:8px 12px;font-size:13px}
.filter-chip.selected{border:0;background:#e9eefc;color:var(--primary)}
.filter-chip span{background:transparent}
.filter-chip.selected span{background:#f6f8ff}
.device-search{background:#fff;max-width:300px}
.device-wall{display:flex;flex-direction:column;gap:0;border:1px solid var(--border);border-radius:7px;background:#fff;overflow:hidden}
.device-list-labels{display:grid;grid-template-columns:minmax(190px,1.3fr) 78px minmax(260px,1.2fr);gap:12px;padding:12px 18px;background:#f4f6f9;border-bottom:1px solid var(--border);font-size:12px;color:#687991;font-weight:600}
.dev-item{display:grid;grid-template-columns:minmax(190px,1.3fr) 78px minmax(260px,1.2fr);gap:12px;align-items:center;border:0;border-bottom:1px solid var(--border);border-radius:0;padding:16px 18px;background:#fff}
.dev-item:last-child{border-bottom:0}
.dev-item:hover{border-color:var(--border);background:#f8faff;box-shadow:none}
.dev-item .pc-avatar{border-radius:6px;background:#edf1fb;color:#4a63a0;width:39px;height:39px}
.dev-item.is-offline .pc-avatar{background:#f0f2f6;color:#7f8ca0}
.di-head{gap:11px;min-width:0}
.di-name{font-size:14px}
.os-tag{font-size:10px}
.di-meta{font-size:11px;gap:4px}
.di-foot{border:0;padding:0;gap:5px;flex-wrap:wrap}
.di-foot .btn{padding:6px 8px;min-height:31px;font-size:11px}
.dev-status{min-width:0}
.login-guide{background:#fff;border:1px dashed #cdd5e1;border-radius:7px;box-shadow:none}
@media(max-width:900px) and (min-width:701px){.devlist-page{padding:23px 21px}.device-list-labels,.dev-item{grid-template-columns:minmax(150px,1fr) 68px minmax(210px,1.15fr);padding:14px 15px;gap:8px}}
@media(max-width:700px){
 .devlist-page{padding:18px 13px}.devices-header{margin-bottom:17px}
 .device-filters{overflow:hidden}
 .device-search{max-width:none}
 .device-list-labels{display:none}
 .dev-item{display:grid;grid-template-columns:1fr auto;gap:12px;padding:15px 13px}
 .di-foot{grid-column:1/-1;gap:6px;border-top:1px solid var(--border);padding-top:10px}
 .di-foot .btn{min-height:36px;font-size:12px}
 .dev-status{justify-content:flex-end}
 .di-name-row{gap:4px}
}
</style>
