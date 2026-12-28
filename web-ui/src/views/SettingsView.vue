<template>
  <div class="settings-layout">
    <!-- 左侧二级导航 -->
    <aside class="sub-nav">
      <div class="sub-title"><span class="workspace-kicker">UULink</span><span>偏好设置</span></div>
      <button
        class="sub-item"
        :class="{ active: section === 'server' }"
        @click="section = 'server'"
      >
        <span class="sub-dot"></span>
        <span>服务器设置</span>
      </button>
      <button
        class="sub-item"
        :class="{ active: section === 'security' }"
        @click="section = 'security'"
      >
        <span class="sub-dot"></span>
        <span>安全与被控</span>
      </button>
      <button
        class="sub-item"
        :class="{ active: section === 'display' }"
        @click="section = 'display'"
      >
        <span class="sub-dot"></span>
        <span>显示与画质</span>
      </button>
      <button
        class="sub-item"
        :class="{ active: section === 'about' }"
        @click="section = 'about'"
      >
        <span class="sub-dot"></span>
        <span>关于软件</span>
      </button>
    </aside>

    <!-- 右侧详细设置内容 -->
    <div class="settings-content">
      <!-- 1. 服务器设置（首屏核心） -->
      <section
        v-if="section === 'server'"
        class="card s-card"
      >
        <div class="s-head">
          <div>
            <h2>自建服务器设置</h2>
            <p>填写你部署的 UULink 服务端地址，客户端所有信令、设备同步与 MSTSC 隧道均走该节点</p>
          </div>
          <span
            class="badge"
            :class="serverConnected ? 'badge-online' : 'badge-offline'"
          >
            <span
              class="dot"
              :class="serverConnected ? 'dot-green' : 'dot-gray'"
            ></span>
            {{ serverConnected ? '已连通' : '未连接' }}
          </span>
        </div>

        <div class="form-block">
          <label class="field-label">服务器地址（支持 HTTP / HTTPS / IP:端口）</label>
          <div class="url-row">
            <input
              v-model="serverInput"
              class="input mono"
              style="font-size: 14px"
              placeholder="例如：http://192.168.1.10:9527 或 https://desk.example.com"
              :disabled="probing || applyingServer"
              @keyup.enter="saveAndApplyServer"
            />
            <button
              class="btn"
              :disabled="probing || applyingServer"
              @click="testConnection"
            >
              {{ probing ? '测速中...' : '测试连接' }}
            </button>
            <button
              class="btn btn-primary"
              :disabled="probing || applyingServer"
              @click="saveAndApplyServer"
            >
              保存并应用
            </button>
          </div>

          <div class="quick-tags">
            <span>快捷填入：</span>
            <button
              class="tag-chip"
              :disabled="probing || applyingServer"
              @click="serverInput = 'http://127.0.0.1:9527'"
            >
              本机测试 (127.0.0.1:9527)
            </button>
            <button
              v-if="hasCustom"
              class="tag-chip"
              :disabled="probing || applyingServer"
              @click="resetServerDefault"
            >
              恢复默认地址
            </button>
          </div>
        </div>

        <p v-if="needsHttpConsent(serverInput)" class="http-warning">HTTP 明文连接：登录信息和远控数据不会加密，仅建议可信内网或 VPN 使用。</p>
        <!-- 探测结果反馈框 -->
        <div
          v-if="probeResult"
          class="probe-card"
          :class="{ ok: probeResult.ok, err: !probeResult.ok }"
        >
          <div class="p-title">
            {{ probeResult.ok ? '✓ 服务端状态接口可达' : '✕ 连接失败' }}
            <span
              v-if="probeResult.latencyMs"
              class="mono"
            >
              ({{ probeResult.latencyMs }} ms)
            </span>
          </div>
          <div class="p-desc">{{ probeResult.message }}</div>
        </div>

        <div class="info-strip">
          <div>
            <span class="k">当前生效地址：</span>
            <b class="mono">{{ activeServerUrl }}</b>
          </div>
          <div>
            <span class="k">WebSocket 信令通道：</span>
            <span class="mono">{{ activeWsUrl }}</span>
          </div>
        </div>
      </section>

      <!-- 2. 安全与被控设置 -->
      <section
        v-else-if="section === 'security'"
        class="card s-card"
      >
        <div class="s-head">
          <div>
            <h2>安全与被控设置</h2>
            <p>本机授权、连接状态和 Windows 原生远程桌面 (3389)</p>
          </div>
        </div>

        <template v-if="isDesktop && hostInfo">
          <div class="kv-row">
            <div>
              <div class="kv-title">允许远程控制本设备</div>
              <div class="kv-desc">仅本次应用运行；开启后当前所属账号可连接，开始远控时显示提示，退出或暂停即停止。</div>
            </div>
            <button
              class="btn"
              :class="hostInfo.agent_running ? 'btn-danger' : 'btn-primary'"
              @click="toggleHostService"
            >
              {{ hostInfo.agent_running ? '暂停被控服务' : '明确开启本机被控' }}
            </button>
          </div>

          <div class="kv-row">
            <div><div class="kv-title">设备访问策略</div><div class="kv-desc">仅所属账号可控制本机。跨账号访问需后续独立授权。</div></div>
          </div>
          <div class="kv-row">
            <div>
              <div class="kv-title">Windows 原生远程桌面 (MSTSC 3389)</div>
              <div class="kv-desc">
                状态：
                <b :style="{ color: hostInfo.rdp_enabled ? 'var(--primary)' : 'var(--warning)' }">
                  {{ hostInfo.rdp_enabled ? '已启用（支持 MSTSC 极速穿透）' : '未启用' }}
                </b>
              </div>
            </div>
            <button
              v-if="!hostInfo.rdp_enabled && hostInfo.os.toLowerCase().includes('win')"
              class="btn btn-mstsc"
              @click="enableRdp"
            >
              一键开启 3389 远程桌面
            </button>
          </div>

          <div class="kv-row">
            <div><div class="kv-title">隐私屏</div><div class="kv-desc">真正的系统级显示隔离尚未验收；不使用普通遮罩隐藏本机远控。</div></div>
            <button class="btn" disabled>暂未支持</button>
          </div>
        </template>

        <div
          v-else
          class="empty-note"
        >
          当前正在使用浏览器网页端控制模式。在支持的桌面系统上安装 UULink 客户端并明确授权后，才可将本机作为受控设备。
        </div>
      </section>

      <!-- 3. 显示与画质 -->
      <section
        v-else-if="section === 'display'"
        class="card s-card"
      >
        <div class="s-head">
          <div>
            <h2>显示与画质策略</h2>
            <p>设置发起远程桌面时的默认画质与帧率档位（会话中也可在顶部悬浮栏实时切换）</p>
          </div>
        </div>

        <div class="preset-list">
          <label
            v-for="p in presets"
            :key="p.key"
            class="preset-option"
            :class="{ selected: defaultPreset === p.key }"
            @click="selectPreset(p.key)"
          >
            <div class="po-head">
              <strong>{{ p.title }}</strong>
              <span
                v-if="defaultPreset === p.key"
                class="badge badge-online"
              >
                当前默认
              </span>
            </div>
            <div class="po-desc">{{ p.desc }}</div>
          </label>
        </div>
      </section>

      <!-- 4. 关于软件 -->
      <section
        v-else
        class="card s-card"
      >
        <div class="s-head">
          <div>
            <h2>关于 {{ brandName }}</h2>
            <p>基于 Rust + Tauri v2 构建的超轻量级远程控制与 MSTSC 穿透系统</p>
          </div>
        </div>
        <div class="about-box">
          <div class="ab-row">
            <span>客户端架构</span>
            <b>{{ isDesktop ? 'Rust + Tauri v2 Native (~2MB)' : 'Web 浏览器在线控制台' }}</b>
          </div>
          <div
            v-if="isDesktop && updateStatus"
            class="ab-row"
          >
            <span>客户端版本 / 安全更新检查</span>
            <div style="display: flex; align-items: center; gap: 10px">
              <span class="mono">v{{ updateStatus.current_version }}</span>
              <span class="badge badge-online">{{ updateStatus.message }}</span>
              <button
                class="btn btn-sm"
                :disabled="checkingUpdate"
                @click="triggerUpdateCheck"
              >
                {{ checkingUpdate ? '处理中...' : '立即检查更新' }}
              </button>
              <button v-if="updateStatus.can_download" class="btn btn-sm" :disabled="checkingUpdate" @click="downloadSignedUpdate">下载已签名安装包</button>
              <button v-if="updateStatus.can_install" class="btn btn-sm btn-primary" :disabled="checkingUpdate" @click="installSignedUpdate">确认安装更新</button>
            </div>
          </div>
          <div class="ab-row">
            <span>服务端版本</span>
            <b class="mono">v{{ serverVersion || '0.3.0' }}</b>
          </div>
          <div class="ab-row">
            <span>当前连接节点</span>
            <b class="mono">{{ activeServerUrl }}</b>
          </div>
          <div class="ab-row">
            <span>开源许可协议</span>
            <b>MIT License（可自由商用与私有化定制）</b>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import {
  getDefaultServerUrl,
  getServerBaseUrl,
  getToken,
  hasCustomServer,
  LS_DEFAULT_PRESET,
  normalizeServerUrl,
  approveInsecureHttp,
  insecureHttpApproved,
  needsHttpConsent,
  probeServer,
  setServerBaseUrl,
} from '../api';
import { desktopBridge, type HostInfo, type UpdateStatus } from '../tauri-bridge';
import { performServerSwitch } from '../server-switch.mjs';

