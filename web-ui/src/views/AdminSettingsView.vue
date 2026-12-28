<template>
  <div class="admin-wrap">
    <header class="admin-head workspace-header">
      <div><p class="workspace-kicker">UULink / 管理空间</p><h1 class="workspace-heading">全局管理后台</h1><p class="workspace-subtitle">一站式管理平台状态、用户、设备及服务配置</p></div>
      <div class="admin-actions">
        <span class="refresh-label" v-if="refreshed">刷新于 {{ refreshed }}</span>
        <button class="btn" :disabled="loading" @click="loadAll">
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M20 11a8 8 0 1 0-2 6M20 5v6h-6"/></svg>
          {{ loading ? '刷新中…' : '刷新数据' }}
        </button>
      </div>
    </header>
    <div v-if="loadError" class="notice error" role="alert">{{ loadError }} · 数据未确认，请重新刷新。</div>
    <nav class="tabs" aria-label="全局管理">
      <button v-for="t in tabs" :key="t.id" class="admin-tab" :class="{selected: tab === t.id}" :aria-current="tab===t.id?'page':undefined" @click="tab = t.id">{{ t.label }}</button>
    </nav>
    <section v-if="tab === 'overview'" class="overview-layout">
      <div class="stat-grid">
        <div class="card stat-card">
          <div class="stat-label"><span class="stat-icon devices-icon"><svg viewBox="0 0 24 24" width="19" height="19" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="3" y="4" width="18" height="13" rx="2"/><path d="M8 21h8M12 17v4"/></svg></span><span>在线设备</span></div>
          <strong class="mono">{{ loaded ? overview.online_hosts : '—' }}</strong><small>当前注册 {{ loaded ? overview.total_devices : '—' }} 台</small>
        </div>
        <div class="card stat-card">
          <div class="stat-label"><span class="stat-icon session-icon"><svg viewBox="0 0 24 24" width="19" height="19" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M3 12h4l3-6 4 12 3-6h4" stroke-linejoin="round"/></svg></span><span>活跃会话</span></div>
          <strong class="mono">{{ loaded ? overview.active_sessions : '—' }}</strong><small>当前实时控制连接</small>
        </div>
        <div class="card stat-card">
          <div class="stat-label"><span class="stat-icon users-icon"><svg viewBox="0 0 24 24" width="19" height="19" fill="none" stroke="currentColor" stroke-width="1.8"><circle cx="9" cy="8" r="3"/><path d="M3 20v-3a6 6 0 0 1 12 0v3M16 5a3 3 0 1 1 0 6M18 14a5 5 0 0 1 3 5v1"/></svg></span><span>用户总数</span></div>
          <strong class="mono">{{ loaded ? overview.total_users : '—' }}</strong><small>全站已创建账号</small>
        </div>
        <div class="card stat-card">
          <div class="stat-label"><span class="stat-icon uptime-icon"><svg viewBox="0 0 24 24" width="19" height="19" fill="none" stroke="currentColor" stroke-width="1.8"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/></svg></span><span>运行时长</span></div>
          <strong>{{ loaded ? uptime : '—' }}</strong><small>服务端 v{{ loaded && overview.version ? overview.version : '—' }}</small>
        </div>
      </div>
      <div class="overview-grid">
        <div class="card detail fleet-card">
          <div class="section-head"><h2>设备状态</h2><button class="btn btn-sm" @click="tab='devices'">查看设备 →</button></div>
          <p class="muted">已登记设备的实时在线比例</p>
          <template v-if="onlinePercentage!==null">
            <div class="fleet-number mono">{{ onlinePercentage }}<small>%</small><span>在线率</span></div>
            <div class="fleet-meter" role="progressbar" aria-label="设备在线率" :aria-valuenow="onlinePercentage" aria-valuemin="0" aria-valuemax="100"><div :style="{width:onlinePercentage+'%'}"></div></div>
            <div class="fleet-legend"><span><i class="dot dot-green"></i> 在线 <b>{{ overview.online_hosts }}</b></span><span><i class="dot dot-gray"></i> 离线 <b>{{ overview.total_devices-overview.online_hosts }}</b></span></div>
          </template>
          <p v-else class="fleet-empty">{{ loaded && overview.total_devices === 0 ? '暂无已登记设备' : '暂无法计算在线比例' }}</p>
          <div class="fleet-foot">活跃连接并不等同于已传输画面，请以具体连接状态为准。</div>
        </div>
        <div class="card detail system-card">
          <div class="section-head"><h2>系统信息</h2><span class="badge" :class="loaded?'badge-online':'badge-offline'">{{ loaded ? '数据已读取' : loading ? '读取中' : '未确认' }}</span></div>
          <dl><div><dt>服务版本</dt><dd>{{ loaded ? (overview.version || '未确认') : '未确认' }}</dd></div><div><dt>实际数据库</dt><dd>{{ loaded ? overview.db_mode.toUpperCase() : '未确认' }}</dd></div><div><dt>数据最近刷新</dt><dd>{{ refreshed || '尚未成功读取' }}</dd></div><div><dt>注册策略</dt><dd>{{ loaded ? (cfg.allow_register ? '允许注册' : '关闭自助注册') : '未确认' }}</dd></div></dl>
          <div class="section-head system-foot"><button class="btn btn-sm" @click="tab='database'">数据库</button><button class="btn btn-sm" @click="tab='update'">系统更新</button></div>
        </div>
      </div>
      <div class="notice authority-note"><strong>权限与安全</strong><span>全局管理权限与跨账号远控授权分离。未经单独授权，不允许接管其他用户的设备。</span></div>
    </section>
    <section v-else-if="tab === 'devices'" class="card detail">
      <div class="section-head"><div><h3>全站设备</h3><p class="muted">{{ loaded ? '共 '+allDevices.length+' 台 · '+filteredDevices.length+' 台匹配' : '设备数据未确认' }}</p></div><input v-model="query" class="input search" aria-label="搜索设备" placeholder="搜索设备、备注或系统"/></div>
      <div class="table-wrap"><table><thead><tr><th>状态</th><th>设备代码</th><th>名称</th><th>归属</th><th>系统</th><th>最后上线</th></tr></thead><tbody>
      <tr v-for="d in loaded ? filteredDevices : []" :key="d.device_id"><td><span :class="['badge',d.online?'badge-online':'badge-offline']">{{ d.online ? '在线' : '离线' }}</span></td><td class="mono">{{formatDeviceCode(d.device_id)}}</td><td>{{d.remark || d.name}}</td><td>{{d.owner_id ?? '未绑定'}}</td><td>{{d.os}}</td><td>{{formatDate(d.last_seen)}}</td></tr>
      <tr v-if="!loaded || !filteredDevices.length"><td colspan="6" class="muted">{{loaded?'没有符合条件的设备':'尚未加载数据'}}</td></tr></tbody></table></div>
    </section>
    <section v-else-if="tab === 'users'" class="card detail">
      <div class="section-head"><div><h3>用户与角色</h3><p class="muted">{{ loaded ? '共 '+allUsers.length+' 个账号 · '+filteredUsers.length+' 个匹配' : '用户数据未确认' }}</p></div><input v-model="userQuery" class="input search" aria-label="搜索用户" placeholder="搜索账号或角色"/></div>
      <form class="cfg-grid create-account" @submit.prevent="createAccount" autocomplete="off" style="margin:12px 0">
        <label>新用户账号<input class="input" v-model="newUsername" autocomplete="off" required maxlength="64" placeholder="3–64 位"/></label>
        <label>初始密码<input class="input" v-model="newPassword" type="password" autocomplete="new-password" required minlength="12" maxlength="128"/></label>
        <button class="btn btn-primary" type="submit" :disabled="userBusy || !loaded">创建普通账号</button>
      </form>
      <p class="muted">管理员账号受保护。普通账户停用、启用、重置密码会使旧登录失效；设备需先离线。</p>
      <p v-if="userError" class="notice error">{{ userError }}</p>
      <form v-if="resetTarget" @submit.prevent="resetAccountPassword" class="cfg-grid" style="margin:12px 0">
        <label>重置 {{resetTarget.username}} 的密码<input class="input" type="password" autocomplete="new-password" v-model="resetPassword" required minlength="12" maxlength="128"/></label>
        <div><button class="btn btn-primary" type="submit" :disabled="userBusy">确认重置</button> <button class="btn" type="button" @click="resetTarget=null; resetPassword=''">取消</button></div></form>
      <div class="table-wrap"><table><thead><tr><th>ID</th><th>账号</th><th>权限角色</th><th>状态</th><th>创建日期</th><th>操作</th></tr></thead><tbody>
      <tr v-for="u in loaded ? filteredUsers : []" :key="u.id"><td>{{u.id}}</td><td>{{u.username}}</td><td><span :class="['badge',u.role === 'admin' ? 'badge-online' : 'badge-offline']">{{u.role === 'admin' ? '全局管理员' : '普通用户'}}</span></td><td><span :class="['badge',u.auth_epoch<0?'badge-offline':'badge-online']">{{u.auth_epoch<0?'停用':'启用'}}</span></td><td>{{formatDate(u.created_at)}}</td><td><template v-if="u.role==='user'"><button class="btn btn-sm" :disabled="userBusy" @click="changeAccount(u,u.auth_epoch<0?'enable':'disable')">{{u.auth_epoch<0?'启用':'停用'}}</button> <button class="btn btn-sm" :disabled="userBusy" @click="resetTarget=u; resetPassword=''">重置密码</button></template><span v-else class="muted">受保护</span></td></tr>
      <tr v-if="!loaded || !filteredUsers.length"><td colspan="6" class="muted">{{loaded?'没有符合条件的用户':'尚未加载数据'}}</td></tr></tbody></table></div>
      <p class="muted">管理员账号受保护，不允许在普通用户管理中修改角色。</p>
    </section>
    <section v-else-if="tab === 'audit'" class="card detail">
      <div class="section-head"><div><h3>操作与会话审计</h3><p class="muted">仅保存必要元数据；不记录远程画面、键盘输入、剪贴板、文件内容或凭据。</p></div><button class="btn" :disabled="auditBusy" @click="loadAudit(false)">刷新</button></div>
      <p v-if="auditError" class="notice error">{{auditError}}</p>
      <div class="table-wrap"><table><thead><tr><th>时间</th><th>操作账号 ID</th><th>事件</th><th>目标</th><th>会话 ID</th></tr></thead><tbody>
      <tr v-for="e in auditRows" :key="e.id"><td>{{formatDate(e.created_at)}}</td><td>{{e.actor_id}}</td><td>{{auditLabels[e.action] || e.action}}</td><td>{{e.target}}</td><td class="mono">{{e.session_id || '—'}}</td></tr>
      <tr v-if="!auditRows.length"><td colspan="5" class="muted">{{auditLoaded?'暂无记录':'尚未读取记录'}}</td></tr></tbody></table></div>
      <button v-if="auditNext" class="btn" style="margin-top:12px" :disabled="auditBusy" @click="loadAudit(true)">加载更早记录</button>
      <p class="muted">配置、迁移与升级仅表示请求意图，不代表操作成功。会话事件代表服务端控制连接，并非远程画面已经传输；异常断电可能缺少结束记录。暂不包含 RDP 审计。</p>
    </section>
    <section v-else-if="tab === 'settings'" class="card detail">
      <h3>全局设置</h3><div class="cfg-grid">
        <div><label class="field-label">品牌名称</label><input v-model="cfg.brand_name" class="input"/></div>
        <div><label class="field-label">服务地址</label><input v-model="cfg.public_url" class="input" placeholder="https://desk.example.com"/></div>
        <div><label class="field-label">注册策略</label><select v-model="cfg.allow_register" class="select"><option :value="true">开放注册</option><option :value="false">关闭自助注册</option></select></div>
        <div><label class="field-label">默认目标帧率</label><input v-model.number="cfg.default_fps" type="number" min="10" max="120" class="input"/></div>
        <div><label class="field-label">默认 JPEG 画质</label><input v-model.number="cfg.default_quality" type="number" min="35" max="96" class="input"/></div>
        <div><label class="field-label">最高目标帧率（FPS）</label><input v-model.number="cfg.max_fps" type="number" min="10" max="120" class="input"/></div>
        <div><label class="field-label">最高 JPEG 画质</label><input v-model.number="cfg.max_quality" type="number" min="35" max="96" class="input"/></div>
        <div><label class="field-label">单源视频负载预算（Mbps）</label><input v-model.number="cfg.max_bitrate_mbps" type="number" min="1" max="500" class="input"/></div>
      </div><p class="muted">限制会下发给兼容客户端；过大 JPEG 帧将自动降低画质/分辨率及发送频率。该预算为单源编码数据，不含多人重复传输、协议开销或实际网络带宽。旧客户端需要更新。</p>
      <button class="btn btn-primary" :disabled="saving || !loaded" @click="saveConfig">{{saving?'保存中…':'保存全局配置'}}</button>
    </section>
    <section v-else-if="tab === 'update'" class="card detail">
      <div class="section-head"><div><h3>系统更新</h3><p class="muted">只允许官方签名的正式版本；升级失败时恢复旧版本。</p></div><button class="btn" :disabled="updateBusy" @click="loadUpdateStatus">刷新状态</button></div>
      <div v-if="updateError" class="notice error">{{updateError}}</div>
      <dl><div><dt>当前服务端</dt><dd>v{{updateStatus.running_version || overview.version || '—'}}</dd></div><div><dt>最新正式版本</dt><dd>{{updateStatus.latest ? 'v'+updateStatus.latest : '尚未检查'}}</dd></div><div><dt>更新执行器</dt><dd>{{updateStatus.enabled ? '已配置' : '未配置 / 不支持'}}</dd></div><div><dt>当前状态</dt><dd>{{updateLabels[updateStatus.state] || '未知'}}</dd></div></dl>
      <div class="notice">{{ updateStatus.message || '请先由服务器管理员安装可信升级执行器。' }}</div>
      <p v-if="updateStatus.notes" class="muted notes">{{updateStatus.notes}}</p>
      <p class="muted">活动会话：{{updateStatus.active_sessions ?? '—'}}。更新会短暂中断服务，先备份数据和配置；健康检查失败时自动恢复旧版本。</p>
      <div class="section-head"><button class="btn" :disabled="updateBusy || !updateStatus.enabled || ['checking','applying','queued'].includes(updateStatus.state)" @click="checkUpdate">检查新版本</button>
      <button class="btn btn-primary" :disabled="updateBusy || !updateStatus.enabled || !updateStatus.database_supported || updateStatus.state !== 'available' || !updateStatus.signed || updateStatus.active_sessions !== 0" @click="startServerUpdate">确认并安装签名更新</button></div>
      <p v-if="updateStatus.enabled && !updateStatus.database_supported" class="notice">当前数据库引擎不支持自动程序升级：可检查版本，但必须先由管理员制定并验证专用备份/恢复方案。</p>
      <p v-if="!updateStatus.enabled" class="muted">仅支持已安装专用 Linux/systemd 升级器的标准部署。容器及 Windows 服务端暂使用运维工具手动更新。</p>
    </section>
    <section v-else class="card detail">
      <div class="section-head"><div><h3>数据库与迁移</h3><p class="muted">真实数据库连接 · 维护窗口内事务迁移 · 源库保留</p></div><button class="btn" :disabled="dbBusy" @click="loadDbStatus">刷新</button></div>
      <div v-if="dbError" class="notice error">{{dbError}}</div>
      <dl><div><dt>实际引擎</dt><dd>{{dbState.engine.toUpperCase()}}</dd></div><div><dt>当前配置</dt><dd>{{dbState.profile || '本地 SQLite'}}</dd></div><div><dt>维护执行器</dt><dd>{{dbState.worker_enabled?'已配置':'未配置（只可准备目标）'}}</dd></div><div><dt>迁移状态</dt><dd>{{dbState.migration.state || '未知'}}</dd></div></dl>
      <div class="notice">{{dbState.migration.message || '尚未执行迁移'}}</div>
      <div class="cfg-grid" style="margin-top:18px">
        <div><label class="field-label">目标引擎</label><select v-model="targetEngine" class="select" @change="resetDbPlan"><option value="sqlite">SQLite</option><option value="postgres">PostgreSQL</option><option value="mysql">MySQL</option></select></div>
        <div><label class="field-label">目标配置名称</label><input v-if="targetEngine==='sqlite'" v-model.trim="targetProfile" class="input" placeholder="新空库名称，例如 migration-01" @input="dbPlan=null"/><select v-else v-model="targetProfile" class="select" @change="dbPlan=null"><option value="">选择本机私有配置</option><option v-for="p in dbProfiles" :key="p.name" :value="p.name">{{p.name}}</option></select></div>
      </div>
      <p class="muted">外部连接凭据请由运维人员安全保存在服务端 data/db-profiles 的 0600 私有配置文件中，本页面不收集或返回数据库密码。目标必须为空；准备步骤可能建立空表，不写源数据。</p>
      <button class="btn" :disabled="dbBusy || !targetProfile || dbState.maintenance_pending" @click="prepareDb">验证连接与准备空目标库</button>
      <div v-if="dbPlan" class="notice" style="margin-top:12px">拟从 {{dbPlan.source}} 迁移 {{dbPlan.users}} 个用户、{{dbPlan.devices}} 台设备、{{dbPlan.audit_events}} 条审计记录到 {{dbPlan.target}}。尚未复制或切换。</div>
      <label v-if="dbState.engine !== 'sqlite'" style="display:flex;gap:8px;margin:14px 0"><input type="checkbox" v-model="backupConfirmed"/> 我已确认外部源库的独立一致性备份完成</label>
      <button class="btn btn-primary" style="margin-top:12px" :disabled="dbBusy || !dbPlan || !dbState.worker_enabled || dbState.maintenance_pending || (dbState.engine !== 'sqlite' && !backupConfirmed)" @click="startDbMigration">确认备份并迁移切换</button>
      <p class="muted">此为独立的停机运维操作。确认后重新验证目标并暂停新远控连接，迁移逐项核对，旧库及配置保留，启动健康检查失败时恢复原配置。</p>
      <p v-if="dbState.migration.users !== undefined" class="muted">已核验：{{dbState.migration.users}} 个用户、{{dbState.migration.devices}} 台设备。</p>
    </section>
  </div>
