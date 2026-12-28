import { isTauriEnv } from './tauri-bridge';

const LS_SERVER = 'uulink_server_url';
const LS_TOKEN = 'uulink_auth_token';
const TOKEN_ORIGIN = 'uulink_auth_origin';
// Never import a legacy durable bearer into a new process. Re-authenticate after upgrade.
localStorage.removeItem(LS_TOKEN);
const LS_RECENT = 'uulink_recent_devices';
export const LS_DEFAULT_PRESET = 'uulink_default_preset';

export function getDefaultServerUrl(): string {
  const envUrl = (import.meta as any).env?.VITE_SERVER_URL;
  if (envUrl && String(envUrl).trim()) {
    return String(envUrl).trim().replace(/\/+$/, '');
  }
  if (!isTauriEnv() && typeof window !== 'undefined' && window.location.origin.startsWith('http')) {
    return window.location.origin;
  }
  return 'http://127.0.0.1:9527';
}

export function hasCustomServer(): boolean {
  return Boolean(localStorage.getItem(LS_SERVER));
}

export function normalizeServerUrl(url: string): string {
  let clean=url.trim();
  if(!clean)return '';
  if(!/^https?:\/\//i.test(clean)){
    clean=(/^(localhost|127\.0\.0\.1|\[::1\])(?::\d+)?\/?$/i.test(clean)?'http://':'https://')+clean;
  }
  try{
    const parsed=new URL(clean);
    if(!['http:','https:'].includes(parsed.protocol)||parsed.username||parsed.password||parsed.pathname!=='/'||parsed.search||parsed.hash)return '';
    if(parsed.protocol==='http:'&&!['localhost','127.0.0.1','[::1]'].includes(parsed.hostname))return '';
    return parsed.origin;
  }catch{return ''}
}

export function getServerBaseUrl(): string {
  const saved=localStorage.getItem(LS_SERVER);
  return saved?.trim().replace(/\/+$/,'')||getDefaultServerUrl();
}

export function setServerBaseUrl(url: string) {
  const previous=getServerBaseUrl();
  const clean=normalizeServerUrl(url);
  if(url.trim()&&!clean)throw new Error('远程服务地址必须为 HTTPS，仅本机回环允许 HTTP');
  const next=clean||getDefaultServerUrl();
  if(next!==previous){setToken('');localStorage.removeItem(LS_RECENT);}
  if(clean)localStorage.setItem(LS_SERVER,clean);else localStorage.removeItem(LS_SERVER);
}

export function getToken(): string {
  return sessionStorage.getItem(TOKEN_ORIGIN)===getServerBaseUrl()?sessionStorage.getItem(LS_TOKEN)||'':'';
}

export function setToken(token: string) {
  localStorage.removeItem(LS_TOKEN);
  if(token){sessionStorage.setItem(TOKEN_ORIGIN,getServerBaseUrl());sessionStorage.setItem(LS_TOKEN,token);}
  else{sessionStorage.removeItem(LS_TOKEN);sessionStorage.removeItem(TOKEN_ORIGIN);}
}

export function getWsBaseUrl(): string {
  const base = getServerBaseUrl();
  if (base.startsWith('https://')) return base.replace(/^https:\/\//, 'wss://');
  return base.replace(/^http:\/\//, 'ws://');
}

export async function apiRequest<T = any>(path: string, options: RequestInit = {}): Promise<T> {
  const base = getServerBaseUrl();
  if(!normalizeServerUrl(base))throw new Error('服务器地址不安全或格式错误。请使用 HTTPS，或本机回环 HTTP。');
  const token = getToken();
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...((options.headers as Record<string, string>) || {}),
  };
  if (token) {
    headers.Authorization = `Bearer ${token}`;
  }
  let resp: Response;
  try {
    resp = await fetch(`${base}${path}`, { ...options, headers });
  } catch {
    throw new Error('无法连接服务器，请在「设置 - 服务器设置」中检查地址');
  }
  const data = await resp.json().catch(() => ({}));
  if (!resp.ok) {
    throw new Error((data as any).error || `请求失败 (HTTP ${resp.status})`);
  }
  return data as T;
}

export interface SetupStatus {
  initialized: boolean;
  brand_name: string;
  version: string;
  db_mode: string;
  allow_register: boolean;
  public_url: string;
  online_hosts: number;
}

/** 探测任意服务器地址是否为可用的 UULink 服务端 */
export async function probeServer(url: string, timeoutMs = 5000): Promise<SetupStatus> {
  const clean = normalizeServerUrl(url);
  if (!clean) throw new Error('请输入服务器地址');
  const ctrl = new AbortController();
  const timer = window.setTimeout(() => ctrl.abort(), timeoutMs);
  try {
    const resp = await fetch(`${clean}/api/setup/status`, { signal: ctrl.signal });
    if (!resp.ok) throw new Error(`服务器返回 HTTP ${resp.status}`);
    const data = (await resp.json()) as SetupStatus;
    if (typeof data.initialized !== 'boolean') throw new Error('该地址不是 UULink 服务端');
    return data;
  } catch (e: any) {
    if (e?.name === 'AbortError') throw new Error('连接超时，请检查地址、端口与防火墙');
    throw new Error(e?.message && !String(e.message).includes('fetch') ? e.message : '无法连接到该服务器');
  } finally {
    clearTimeout(timer);
  }
}

export interface UserInfo {
  id: number;
  username: string;
  role: string;
}

export interface DeviceItem {
  device_id: string;
  owner_id: number | null;
  name: string;
  remark: string;
  os: string;
  online: boolean;
  active_viewers?: number;
  monitors: Array<{
    id: number;
    name: string;
    width: number;
    height: number;
    is_primary: boolean;
  }>;
  last_ip?: string;
  last_seen: string;
}

export interface RecentItem {
  id: string;
  ts: number;
}

export function getRecent(): RecentItem[] {
  try {
    const raw = localStorage.getItem(LS_RECENT);
    const list = raw ? (JSON.parse(raw) as RecentItem[]) : [];
    return Array.isArray(list) ? list : [];
  } catch {
    return [];
  }
}

export function addRecent(id: string) {
  const list = getRecent().filter((r) => r.id !== id);
  list.unshift({ id, ts: Date.now() });
  localStorage.setItem(LS_RECENT, JSON.stringify(list.slice(0, 12)));
}

export function removeRecent(id: string) {
  const list = getRecent().filter((r) => r.id !== id);
  localStorage.setItem(LS_RECENT, JSON.stringify(list));
}

export function formatDeviceCode(id: string): string {
  const s = String(id || '');
  if (s.length === 8) return `${s.slice(0, 2)} ${s.slice(2, 5)} ${s.slice(5)}`;
  if (s.length === 9) return `${s.slice(0, 3)} ${s.slice(3, 6)} ${s.slice(6)}`;
  return s;
}