const props = defineProps<{
  brandName: string;
  serverConnected: boolean;
  serverVersion: string;
  initialSection?: 'server' | 'security' | 'display' | 'about';
}>();

const emit = defineEmits<{
  (e: 'server-saved'): void;
  (e: 'toast', msg: string): void;
}>();

const isDesktop = desktopBridge.isDesktop();
const section = ref<'server' | 'security' | 'display' | 'about'>(props.initialSection || 'server');
const serverInput = ref(getServerBaseUrl());
const activeServerUrl = ref(getServerBaseUrl());
const activeWsUrl = computed(() => activeServerUrl.value.replace(/^http:/,'ws:').replace(/^https:/,'wss:'));
const hasCustom = ref(hasCustomServer());
const probing = ref(false);
const applyingServer = ref(false);
const probeResult = ref<{ ok: boolean; latencyMs?: number; message: string } | null>(null);

const hostInfo = ref<HostInfo | null>(null);
const updateStatus = ref<UpdateStatus | null>(null);
const checkingUpdate = ref(false);
const newAccessPwd = ref('');
const defaultPreset = ref(localStorage.getItem(LS_DEFAULT_PRESET) || 'server_default');

const presets = [
  { key: 'server_default', title: '服务端默认策略', desc: '由全局管理员设置默认帧率、JPEG 画质及单源视频负载预算；会话中可切换。' },
  {
    key: 'office444',
    title: '办公高画质（目标 60 FPS）',
    desc: '针对代码编辑器、文档表格优化，高清晰度低延迟，文字边缘锐利不发虚',
  },
  {
    key: 'uhd4k',
    title: '原始分辨率高画质（目标 60 FPS）',
    desc: '最高图像质量采样，适合设计审稿与高清大屏显示器',
  },
  {
    key: 'esports144',
    title: '高刷模式（最高目标 120 FPS）',
    desc: '动态帧率拉满，降低单帧压缩耗时，鼠标跟手感最佳',
  },
  {
    key: 'eco',
    title: '弱网省流模式 (30 FPS)',
    desc: '自动缩放传输分辨率与码率，适合出差热点或跨国弱网连接',
  },
];

