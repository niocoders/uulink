// Tauri v2 原生桥接层（在浏览器 Web 端自动降级为安全 no-op）

export interface LocalMonitor {
  id: number;
  name: string;
  width: number;
  height: number;
  is_primary: boolean;
}

export interface HostInfo {
  device_id: string;
  hostname: string;
  os: string;
  access_password: string;
  monitors: LocalMonitor[];
  rdp_enabled: boolean;
  agent_running: boolean;
  privacy_active: boolean;
  agent_connected: boolean;
  active_viewers: number;
}

export interface LocalHostStatus {running:boolean;connected:boolean;stopping:boolean;active_viewers:number}

export interface UpdateStatus {
  current_version: string;
  latest_version: string | null;
  state: string;
  message: string;
  auto_update: boolean;
  verified: boolean;
  can_download: boolean;
  can_install: boolean;
  downloaded_path: string | null;
}

export function isTauriEnv(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const internals = (window as any).__TAURI_INTERNALS__;
  if (!internals || typeof internals.invoke !== 'function') {
    throw new Error('当前非桌面客户端环境');
  }
  return internals.invoke(cmd, args || {});
}

export const desktopBridge = {
  isDesktop: isTauriEnv,

  async getHostInfo(): Promise<HostInfo | null> {
    if (!isTauriEnv()) return null;
    return tauriInvoke<HostInfo>('get_host_info');
  },

  async startHostAgent(params: {
    serverUrl: string;
    token: string;
    accessPassword: string;
    confirmed: boolean;
    allowInsecureHttp: boolean;
  }): Promise<void> {
    if (!isTauriEnv()) return;
    await tauriInvoke('start_host_agent', params);
  },

  async getLocalHostStatus(): Promise<LocalHostStatus | null> {
    if(!isTauriEnv())return null;
    return tauriInvoke<LocalHostStatus>('get_local_host_status');
  },

  async stopHostAgent(): Promise<void> {
    if (!isTauriEnv()) return;
    await tauriInvoke('stop_host_agent');
  },

  async updateAccessPassword(password: string): Promise<void> {
    if (!isTauriEnv()) return;
    await tauriInvoke('update_access_password', { password });
  },

  async setPrivacyScreen(enabled: boolean): Promise<boolean> {
    if (!isTauriEnv()) return false;
    return tauriInvoke<boolean>('set_privacy_screen', { enabled });
  },

  async checkRdpStatus(): Promise<boolean> {
    if (!isTauriEnv()) return false;
    return tauriInvoke<boolean>('check_rdp_status');
  },

  async enableWindowsRdp(): Promise<string> {
    if (!isTauriEnv()) return '仅 Windows 桌面客户端支持';
    return tauriInvoke<string>('enable_windows_rdp');
  },

  async launchMstsc(address: string): Promise<string> {
    if (!isTauriEnv()) return '请点击下载 .rdp 文件后双击打开';
    return tauriInvoke<string>('launch_mstsc', { address });
  },

  async getUpdateStatus(): Promise<UpdateStatus | null> {
    if (!isTauriEnv()) return null;
    return tauriInvoke<UpdateStatus>('get_update_status');
  },

  async downloadVerifiedUpdate(version: string): Promise<UpdateStatus> {
    return tauriInvoke<UpdateStatus>('download_verified_update', { version });
  },
  async installVerifiedUpdate(): Promise<UpdateStatus> {
    return tauriInvoke<UpdateStatus>('install_verified_update');
  },
  async setControllerBusy(busy:boolean):Promise<void>{
    if(isTauriEnv())await tauriInvoke('set_controller_busy',{busy});
  },
  async markRdpUsed():Promise<void>{
    if(isTauriEnv())await tauriInvoke('mark_rdp_used');
  },
  async checkUpdateNow(): Promise<UpdateStatus | null> {
    if (!isTauriEnv()) return null;
    return tauriInvoke<UpdateStatus>('check_update_now');
  },

  async startDragging(): Promise<void> {
    if (!isTauriEnv()) return;
    await tauriInvoke('window_start_dragging');
  },

  async minimizeWindow(): Promise<void> {
    if (!isTauriEnv()) return;
    await tauriInvoke('window_minimize');
  },

  async toggleMaximizeWindow(): Promise<void> {
    if (!isTauriEnv()) return;
    await tauriInvoke('window_toggle_maximize');
  },

  async closeWindow(): Promise<void> {
    if (!isTauriEnv()) return;
    await tauriInvoke('window_close');
  },
};
