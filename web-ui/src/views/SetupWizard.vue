<template>
  <div class="wizard-bg">
    <div class="wizard-card">
      <div class="wizard-head">
        <div class="logo-badge">
          <svg
            viewBox="0 0 24 24"
            width="24"
            height="24"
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
          <h1>欢迎使用 UULink 服务端初始化向导</h1>
          <p>超轻量 Rust 单体架构（常驻 ~25MB），免预先部署数据库，几秒即可上线</p>
        </div>
      </div>

      <div class="mode-tabs">
        <button
          class="tab-btn"
          :class="{ active: mode === 'auto' }"
          @click="mode = 'auto'"
        >
          ⚡ 一键自动安装（推荐 · 内置 SQLite 零依赖）
        </button>
        <button
          class="tab-btn"
          :class="{ active: mode === 'custom' }"
          @click="mode = 'custom'"
        >
          ⚙️ 自定义数据库与网络参数
        </button>
      </div>

      <div class="form-grid">
        <div class="field-row">
          <div class="field">
            <label class="field-label">品牌名称</label>
            <input
              v-model="brandName"
              class="input"
              placeholder="例如：UULink 远程"
            />
          </div>
          <div class="field">
            <label class="field-label">公网访问地址（生成 .rdp 使用，可自动识别）</label>
            <input
              v-model="publicUrl"
              class="input"
              placeholder="http://你的服务器IP:9527"
            />
          </div>
        </div>

        <div class="field-row">
          <div class="field">
            <label class="field-label">管理员账号 *</label>
            <input
              v-model="adminUsername"
              class="input"
              placeholder="admin"
            />
          </div>
          <div class="field">
            <label class="field-label">管理员密码（至少 6 位）*</label>
            <input
              v-model="adminPassword"
              type="password"
              class="input"
              placeholder="请设置管理员密码"
              @keyup.enter="handleSubmit"
            />
          </div>
        </div>

        <template v-if="mode === 'custom'">
          <div class="divider">数据存储配置</div>
          <div class="field-row">
            <div class="field">
              <label class="field-label">数据库类型</label>
              <select
                v-model="dbMode"
                class="select"
              >
                <option value="sqlite">内置 SQLite（零依赖，强烈推荐）</option>
                <option value="mysql" disabled>外部 MySQL（初始化后在维护后台迁移）</option>
                <option value="postgres" disabled>外部 PostgreSQL（初始化后在维护后台迁移）</option>
              </select>
            </div>
            <div
              v-if="dbMode === 'sqlite'"
              class="field"
            >
              <label class="field-label">SQLite 文件路径</label>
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
              <label class="field-label">数据库主机与端口</label>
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
                  style="width: 96px"
                  :placeholder="dbMode === 'postgres' ? '5432' : '3306'"
                />
              </div>
            </div>
          </div>

          <div
            v-if="dbMode !== 'sqlite'"
            class="field"
          >
            <label class="field-label">外部连接串 (DSN，可选)</label>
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
              {{ testingDb ? '正在检测...' : '测试数据库连通性' }}
            </button>
            <span
              v-if="dbTestMsg"
              :style="{ color: dbTestOk ? 'var(--primary)' : 'var(--danger)', fontSize: '12px' }"
            >
              {{ dbTestMsg }}
            </span>
          </div>

          <div class="divider">P2P / TURN 中继与注册权限</div>
          <div class="field-row">
            <div class="field">
              <label class="field-label">自建 TURN 服务器（可选）</label>
              <input
                v-model="turnUrls"
                class="input"
                placeholder="例如 turn:1.2.3.4:3478，留空用内置中继"
              />
            </div>
            <div class="field">
              <label class="field-label">用户注册策略</label>
              <select
                v-model="allowRegister"
                class="select"
              >
                <option :value="true">开放自助注册</option>
                <option :value="false">仅管理员后台添加</option>
              </select>
            </div>
          </div>
          <div
            v-if="turnUrls"
            class="field-row"
          >
            <div class="field">
              <label class="field-label">TURN 用户名</label>
              <input
                v-model="turnUsername"
                class="input"
              />
            </div>
            <div class="field">
              <label class="field-label">TURN 密码</label>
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
              ? '自动创建本地 SQLite 数据库并生成 256 位随机密钥，完成后无需重启直接进入主界面'
              : '配置自动持久化至 data/config.toml，后续可在管理台随时在线修改'
          }}
        </div>
        <button
          class="btn btn-primary btn-lg"
          style="padding: 0 28px"
          :disabled="submitting"
          @click="handleSubmit"
        >
          {{ submitting ? '正在初始化...' : mode === 'auto' ? '一键完成安装' : '保存配置并启动' }}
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
    dbTestMsg.value = res.message || '连接测试通过';
  } catch (e: any) {
    dbTestOk.value = false;
    dbTestMsg.value = e.message || '连接测试失败';
  } finally {
    testingDb.value = false;
  }
}

async function handleSubmit() {
  errorMsg.value = '';
  if (adminUsername.value.trim().length < 3) {
    errorMsg.value = '管理员账号至少 3 个字符';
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
  background: linear-gradient(135deg, #eafaf2 0%, #f2f4f7 50%, #eef3ff 100%);
}
.wizard-card {
  width: 680px;
  max-width: 100%;
  background: #fff;
  border: 1px solid var(--border);
  border-radius: 16px;
  padding: 28px 32px;
  box-shadow: 0 16px 48px rgba(16, 24, 40, 0.08);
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
  border-radius: 13px;
  background: linear-gradient(135deg, #00b96b, #00c2a8);
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  box-shadow: 0 6px 18px rgba(0, 185, 107, 0.25);
}
.wizard-head h1 {
  margin: 0;
  font-size: 19px;
  color: var(--text-1);
}
.wizard-head p {
  margin: 4px 0 0;
  font-size: 12px;
  color: var(--text-3);
}
.mode-tabs {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
  padding: 4px;
  background: var(--bg-input);
  border-radius: 10px;
  margin-bottom: 20px;
}
.tab-btn {
  height: 38px;
  border-radius: 8px;
  border: none;
  background: transparent;
  color: var(--text-2);
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.15s ease;
}
.tab-btn.active {
  background: #fff;
  color: var(--primary);
  font-weight: 600;
  box-shadow: 0 2px 6px rgba(16, 24, 40, 0.06);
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
.divider {
  font-size: 12px;
  font-weight: 600;
  color: var(--primary);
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
  border-radius: 8px;
  background: #fff1f0;
  color: var(--danger);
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
  color: var(--text-3);
  flex: 1;
}

.wizard-bg{background:var(--bg-base);align-items:flex-start;padding:36px 16px}
.wizard-card{margin:auto 0;box-shadow:var(--shadow);border-radius:var(--radius)}
.logo-badge{background:var(--primary);box-shadow:none}
.wizard-head{align-items:flex-start}
.wizard-head h1{font-size:23px}
.wizard-head p{font-size:13px;line-height:1.6}
.mode-tabs{border:1px solid var(--border)}
.test-bar{flex-wrap:wrap}
@media(max-width:700px){.wizard-bg{padding:15px 12px}.wizard-card{padding:20px 17px;margin:0}.field-row{grid-template-columns:1fr}.wizard-foot{align-items:stretch}.hint{flex:1 1 100%}.wizard-foot .btn{width:100%}.wizard-head h1{font-size:19px}}
</style>
