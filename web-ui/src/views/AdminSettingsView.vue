<template>
  <div class="admin-wrap">
    <header class="admin-head">
      <div><span class="eyebrow">UULINK · OPERATOR</span><h2>全局管理后台</h2><p>平台运行状态、用户、设备及配置管理</p></div>
      <button class="btn btn-primary" :disabled="loading" @click="loadAll">{{ loading ? '刷新中…' : '刷新数据' }}</button>
    </header>
    <div v-if="loadError" class="notice error">{{ loadError }} · 不将未读取的数据视为正常</div>
    <nav class="tabs">
      <button v-for="t in tabs" :key="t.id" class="btn" :class="{selected: tab === t.id}" @click="tab = t.id">{{ t.label }}</button>
    </nav>
    <section v-if="tab === 'overview'">
      <div class="stat-grid">
        <div class="card stat-card"><span>在线设备</span><strong>{{ loaded ? overview.online_hosts : '—' }}</strong><small>当前注册 {{ loaded ? overview.total_devices : '—' }} 台</small></div>
        <div class="card stat-card"><span>活跃会话</span><strong>{{ loaded ? overview.active_sessions : '—' }}</strong><small>实时连接控制端</small></div>
        <div class="card stat-card"><span>用户总数</span><strong>{{ loaded ? overview.total_users : '—' }}</strong><small>全局用户与角色</small></div>
        <div class="card stat-card"><span>运行时长</span><strong>{{ loaded ? uptime : '—' }}</strong><small>服务端 v{{ overview.version || '—' }}</small></div>
      </div>
      <div class="card detail"><h3>系统状态</h3><dl><div><dt>服务版本</dt><dd>{{ overview.version || '未确认' }}</dd></div><div><dt>实际数据库</dt><dd>{{ overview.db_mode.toUpperCase() }}</dd></div><div><dt>数据最近刷新</dt><dd>{{ refreshed || '尚未成功读取' }}</dd></div><div><dt>注册策略</dt><dd>{{ cfg.allow_register ? '允许注册' : '仅管理员策略' }}</dd></div></dl><p class="muted">全局管理权限与跨账号远控授权分离。未经单独授权，不允许接管其他用户的设备。</p></div>
    </section>
    <section v-else-if="tab === 'devices'" class="card detail">
      <div class="section-head"><h3>全站设备</h3><input v-model="query" class="input search" aria-label="搜索设备" placeholder="搜索设备、备注或系统"/></div>
      <div class="table-wrap"><table><thead><tr><th>状态</th><th>设备代码</th><th>名称</th><th>归属</th><th>系统</th><th>最后上线</th></tr></thead><tbody>
      <tr v-for="d in filteredDevices" :key="d.device_id"><td><span :class="['badge',d.online?'badge-online':'badge-offline']">{{ d.online ? '在线' : '离线' }}</span></td><td class="mono">{{formatDeviceCode(d.device_id)}}</td><td>{{d.remark || d.name}}</td><td>{{d.owner_id ?? '未绑定'}}</td><td>{{d.os}}</td><td>{{formatDate(d.last_seen)}}</td></tr>
      <tr v-if="!filteredDevices.length"><td colspan="6" class="muted">{{loaded?'没有符合条件的设备':'尚未加载数据'}}</td></tr></tbody></table></div>
    </section>
    <section v-else-if="tab === 'users'" class="card detail">
      <div class="section-head"><h3>用户与角色</h3><input v-model="userQuery" class="input search" aria-label="搜索用户" placeholder="搜索账号或角色"/></div>
      <div class="table-wrap"><table><thead><tr><th>ID</th><th>账号</th><th>权限角色</th><th>创建日期</th></tr></thead><tbody>
      <tr v-for="u in filteredUsers" :key="u.id"><td>{{u.id}}</td><td>{{u.username}}</td><td><span :class="['badge',u.role === 'admin' ? 'badge-online' : 'badge-offline']">{{u.role === 'admin' ? '全局管理员' : '普通用户'}}</span></td><td>{{formatDate(u.created_at)}}</td></tr>
      <tr v-if="!filteredUsers.length"><td colspan="4" class="muted">{{loaded?'没有符合条件的用户':'尚未加载数据'}}</td></tr></tbody></table></div>
      <p class="muted">账号管理权限包括全局查看；创建、禁用、重置密码、角色变更和审计待通过独立安全接口实现。</p>
    </section>
    <section v-else-if="tab === 'settings'" class="card detail">
      <h3>全局设置</h3><div class="cfg-grid">
        <div><label class="field-label">品牌名称</label><input v-model="cfg.brand_name" class="input"/></div>
        <div><label class="field-label">服务地址</label><input v-model="cfg.public_url" class="input" placeholder="https://desk.example.com"/></div>
        <div><label class="field-label">注册策略</label><select v-model="cfg.allow_register" class="select"><option :value="true">开放注册</option><option :value="false">关闭自助注册</option></select></div>
        <div><label class="field-label">默认目标帧率（策略值）</label><input v-model.number="cfg.default_fps" type="number" min="15" max="120" class="input"/></div>
        <div><label class="field-label">默认画质（策略值）</label><input v-model.number="cfg.default_quality" type="number" min="35" max="96" class="input"/></div>
      </div><p class="muted">帧率和画质是保存的默认策略，不代表实际测得性能；老客户端及已有会话可能不应用新值。</p>
      <button class="btn btn-primary" :disabled="saving || !loaded" @click="saveConfig">{{saving?'保存中…':'保存全局配置'}}</button>
    </section>
    <section v-else class="card detail"><h3>数据库与迁移</h3><div class="notice">当前实际存储引擎：SQLite</div><p>PostgreSQL / MySQL 驱动及迁移功能尚未完成，不提供假切换按钮。</p><ol><li>创建源库一致性备份</li><li>验证目标库与版本</li><li>试迁移并核对数据、主键和外键</li><li>暂停写入、确认切流，保留源库用于回滚</li></ol><p class="muted">数据库切换是一项独立运维操作，不随普通配置保存触发。</p></section>
  </div>