async function refreshHost() {
  if (!isDesktop) return;
  hostInfo.value = await desktopBridge.getHostInfo().catch(() => null);
  if (hostInfo.value) {
    newAccessPwd.value = hostInfo.value.access_password;
  }
  updateStatus.value = await desktopBridge.getUpdateStatus().catch(() => null);
}

async function triggerUpdateCheck() {
  if (!isDesktop) return;
  checkingUpdate.value = true;
  try {
    updateStatus.value = await desktopBridge.checkUpdateNow();
    if (updateStatus.value?.message) {
      emit('toast', updateStatus.value.message);
    }
  } finally {
    checkingUpdate.value = false;
  }
}

async function downloadSignedUpdate() {
  const version = updateStatus.value?.latest_version;
  if (!version || !updateStatus.value?.can_download || !window.confirm(`下载已签名的 v${version} 官方安装包？下载不会自动执行；安装前请结束远程会话并暂停本机被控。`)) return;
  checkingUpdate.value = true;
  try {
    updateStatus.value = await desktopBridge.downloadVerifiedUpdate(version);
    emit('toast', updateStatus.value.message);
  } catch (e) {
    emit('toast', String(e));
    updateStatus.value = await desktopBridge.getUpdateStatus().catch(() => null);
  } finally { checkingUpdate.value = false; }
}