</template>
<script setup lang="ts">
import { onMounted, onUnmounted, reactive, ref, computed, watch } from 'vue';
import { apiRequest, formatDeviceCode, type DeviceItem } from '../api';
const emit = defineEmits<{(e:'open-remote',payload:{deviceId:string;password:string;openFiles:boolean}):void;(e:'open-mstsc',payload:{deviceId:string;password:string}):void;(e:'toast',msg:string):void}>();
const tabs = [{id:'overview', label:'平台总览'},{id:'devices',label:'设备管理'},{id:'users',label:'用户管理'},{id:'settings',label:'全局配置'},{id:'database',label:'数据库'},{id:'update',label:'系统更新'},{id:'audit',label:'操作审计'}];
const tab = ref('overview'), loading=ref(false), saving=ref(false), loaded=ref(false), loadError=ref(''), refreshed=ref(''), query=ref(''), userQuery=ref('');
type AuditEvent={id:number;actor_id:number;action:string;target:string;session_id:string;created_at:string};
const auditRows=ref<AuditEvent[]>([]),auditNext=ref<number|null>(null),auditBusy=ref(false),auditError=ref(''),auditLoaded=ref(false);
const auditLabels:Record<string,string>={account_created:'创建账号',account_disabled:'停用账号',account_enabled:'启用账号',account_password_reset:'重置密码',config_change_requested:'请求修改全局配置',database_migration_requested:'请求迁移数据库',update_requested:'请求升级服务端',control_connected:'控制连接建立',control_disconnected:'控制连接结束'};
async function loadAudit(older:boolean){
  if(auditBusy.value||(older&&!auditNext.value))return;
  auditBusy.value=true;auditError.value='';
  try{
    const data=await apiRequest<{events:AuditEvent[];next_before:number|null}>('/api/admin/audit?limit=50'+(older?'&before='+auditNext.value:''));
    auditRows.value=older?[...auditRows.value,...data.events]:data.events;auditNext.value=data.next_before;auditLoaded.value=true;
  }catch(e:any){auditError.value=e.message||'审计记录读取失败';}
  finally{auditBusy.value=false;}
}
watch(tab,v=>{if(v==='audit')void loadAudit(false)});
const overview = reactive({online_hosts:0,active_sessions:0,total_devices:0,total_users:0,db_mode:'sqlite',version:'',uptime_secs:0});
const cfg = reactive({brand_name:'UULink 远程',public_url:'',allow_register:false,default_fps:60,default_quality:82,max_fps:120,max_quality:96,max_bitrate_mbps:50});
const updateStatus=reactive({enabled:false,database_supported:false,running_version:'',latest:'',state:'idle',signed:false,message:'',notes:'',active_sessions:null as number|null});
const updateLabels:Record<string,string>={idle:'待检查',checking:'正在检查',available:'有新版本',up_to_date:'已是最新',queued:'等待执行',applying:'正在升级',succeeded:'更新成功',failed:'更新失败',rolled_back:'已回滚',rollback_failed:'恢复未通过健康检查'};
const updateBusy=ref(false),updateError=ref('');let updateTimer:number|undefined;
async function loadUpdateStatus(){
  if(updateBusy.value)return;updateBusy.value=true;
  try{const data=await apiRequest('/api/admin/update/status');Object.assign(updateStatus,data);updateError.value='';}
  catch(e:any){updateError.value=e.message||'无法连接更新状态服务';}
  finally{updateBusy.value=false;}
}
async function checkUpdate(){try{await apiRequest('/api/admin/update/check',{method:'POST'});updateStatus.state='checking';updateStatus.message='已请求后台检查官方版本';await loadUpdateStatus()}catch(e:any){updateError.value=e.message||'检查失败'}}
async function startServerUpdate(){
  if(!updateStatus.signed||!updateStatus.database_supported||updateStatus.active_sessions!==0)return;
  if(!window.confirm('升级至 v'+updateStatus.latest+'？将备份并短暂重启服务；请确保没有远控会话。'))return;
  try{await apiRequest('/api/admin/update/start',{method:'POST',body:JSON.stringify({version:updateStatus.latest})});updateStatus.state='queued';updateStatus.message='升级请求已提交，请稍候。';await loadUpdateStatus()}catch(e:any){updateError.value=e.message||'升级请求失败'}
}
watch(tab,v=>{if(updateTimer)window.clearInterval(updateTimer);if(v==='update'){void loadUpdateStatus();updateTimer=window.setInterval(loadUpdateStatus,3000)}});
onUnmounted(()=>{if(updateTimer)window.clearInterval(updateTimer)});
const dbState=reactive({engine:'unknown',profile:'',profiles:[] as Array<{name:string;engine:string}>,worker_enabled:false,maintenance_pending:false,migration:{} as Record<string,any>});
const targetEngine=ref('sqlite'),targetProfile=ref(''),backupConfirmed=ref(false),dbPlan=ref<{source:string;target:string;users:number;devices:number;audit_events:number}|null>(null),dbBusy=ref(false),dbError=ref('');
const dbProfiles=computed(()=>dbState.profiles.filter(p=>p.engine===targetEngine.value));let dbTimer:number|undefined;
function resetDbPlan(){targetProfile.value='';dbPlan.value=null;backupConfirmed.value=false;}
async function loadDbStatus(){if(dbBusy.value)return;dbBusy.value=true;try{Object.assign(dbState,await apiRequest('/api/admin/database/status'));dbError.value=''}catch(e:any){dbError.value=e.message||'无法读取数据库状态'}finally{dbBusy.value=false}}
async function prepareDb(){if(dbBusy.value)return;dbBusy.value=true;dbError.value='';dbPlan.value=null;try{let result=await apiRequest('/api/admin/database/plan',{method:'POST',body:JSON.stringify({engine:targetEngine.value,profile:targetProfile.value})});dbPlan.value=result.plan;}catch(e:any){dbError.value=e.message||'目标准备失败'}finally{dbBusy.value=false}}
async function startDbMigration(){if(!dbPlan.value||dbBusy.value)return;if(!window.confirm('确认停止远控服务，备份并迁移到 '+targetEngine.value+' / '+targetProfile.value+'？源库保留，维护期间连接会暂停。'))return;dbBusy.value=true;
  try{await apiRequest('/api/admin/database/start',{method:'POST',body:JSON.stringify({engine:targetEngine.value,profile:targetProfile.value,confirm:true,backup_confirmed:backupConfirmed.value})});dbPlan.value=null;dbState.maintenance_pending=true;dbState.migration={state:'queued',message:'迁移请求已提交'};}catch(e:any){dbError.value=e.message||'迁移请求失败'}finally{dbBusy.value=false}}