</template>
<script setup lang="ts">
import { onMounted, reactive, ref, computed } from 'vue';
import { apiRequest, formatDeviceCode, type DeviceItem } from '../api';
const emit = defineEmits<{(e:'open-remote',payload:{deviceId:string;password:string;openFiles:boolean}):void;(e:'open-mstsc',payload:{deviceId:string;password:string}):void;(e:'toast',msg:string):void}>();
const tabs = [{id:'overview', label:'平台总览'},{id:'devices',label:'设备管理'},{id:'users',label:'用户管理'},{id:'settings',label:'全局配置'},{id:'database',label:'数据库'}];
const tab = ref('overview'), loading=ref(false), saving=ref(false), loaded=ref(false), loadError=ref(''), refreshed=ref(''), query=ref(''), userQuery=ref('');
const overview = reactive({online_hosts:0,active_sessions:0,total_devices:0,total_users:0,db_mode:'sqlite',version:'',uptime_secs:0});
const cfg = reactive({brand_name:'UULink 远程',public_url:'',allow_register:false,default_fps:60,default_quality:82});
const allDevices=ref<DeviceItem[]>([]);
const allUsers=ref<{id:number;username:string;role:string;created_at:string}[]>([]);
const filteredDevices=computed(()=>allDevices.value.filter(d=>[d.device_id,d.name,d.remark,d.os].join(' ').toLowerCase().includes(query.value.trim().toLowerCase())));
const filteredUsers=computed(()=>allUsers.value.filter(u=>[u.username,u.role].join(' ').toLowerCase().includes(userQuery.value.trim().toLowerCase())));
const uptime=computed(()=>{const t=overview.uptime_secs;return t>=86400?Math.floor(t/86400)+'天':Math.floor(t/3600)+'小时 '+Math.floor(t%3600/60)+'分'});
function formatDate(value:string|undefined){if(!value)return '—';const d=new Date(value);return isNaN(d.getTime())?'—':d.toLocaleString();}
async function loadAll(){
  if(loading.value)return;loading.value=true;loadError.value='';
  try{
    const [ov,cf,dv,uv]=await Promise.all([apiRequest('/api/admin/overview'),apiRequest('/api/admin/config'),apiRequest('/api/admin/devices'),apiRequest('/api/admin/users')]);
    Object.assign(overview,ov);cfg.brand_name=cf.brand_name;cfg.public_url=cf.public_url;cfg.allow_register=cf.allow_register;cfg.default_fps=cf.default_fps;cfg.default_quality=cf.default_quality;
    allDevices.value=dv.devices||[];allUsers.value=uv.users||[];loaded.value=true;refreshed.value=new Date().toLocaleString();
  } catch(e:any){loadError.value=e.message||'加载管理数据失败';loaded.value=false;emit('toast',loadError.value)} finally{loading.value=false}
}
async function saveConfig(){if(saving.value)return;saving.value=true;try{await apiRequest('/api/admin/config',{method:'PUT',body:JSON.stringify(cfg)});emit('toast','配置已保存');await loadAll()}catch(e:any){emit('toast',e.message||'保存失败')}finally{saving.value=false}}
onMounted(loadAll);
</script>
<style scoped>
.admin-wrap{height:100%;overflow-y:auto;padding:24px 26px 36px;display:flex;flex-direction:column;gap:18px}.admin-head,.section-head{display:flex;justify-content:space-between;align-items:center;gap:14px;flex-wrap:wrap}.admin-head h2{font-size:24px;margin:6px 0}.admin-head p,.muted{font-size:13px;color:var(--text-3);line-height:1.7}.eyebrow{font-size:12px;font-weight:700;letter-spacing:.12em;color:var(--primary)}.tabs{display:flex;gap:8px;flex-wrap:wrap}.tabs .selected{background:var(--primary);color:#fff}.stat-grid{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:12px}.stat-card{padding:18px;display:flex;flex-direction:column;gap:8px}.stat-card span,.stat-card small{font-size:13px;color:var(--text-3)}.stat-card strong{font-size:25px;color:var(--primary);line-height:1.2}.detail{padding:20px;margin-top:10px}.detail h3{margin:0 0 15px;font-size:16px}.cfg-grid{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:14px}.table-wrap{overflow-x:auto}table{width:100%;border-collapse:collapse;font-size:13px;white-space:nowrap}th,td{text-align:left;padding:12px;border-bottom:1px solid var(--border)}th{color:var(--text-3);background:var(--bg-soft)}.search{max-width:220px}.notice{border-radius:8px;background:var(--bg-soft);padding:12px}.error{color:#d65b59}dl{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:12px}dt{color:var(--text-3);font-size:13px}dd{margin:5px 0 0;font-weight:600}li{margin:8px 0}@media(max-width:780px){.admin-wrap{padding:14px}.stat-grid{grid-template-columns:repeat(2,minmax(0,1fr))}.cfg-grid{grid-template-columns:1fr}.stat-card strong{font-size:22px}}
</style>
