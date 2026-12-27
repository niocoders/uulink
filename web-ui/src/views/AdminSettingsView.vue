<template>
  <div class="admin-wrap">
    <div class="page-head">
      <h2>服务端管理控制台</h2>
      <button
        class="btn btn-sm"
        @click="loadAll"
      >
        刷新数据
      </button>
    </div>

    <div class="stat-grid">
      <div class="card stat-card">
        <div class="s-label">在线被控主机</div>
        <div class="s-val mono">{{ overview.online_hosts }}</div>
      </div>
      <div class="card stat-card">
        <div class="s-label">活跃远控会话</div>
        <div class="s-val mono">{{ overview.active_sessions }}</div>
      </div>
      <div class="card stat-card">
        <div class="s-label">注册设备 / 用户</div>
        <div class="s-val mono">{{ overview.total_devices }} / {{ overview.total_users }}</div>
      </div>
      <div class="card stat-card">
        <div class="s-label">数据存储引擎</div>
        <div class="s-val">{{ overview.db_mode?.toUpperCase() || 'SQLITE' }}</div>
      </div>
    </div>

    <section class="card">
      <h3 class="sec-title">系统参数热配置（保存即时生效，无需重启服务端）</h3>
      <div class="cfg-grid">
        <div>
          <label class="field-label">品牌名称</label>
          <input
            v-model="cfg.brand_name"
            class="input"
          />
        </div>
        <div>
          <label class="field-label">公网访问地址（用于生成 MSTSC .rdp 地址）</label>
          <input
            v-model="cfg.public_url"
            class="input"
            placeholder="http://你的服务器IP:9527"
          />
        </div>
        <div>
          <label class="field-label">新用户注册策略</label>
          <select
            v-model="cfg.allow_register"
            class="select"
          >
            <option :value="true">允许自助注册</option>
            <option :value="false">仅管理员创建</option>
          </select>
        </div>
        <div>
          <label class="field-label">默认目标帧率 (FPS)</label>
          <input
            v-model.number="cfg.default_fps"
            type="number"
            class="input"
          />
        </div>
      </div>
      <div style="margin-top: 16px">
        <button
          class="btn btn-primary"
          @click="saveConfig"
        >
          保存系统配置
        </button>
      </div>
    </section>

    <section class="card">
      <h3 class="sec-title">全站设备总览（支持一键网页接管与 MSTSC 直连）</h3>
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>状态</th>
              <th>设备代码</th>
              <th>名称 / 备注</th>
              <th>操作系统</th>
              <th>快捷接管</th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="d in allDevices"
              :key="d.device_id"
            >
              <td>
                <span
                  class="badge"
                  :class="d.online ? 'badge-online' : 'badge-offline'"
                >
                  <span
                    class="dot"
                    :class="d.online ? 'dot-green' : 'dot-gray'"
                  ></span>
                  {{ d.online ? '在线' : '离线' }}
                </span>
              </td>
              <td class="mono">{{ formatDeviceCode(d.device_id) }}</td>
              <td>{{ d.remark || d.name }}</td>
              <td>{{ d.os }}</td>
              <td>
                <div style="display: flex; gap: 8px">
                  <button
                    class="btn btn-primary btn-sm"
                    :disabled="!d.online"
                    @click="emit('open-remote', { deviceId: d.device_id, password: '', openFiles: false })"
                  >
                    网页接管
                  </button>
                  <button
                    class="btn btn-mstsc btn-sm"
                    :disabled="!d.online"
                    @click="emit('open-mstsc', { deviceId: d.device_id, password: '' })"
                  >
                    MSTSC 接管
                  </button>
                </div>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
  </div>
</template>

<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue';
import { apiRequest, formatDeviceCode, type DeviceItem } from '../api';

const emit = defineEmits<{
  (e: 'open-remote', payload: { deviceId: string; password: string; openFiles: boolean }): void;
  (e: 'open-mstsc', payload: { deviceId: string; password: string }): void;
  (e: 'toast', msg: string): void;
}>();

const overview = reactive({
  online_hosts: 0,
  active_sessions: 0,
  total_devices: 0,
  total_users: 0,
  db_mode: 'sqlite',
});

const cfg = reactive({
  brand_name: 'UULink 远程',
  public_url: '',
  allow_register: true,
  default_fps: 60,
});

const allDevices = ref<DeviceItem[]>([]);

async function loadAll() {
  try {
    const [ov, cf, dv] = await Promise.all([
      apiRequest('/api/admin/overview'),
      apiRequest('/api/admin/config'),
      apiRequest('/api/admin/devices'),
    ]);
    Object.assign(overview, ov);
    Object.assign(cfg, cf);
    allDevices.value = dv.devices || [];
  } catch (e: any) {
    emit('toast', e.message || '加载管理数据失败');
  }
}

async function saveConfig() {
  try {
    await apiRequest('/api/admin/config', {
      method: 'PUT',
      body: JSON.stringify(cfg),
    });
    emit('toast', '服务端配置已热更新生效');
  } catch (e: any) {
    emit('toast', e.message || '保存失败');
  }
}

onMounted(loadAll);
</script>

<style scoped>
.admin-wrap {
  height: 100%;
  overflow-y: auto;
  padding: 22px 26px 36px;
  display: flex;
  flex-direction: column;
  gap: 16px;
}
.page-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.page-head h2 {
  margin: 0;
  font-size: 18px;
}
.sec-title {
  margin: 0 0 14px;
  font-size: 15px;
  color: var(--text-1);
}
.stat-grid {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 14px;
}
@media (max-width: 780px) {
  .stat-grid {
    grid-template-columns: repeat(2, 1fr);
  }
}
.stat-card .s-label {
  font-size: 12px;
  color: var(--text-3);
}
.stat-card .s-val {
  margin-top: 8px;
  font-size: 26px;
  font-weight: 700;
  color: var(--primary);
}
.cfg-grid {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 14px;
}
.table-wrap {
  overflow-x: auto;
}
table {
  width: 100%;
  border-collapse: collapse;
  font-size: 13px;
}
th,
td {
  text-align: left;
  padding: 11px 12px;
  border-bottom: 1px solid var(--border);
}
th {
  color: var(--text-3);
  font-weight: 500;
  background: var(--bg-soft);
}
</style>