async function installSignedUpdate(){
  if(!updateStatus.value?.can_install||checkingUpdate.value)return;
  checkingUpdate.value=true;
  try{updateStatus.value=await desktopBridge.installVerifiedUpdate();emit('toast',updateStatus.value.message)}
  catch(e){emit('toast',String(e));updateStatus.value=await desktopBridge.getUpdateStatus().catch(()=>null)}
  finally{checkingUpdate.value=false}
}

async function probeTarget(target:string):Promise<boolean> {
  probing.value = true;
  probeResult.value = null;
  const t0 = performance.now();
  try {
    const st = await probeServer(target);
    probeResult.value = {
      ok: true,
      latencyMs: Math.max(1, Math.round(performance.now() - t0)),
      message: `服务端「${st.brand_name}」v${st.version} (${st.initialized ? `已初始化 · 在线设备 ${st.online_hosts} 台` : '待初始化'})；仅状态接口测试，不代表登录或远控已成功`,
    };
    return true;
  } catch (e: any) {
    probeResult.value = {ok:false,message:e.message || '无法连接该服务器地址'};
    return false;
  } finally { probing.value = false; }
}
async function testConnection() {
  if(probing.value||applyingServer.value)return;
  await probeTarget(serverInput.value);
}
async function applyServerAddress(normalized:string,reset:boolean){
  if(probing.value||applyingServer.value)return;
  if(!normalized){emit('toast','请输入有效的 HTTP 或 HTTPS 地址');return;}
  if(!approveInsecureHttp(normalized)){emit('toast','已取消 HTTP 明文连接；原设置未变更');return;}
  applyingServer.value=true;
  try{
    const result=await performServerSwitch({
      target:normalized,getCurrent:getServerBaseUrl,
      probe:probeTarget,stop:stopHostBeforeSwitch,
      commit:()=>setServerBaseUrl(reset?'':normalized),
    });
    if(result==='probe_failed'){emit('toast','连接测试失败，原地址和登录未变更');return;}
    if(result==='changed'){emit('toast','当前设置已变化，请重新确认');return;}
    if(result==='cancelled')return;
    serverInput.value=getServerBaseUrl();activeServerUrl.value=getServerBaseUrl();hasCustom.value=hasCustomServer();
    emit('toast',reset?'已恢复默认服务器地址':`服务器地址已保存为 ${activeServerUrl.value}；切换服务器后需重新登录并授权被控`);
    emit('server-saved');
  }catch(e){emit('toast',String(e));}
  finally{applyingServer.value=false;}
}
async function saveAndApplyServer(){await applyServerAddress(normalizeServerUrl(serverInput.value),false);}
async function stopHostBeforeSwitch(){
  if(!isDesktop)return true;
  const status=await desktopBridge.getLocalHostStatus().catch(()=>null);
  if(!status){emit('toast','无法确认本机被控状态，未切换服务器');return false;}
  if(!status.running&&!status.stopping&&!status.active_viewers)return true;
  if(!window.confirm('切换服务器将暂停本机被控并结束现有连接，继续？'))return false;
  try{await desktopBridge.stopHostAgent();return true;}catch(e){emit('toast',String(e));return false;}
}
async function resetServerDefault(){await applyServerAddress(normalizeServerUrl(getDefaultServerUrl()),true);}