watch(tab,value=>{if(dbTimer)window.clearInterval(dbTimer);if(value==='database'){void loadDbStatus();dbTimer=window.setInterval(loadDbStatus,3000)}});
onUnmounted(()=>{if(dbTimer)window.clearInterval(dbTimer)});
const allDevices=ref<DeviceItem[]>([]);
type ManagedUser={id:number;username:string;role:string;created_at:string;auth_epoch:number};
const allUsers=ref<ManagedUser[]>([]);
const newUsername=ref(''),newPassword=ref(''),resetPassword=ref(''),resetTarget=ref<ManagedUser|null>(null),userBusy=ref(false),userError=ref('');
async function createAccount(){if(userBusy.value)return;userBusy.value=true;userError.value='';try{await apiRequest('/api/admin/users',{method:'POST',body:JSON.stringify({username:newUsername.value,password:newPassword.value})});newUsername.value='';newPassword.value='';emit('toast','普通用户已创建');await loadAll()}catch(e:any){userError.value=e.message||'创建账号失败'}finally{userBusy.value=false;newPassword.value=''}}
async function changeAccount(u:ManagedUser,action:'enable'|'disable'){
  if(userBusy.value)return;const label=action==='enable'?'启用':'停用';if(!window.confirm(label+'账号 '+u.username+'？旧登录将失效。'))return;
  await submitAccountPolicy(u,action);
}
async function submitAccountPolicy(u:ManagedUser,action:string,password?:string){
  userBusy.value=true;userError.value='';try{await apiRequest('/api/admin/users/'+u.id+'/policy',{method:'POST',body:JSON.stringify({action,password})});emit('toast','用户管理操作已完成');resetTarget.value=null;await loadAll()}catch(e:any){userError.value=e.message||'账号操作失败'}finally{userBusy.value=false;resetPassword.value=''}
}
async function resetAccountPassword(){if(!resetTarget.value||userBusy.value||!window.confirm('重置该普通用户密码，并使旧登录失效？'))return;await submitAccountPolicy(resetTarget.value,'reset_password',resetPassword.value)}

