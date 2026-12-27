<template>
  <div class="wizard-bg">
    <div class="wizard-card">
      <div class="wizard-head">
        <div class="logo-badge">UU</div>
        <div>
          <h1>UULink 服务端初始化向导</h1>
          <p>超轻量 Rust 单体架构（常驻 ~25MB），几秒钟即可完成部署，无需手动折腾数据库</p>
        </div>
      </div>

      <div class="mode-tabs">
        <button
          class="tab-btn"
          :class="{ active: mode === 'auto' }"
          @click="mode = 'auto'"
        >
          ⚡ 一键自动安装（推荐 · 内置 SQLite）
        </button>
        <button
          class="tab-btn"
          :class="{ active: mode === 'custom' }"
          @click="mode = 'custom'"
        >
          ⚙️ 自定义数据库与网络配置
        </button>
      </div>

      <div class="form-grid">
        <div class="field">
          <label>品牌名称</label>
          <input
            v-model="brandName"
            class="input"
            placeholder="例如：UULink 远程 / 公司远控中心"
          />
        </div>

        <div class="field">
          <label>公网访问地址（用于生成 .rdp 与客户端配置，可留空自动识别）</label>
          <input
            v-model="publicUrl"
            class="input"
            placeholder="例如：https://desk.example.com 或 http://1.2.3.4:9527"
          />
        </div>

        <div class="field-row">
          <div class="field">
            <label>管理员用户名 *</label>
            <input
              v-model="adminUsername"
              class="input"
              placeholder="admin"
            />
          </div>
          <div class="field">
            <label>管理员密码（至少 6 位）*</label>
            <input
              v-model="adminPassword"
              type="password"
              class="input"
              placeholder="请输入强密码"
            />
          </div>
        </div>

        <template v-if="mode === 'custom'">
          <div class="divider">数据库配置</div>
          <div class="field-row">
            <div class="field">
              <label>数据库引擎</label>
              <select
                v-model="dbMode"
                class="select"
              >
                <option value="sqlite">内置 SQLite（零依赖，推荐）</option>
                <option value="mysql">外部 MySQL 8</option>
                <option value="postgres">外部 PostgreSQL</option>
              </select>
            </div>
            <div
              v-if="dbMode === 'sqlite'"
              class="field"
            >
              <label>SQLite 数据文件路径</label>
              <input
                v-model="sqlitePath"
                class="input"
                placeholder="data/uulink.db"
              />
            </div>
            <div
              v-else
              class="field"
            >
              <label>数据库主机与端口</label>
              <div style="display: flex; gap: 8px">
                <input
                  v-model="dbHost"
                  class="input"
                  placeholder="127.0.0.1"
                />
                <input
                  v-model.number="dbPort"
                  type="number"
                  class="input"
                  style="width: 100px"
                  :placeholder="dbMode === 'postgres' ? '5432' : '3306'"
                />
              </div>
            </div>
          </div>

          <div
            v-if="dbMode !== 'sqlite'"
            class="field"
          >
            <label>外部数据库连接串 (DSN，可选保存)</label>
            <input
              v-model="externalDsn"
              class="input"
              placeholder="mysql://user:pass@host:3306/uulink"
            />
          </div>

          <div class="test-bar">
            <button
              class="btn btn-sm"
              :disabled="testingDb"
              @click="handleTestDb"
            >
              {{ testingDb ? '检测中...' : '🔍 测试数据库连通性' }}
            </button>
            <span
              v-if="dbTestMsg"
              :style="{ color: dbTestOk ? '#4ade80' : '#f87171', fontSize: '12px' }"
            >
              {{ dbTestMsg }}
            </span>
          </div>

          <div class="divider">P2P / TURN 中继与安全策略</div>
          <div class="field-row">
            <div class="field">
              <label>自建 TURN 地址（可选，如 turn:1.2.3.4:3478）</label>
              <input
                v-model="turnUrls"
                class="input"
                placeholder="留空默认使用内置高速中继 + 公共 STUN"
              />
            </div>
            <div class="field">
              <label>允许新用户自助注册</label>
              <select
                v-model="allowRegister"
                class="select"
              >
                <option :value="true">允许自助注册</option>
                <option :value="false">仅管理员开通</option>
              </select>
            </div>
          </div>
          <div
            v-if="turnUrls"
            class="field-row"
          >
            <div class="field">
              <label>TURN 用户名</label>
              <input
                v-model="turnUsername"
                class="input"
                placeholder="uulink"
              />
            </div>
            <div class="field">
              <label>TURN 密码</label>
              <input
                v-model="turnCredential"
                type="password"
                class="input"
              />
            </div>
          </div>
        </template>
      </div>

      <div
        v-if="errorMsg"
        class="err-box"
      >
        {{ errorMsg }}
      </div>

      <div class="wizard-foot">
        <div class="hint">
          {{
            mode === 'auto'
              ? '自动模式将创建 data/uulink.db 并随机生成 256 位 JWT 密钥，无需重启即可使用'
              : '所有配置将写入 data/config.toml，后续可随时在管理后台热更新'
          }}
        </div>
        <button
          class="btn btn-primary"
          style="height: 42px; padding: 0 26px"
          :disabled="submitting"
          @click="handleSubmit"
        >
          {{ submitting ? '正在初始化...' : mode === 'auto' ? '⚡ 一键完成安装并进入控制台' : '保存配置并启动系统' }}
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue';
import { apiRequest, setToken, type UserInfo } from '../api';