async function toggleHostService() {
  if (!hostInfo.value) return;
  try{
    if (hostInfo.value.agent_running) {await desktopBridge.stopHostAgent();emit('toast','已暂停本机被控服务');}
    else{
      if(!getToken()){emit('toast','请先登录设备所属账号');return;}
      if(!window.confirm('允许当前账号在本次应用运行期间控制本机？远控开始时会显示本机提示。关闭至托盘仍保持授权，可随时暂停或完全退出。'))return;
      await desktopBridge.startHostAgent({serverUrl:getServerBaseUrl(),token:getToken(),accessPassword:'',confirmed:true,allowInsecureHttp:insecureHttpApproved(getServerBaseUrl())});
      emit('toast','已授权本机被控，正在连接服务器');
    }
  }catch(e){emit('toast',String(e));}finally{await refreshHost();}
}

async function enableRdp() {
  if(!window.confirm('开启 Windows 自带 RDP 服务？仅在你管理的可信内网使用，并确认系统登录密码及防火墙。'))return;
  try {
    const msg = await desktopBridge.enableWindowsRdp();
    emit('toast', msg);
    await refreshHost();
  } catch (e: any) {
    emit('toast', e.message || '开启失败，请右键以管理员身份运行客户端');
  }
}

function selectPreset(key: string) {
  defaultPreset.value = key;
  localStorage.setItem(LS_DEFAULT_PRESET, key);
  emit('toast', '默认画质策略已保存');
}

onMounted(refreshHost);
</script>

<style scoped>
.http-warning{margin-top:10px;color:#92400e;background:#fff7dd;border-radius:8px;padding:10px;font-size:12px;}
.settings-layout {
  display: flex;
  height: 100%;
  background: var(--bg-base);
}
.sub-nav {
  width: 176px;
  min-width: 176px;
  background: #fafbfc;
  border-right: 1px solid var(--border);
  padding: 22px 12px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.sub-title {
  font-size: 16px;
  font-weight: 700;
  color: var(--text-1);
  padding: 0 12px 14px;
}
.sub-item {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 38px;
  padding: 0 12px;
  border: none;
  border-radius: 8px;
  background: transparent;
  color: var(--text-2);
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  text-align: left;
  transition: all 0.15s ease;
}
.sub-item:hover {
  background: #eef1f5;
  color: var(--text-1);
}
.sub-item .sub-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: transparent;
}
.sub-item.active {
  background: var(--primary-soft);
  color: var(--primary);
  font-weight: 600;
}
.sub-item.active .sub-dot {
  background: var(--primary);
}

.settings-content {
  flex: 1;
  overflow-y: auto;
  padding: 24px 28px 36px;
}
.s-card {
  max-width: 720px;
}
.s-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  padding-bottom: 16px;
  border-bottom: 1px solid var(--border);
  margin-bottom: 18px;
}
.s-head h2 {
  margin: 0;
  font-size: 17px;
  color: var(--text-1);
}
.s-head p {
  margin: 5px 0 0;
  font-size: 12px;
  color: var(--text-3);
}
.url-row {
  display: flex;
  gap: 10px;
}
.quick-tags {
  margin-top: 10px;
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  color: var(--text-3);
}
.tag-chip {
  border: 1px solid var(--border);
  background: var(--bg-soft);
  color: var(--text-2);
  border-radius: 999px;
  padding: 3px 10px;
  font-size: 11px;
  cursor: pointer;
}
.tag-chip:hover {
  border-color: var(--primary);
  color: var(--primary);
}
.probe-card {
  margin-top: 14px;
  padding: 12px 14px;
  border-radius: 10px;
  font-size: 13px;
}
.probe-card.ok {
  background: var(--primary-soft);
  color: #007a45;
  border: 1px solid #b6ebd1;
}
.probe-card.err {
  background: #fff1f0;
  color: var(--danger);
  border: 1px solid #ffccc7;
}
.probe-card .p-title {
  font-weight: 600;
}
.probe-card .p-desc {
  margin-top: 4px;
  font-size: 12px;
}
.info-strip {
  margin-top: 18px;
  padding: 12px 14px;
  border-radius: 10px;
  background: var(--bg-soft);
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 12px;
  color: var(--text-2);
}
.info-strip .k {
  color: var(--text-3);
}