const filteredDevices=computed(()=>allDevices.value.filter(d=>[d.device_id,d.name,d.remark,d.os].join(' ').toLowerCase().includes(query.value.trim().toLowerCase())));
const filteredUsers=computed(()=>allUsers.value.filter(u=>[u.username,u.role].join(' ').toLowerCase().includes(userQuery.value.trim().toLowerCase())));
const onlinePercentage = computed(() => {
  const total = overview.total_devices, online = overview.online_hosts;
  return loaded.value && Number.isFinite(total) && Number.isFinite(online) && total > 0 && online >= 0 && online <= total ? Math.round(online/total*100) : null;
});
const uptime=computed(()=>{const t=overview.uptime_secs;return t>=86400?Math.floor(t/86400)+'天':Math.floor(t/3600)+'小时 '+Math.floor(t%3600/60)+'分'});
function formatDate(value:string|undefined){if(!value)return '—';const d=new Date(value);return isNaN(d.getTime())?'—':d.toLocaleString('zh-CN',{hour12:false});}
async function loadAll(){
  if(loading.value)return;loading.value=true;loadError.value='';
  try{
    const [ov,cf,dv,uv]=await Promise.all([apiRequest('/api/admin/overview'),apiRequest('/api/admin/config'),apiRequest('/api/admin/devices'),apiRequest('/api/admin/users')]);
    Object.assign(overview,ov);cfg.brand_name=cf.brand_name;cfg.public_url=cf.public_url;cfg.allow_register=cf.allow_register;cfg.default_fps=cf.default_fps;cfg.default_quality=cf.default_quality;cfg.max_fps=cf.max_fps??120;cfg.max_quality=cf.max_quality??96;cfg.max_bitrate_mbps=cf.max_bitrate_mbps??50;
    allDevices.value=dv.devices||[];allUsers.value=uv.users||[];loaded.value=true;refreshed.value=new Date().toLocaleString('zh-CN',{hour12:false});
  } catch(e:any){loadError.value=e.message||'加载管理数据失败';loaded.value=false;emit('toast',loadError.value)} finally{loading.value=false}
}
async function saveConfig(){if(saving.value)return;saving.value=true;try{await apiRequest('/api/admin/config',{method:'PUT',body:JSON.stringify(cfg)});emit('toast','配置已保存');await loadAll()}catch(e:any){emit('toast',e.message||'保存失败')}finally{saving.value=false}}
onMounted(loadAll);
</script>
<style scoped>
.admin-wrap{height:100%;overflow-y:auto;padding:24px 26px 36px;display:flex;flex-direction:column;gap:18px}.admin-head,.section-head{display:flex;justify-content:space-between;align-items:center;gap:14px;flex-wrap:wrap}.admin-head h2{font-size:24px;margin:6px 0}.admin-head p,.muted{font-size:13px;color:var(--text-3);line-height:1.7}.eyebrow{font-size:12px;font-weight:700;letter-spacing:.12em;color:var(--primary)}.tabs{display:flex;gap:8px;flex-wrap:wrap}.tabs .selected{background:var(--primary);color:#fff}.stat-grid{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:12px}.stat-card{padding:18px;display:flex;flex-direction:column;gap:8px}.stat-card span,.stat-card small{font-size:13px;color:var(--text-3)}.stat-card strong{font-size:25px;color:var(--primary);line-height:1.2}.detail{padding:20px;margin-top:10px}.detail h3{margin:0 0 15px;font-size:16px}.cfg-grid{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:14px}.table-wrap{overflow-x:auto}table{width:100%;border-collapse:collapse;font-size:13px;white-space:nowrap}th,td{text-align:left;padding:12px;border-bottom:1px solid var(--border)}th{color:var(--text-3);background:var(--bg-soft)}.search{max-width:220px}.notice{border-radius:8px;background:var(--bg-soft);padding:12px}.error{color:#d65b59}.notes{white-space:pre-wrap;max-height:190px;overflow:auto}dl{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:12px}dt{color:var(--text-3);font-size:13px}dd{margin:5px 0 0;font-weight:600}li{margin:8px 0}@media(max-width:780px){.admin-wrap{padding:14px}.stat-grid{grid-template-columns:repeat(2,minmax(0,1fr))}.cfg-grid{grid-template-columns:1fr}.stat-card strong{font-size:22px}}

.admin-wrap { padding:26px 28px 34px; gap:20px; }
.admin-head { align-items:center; }
.admin-head p.workspace-kicker { color:var(--primary); font-size:11px; }
.admin-head .workspace-heading { margin:0; }
.admin-head p.workspace-subtitle { margin-top:7px; }
.admin-actions { display:flex; gap:10px; align-items:center; flex-wrap:wrap; justify-content:flex-end; }
.refresh-label { font-size:11px; color:var(--text-3); }
.tabs { flex-wrap:nowrap; overflow-x:auto; padding:4px; background:var(--bg-card); border:1px solid var(--border); border-radius:10px; gap:4px; flex-shrink:0; }
.admin-tab { background:transparent; padding:9px 14px; border:1px solid transparent; border-radius:7px; color:var(--text-2); white-space:nowrap; font-size:13px; cursor:pointer; font-weight:500; }
.admin-tab.selected { color:var(--primary); background:var(--primary-soft); border-color:#d7e5ff; font-weight:650; }
.admin-tab:hover:not(.selected) { background:var(--bg-soft); }
.overview-layout { display:flex; flex-direction:column; gap:18px; }
.stat-grid { gap:14px; }
.stat-card { min-height:138px; padding:18px; display:flex; flex-direction:column; gap:10px; }
.stat-label { display:flex; align-items:center; gap:10px; }
.stat-icon { width:32px; height:32px; border-radius:8px; display:flex; align-items:center; justify-content:center; flex-shrink:0; }
.stat-icon.devices-icon { color:#147453; background:#e4f5ec; }
.stat-icon.session-icon { color:#215ac4; background:#e9f1ff; }
.stat-icon.users-icon { color:#674cb0; background:#f1eefb; }
.stat-icon.uptime-icon { color:#a16414; background:#fff3dd; }
.stat-card .stat-label span:not(.stat-icon) { color:var(--text-2); font-size:13px; font-weight:500; }
.stat-card strong { color:var(--text-1); font-size:30px; font-weight:650; letter-spacing:-.035em; white-space:normal; overflow-wrap:anywhere; }
.stat-card small { font-size:11px; }
.overview-grid { display:grid; grid-template-columns:1fr 1fr; gap:16px; }
.detail { margin-top:0; padding:23px; min-width:0; }
.detail h2,.detail h3 { margin:0; font-size:17px; line-height:1.4; font-weight:650; }
.detail .section-head { margin-bottom:14px; }
.detail h3 + .muted,.detail h2+.muted { margin:5px 0 0; }
.section-head { gap:12px; }
.fleet-card .muted { margin:4px 0 14px; }
.fleet-number { font-size:42px; font-weight:700; letter-spacing:-.045em; line-height:1.1; }
.fleet-number small { font-size:22px; margin-left:3px; }
.fleet-number span { color:var(--text-3); font-size:12px; font-weight:500; letter-spacing:0; margin-left:10px; }
.fleet-meter { margin:18px 0 12px; height:12px; border-radius:7px; background:#e2e7ee; overflow:hidden; }
.fleet-meter div { height:100%; background:#169567; border-radius:7px; }
.fleet-legend { display:flex; flex-wrap:wrap; gap:12px; justify-content:space-between; color:var(--text-3); font-size:12px; }
.fleet-legend span { display:flex; align-items:center; gap:7px; }
.fleet-legend b { color:var(--text-1); }
.fleet-foot { padding-top:16px; margin-top:18px; border-top:1px solid var(--border); font-size:12px; color:var(--text-3); line-height:1.6; }
.fleet-empty { background:var(--bg-soft); padding:25px 12px; border:1px dashed var(--border-strong); text-align:center; color:var(--text-3); border-radius:8px; font-size:13px; }
.system-card dl { margin:12px 0; }
dl { gap:0; border:1px solid var(--border); border-radius:9px; overflow:hidden; margin:16px 0; }
dl div { padding:12px 14px; min-width:0; background:var(--bg-soft); border-bottom:1px solid var(--border); }
dl div:nth-child(odd) { border-right:1px solid var(--border); }
dl div:nth-last-child(-n+2) { border-bottom:0; }
dt { font-size:12px; }
dd { font-size:14px; overflow-wrap:anywhere; }
.system-foot.section-head { justify-content:flex-start; margin:14px 0 0; }
.authority-note { display:flex; gap:10px; align-items:flex-start; color:var(--text-2); font-size:13px; line-height:1.6; background:#edf3ff!important; border-color:#d8e6ff!important; }
.authority-note strong { white-space:nowrap; color:#2358b2; }
.notice { border:1px solid var(--border); color:var(--text-2); line-height:1.6; }
.notice.error { color:var(--danger); background:#fdf1f2; border-color:#f4d1d7; }
.cfg-grid { gap:16px; margin:18px 0; }
.create-account { background:var(--bg-soft); border:1px solid var(--border); border-radius:10px; padding:16px; align-items:end; grid-template-columns:1fr 1fr auto; }
.create-account label { color:var(--text-2); font-size:12px; font-weight:600; }
.create-account label input { display:block; margin-top:7px; }
.create-account .btn { min-height:40px; }
.table-wrap { overflow:auto; border:1px solid var(--border); border-radius:9px; }
table { min-width:620px; }
th { font-weight:600; background:var(--bg-soft); font-size:12px; }
td { color:var(--text-2); }
tbody tr:hover { background:#f8fafc; }
tbody tr:last-child td { border-bottom:0; }
.search { max-width:260px; }
@media(max-width:1090px){.stat-grid{grid-template-columns:repeat(2,minmax(0,1fr))}.admin-wrap{padding:22px 18px}.create-account{grid-template-columns:1fr 1fr}.create-account button{justify-self:start}}
@media(max-width:780px){.admin-wrap{padding:16px 13px;gap:14px}.stat-card{padding:13px;min-height:125px;gap:8px}.stat-card strong{font-size:25px}.overview-grid{grid-template-columns:1fr}.detail{padding:16px}.create-account{grid-template-columns:1fr}.cfg-grid{grid-template-columns:1fr}.admin-tab{padding:9px 12px}.refresh-label{font-size:10px}.admin-actions{justify-content:flex-start}.stat-label{gap:6px}.stat-icon{width:28px;height:28px}.stat-card .stat-label span:not(.stat-icon){font-size:12px}.stat-card small{font-size:11px}.authority-note{display:block}.authority-note strong{display:block;margin-bottom:4px}}
</style>