const emit = defineEmits<{
  (e: 'completed', payload: { user: UserInfo; brandName: string }): void;
}>();

const mode = ref<'auto' | 'custom'>('auto');
const brandName = ref('UULink 远程');
const publicUrl = ref(
  typeof window !== 'undefined' && window.location.origin.startsWith('http')
    ? window.location.origin
    : ''
);
const adminUsername = ref('admin');
const adminPassword = ref('');

const dbMode = ref<'sqlite' | 'mysql' | 'postgres'>('sqlite');
const sqlitePath = ref('data/uulink.db');
const dbHost = ref('127.0.0.1');
const dbPort = ref(3306);
const externalDsn = ref('');
const allowRegister = ref(true);
const turnUrls = ref('');
const turnUsername = ref('');
const turnCredential = ref('');

const testingDb = ref(false);
const dbTestOk = ref(false);
const dbTestMsg = ref('');
const submitting = ref(false);
const errorMsg = ref('');

async function handleTestDb() {
  testingDb.value = true;
  dbTestMsg.value = '';
  try {
    const res = await apiRequest('/api/setup/test-db', {
      method: 'POST',
      body: JSON.stringify({
        db_mode: dbMode.value,
        sqlite_path: sqlitePath.value,
        host: dbHost.value,
        port: dbPort.value,
      }),
    });
    dbTestOk.value = true;
    dbTestMsg.value = res.message || '连接测试成功';
  } catch (e: any) {
    dbTestOk.value = false;
    dbTestMsg.value = e.message || '连接失败';
  } finally {
    testingDb.value = false;
  }
}

async function handleSubmit() {
  errorMsg.value = '';
  if (adminUsername.value.trim().length < 3) {
    errorMsg.value = '管理员用户名至少 3 个字符';
    return;
  }
  if (adminPassword.value.length < 6) {
    errorMsg.value = '管理员密码至少 6 位';
    return;
  }
  submitting.value = true;
  try {
    const res = await apiRequest('/api/setup/complete', {
      method: 'POST',
      body: JSON.stringify({
        mode: mode.value,
        admin_username: adminUsername.value.trim(),
        admin_password: adminPassword.value,
        brand_name: brandName.value.trim(),
        public_url: publicUrl.value.trim(),
        db_mode: dbMode.value,
        sqlite_path: sqlitePath.value.trim(),
        external_db_dsn: externalDsn.value.trim(),
        allow_register: allowRegister.value,
        turn_urls: turnUrls.value.trim(),
        turn_username: turnUsername.value.trim(),
        turn_credential: turnCredential.value.trim(),
      }),
    });
    setToken(res.token);
    emit('completed', {
      user: res.user,
      brandName: res.brand_name || brandName.value,
    });
  } catch (e: any) {
    errorMsg.value = e.message || '初始化失败';
  } finally {
    submitting.value = false;
  }
}
</script>

<style scoped>
.wizard-bg {
  width: 100%;
  height: 100%;
  overflow-y: auto;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 28px 16px;
  background: radial-gradient(circle at 80% 15%, rgba(59, 130, 246, 0.16), transparent 45%),
    radial-gradient(circle at 15% 85%, rgba(6, 182, 212, 0.12), transparent 45%),
    #090d16;
}
.wizard-card {
  width: 680px;
  max-width: 100%;
  background: #121a2b;
  border: 1px solid rgba(148, 163, 184, 0.2);
  border-radius: 18px;
  padding: 28px 30px;
  box-shadow: 0 24px 64px rgba(0, 0, 0, 0.55);
}
.wizard-head {
  display: flex;
  align-items: center;
  gap: 14px;
  margin-bottom: 22px;
}
.logo-badge {
  width: 48px;
  height: 48px;
  border-radius: 14px;
  background: linear-gradient(135deg, #3b82f6, #06b6d4);
  display: flex;
  align-items: center;
  justify-content: center;
  font-weight: 800;
  font-size: 18px;
  color: #fff;
  flex-shrink: 0;
}
.wizard-head h1 {
  margin: 0;
  font-size: 20px;
}
.wizard-head p {
  margin: 4px 0 0;
  font-size: 12px;
  color: #94a3b8;
}
.mode-tabs {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
  margin-bottom: 20px;
}
.tab-btn {
  height: 42px;
  border-radius: 10px;
  border: 1px solid var(--border);
  background: #0d1322;
  color: #94a3b8;
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.16s ease;
}
.tab-btn.active {
  background: rgba(59, 130, 246, 0.16);
  border-color: #3b82f6;
  color: #f8fafc;
}
.form-grid {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.field-row {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
}
.field label {
  display: block;
  font-size: 12px;
  color: #94a3b8;
  margin-bottom: 6px;
}
.divider {
  font-size: 12px;
  font-weight: 600;
  color: #60a5fa;
  border-bottom: 1px solid var(--border);
  padding-bottom: 6px;
  margin-top: 6px;
}
.test-bar {
  display: flex;
  align-items: center;
  gap: 12px;
}
.err-box {
  margin-top: 14px;
  padding: 10px 14px;
  border-radius: 10px;
  background: rgba(239, 68, 68, 0.14);
  border: 1px solid rgba(239, 68, 68, 0.35);
  color: #fca5a5;
  font-size: 13px;
}
.wizard-foot {
  margin-top: 22px;
  padding-top: 16px;
  border-top: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  flex-wrap: wrap;
}
.hint {
  font-size: 12px;
  color: #64748b;
  flex: 1;
}
</style>