.kv-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 14px 0;
  border-bottom: 1px solid var(--border);
}
.kv-row:last-child {
  border-bottom: none;
}
.kv-title {
  font-size: 14px;
  font-weight: 600;
  color: var(--text-1);
}
.kv-desc {
  margin-top: 4px;
  font-size: 12px;
  color: var(--text-3);
}

.preset-list {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
}
.preset-option {
  display: block;
  padding: 14px 16px;
  border-radius: 10px;
  border: 1px solid var(--border);
  background: var(--bg-soft);
  cursor: pointer;
  transition: all 0.15s ease;
}
.preset-option:hover {
  border-color: var(--primary);
}
.preset-option.selected {
  background: var(--primary-soft);
  border-color: var(--primary);
}
.po-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 13px;
}
.po-desc {
  margin-top: 6px;
  font-size: 12px;
  color: var(--text-2);
  line-height: 1.5;
}

.about-box {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.ab-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 10px 14px;
  border-radius: 8px;
  background: var(--bg-soft);
  font-size: 13px;
}
.ab-row span {
  color: var(--text-3);
}
.empty-note {
  padding: 18px;
  border-radius: 10px;
  background: var(--bg-soft);
  color: var(--text-2);
  font-size: 13px;
  line-height: 1.6;
}

.sub-nav{width:170px;min-width:170px;background:var(--bg-card);padding:24px 10px}
.sub-title{display:flex;flex-direction:column;gap:4px;font-size:18px;padding:0 10px 17px}
.sub-item{height:42px;white-space:nowrap;gap:8px}
.sub-item.active{border:1px solid #d7e5ff}
.settings-content{padding:25px 27px 36px;min-width:0}
.s-card{max-width:900px;padding:24px}
.s-head h2{font-size:20px}
.s-head p{font-size:13px;line-height:1.6}
.url-row{flex-wrap:wrap}
.url-row>.input{flex:1 1 100%; min-width:0}
.url-row .btn{flex:0 0 auto}
.quick-tags{flex-wrap:wrap}
.info-strip{overflow-wrap:anywhere;user-select:text;border:1px solid var(--border);line-height:1.7}
.kv-row{flex-wrap:wrap;align-items:flex-start}
.kv-row>div{flex:1 1 160px;min-width:0}
.kv-desc{line-height:1.7}
.ab-row{gap:12px;flex-wrap:wrap}
@media(max-width:940px){.settings-content{padding:18px}.sub-nav{width:148px;min-width:148px}.s-card{padding:18px}}
@media(max-width:700px){.settings-layout{flex-direction:column;overflow:hidden}.sub-nav{width:100%;min-width:0;flex-direction:row;overflow-x:auto;align-items:center;border-right:0;border-bottom:1px solid var(--border);padding:8px 10px;flex-shrink:0}.sub-title{display:none}.sub-item{flex-shrink:0;height:38px;padding:0 10px}.sub-item .sub-dot{display:none}.settings-content{padding:14px;min-height:0}.s-card{padding:17px}.s-head{gap:10px;flex-wrap:wrap}.s-head h2{font-size:18px}.preset-list{grid-template-columns:1fr}.url-row .btn{flex:1}.kv-row{gap:9px}}
</style>
