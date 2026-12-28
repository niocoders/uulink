import { isTauriEnv } from './tauri-bridge';
import {normalizeServerUrl,needsHttpConsent,httpConsentGranted,confirmHttpConsent} from './server-origin.mjs';
export {normalizeServerUrl,needsHttpConsent};
export function insecureHttpApproved(origin:string):boolean{return httpConsentGranted(origin,sessionStorage);}
export function approveInsecureHttp(origin:string):boolean{return confirmHttpConsent(origin,sessionStorage,approved=>window.confirm('HTTP 明文连接：'+approved+'\n账号密码、设备信息和远控内容可能被网络中的第三方读取或篡改。仅在可信内网/VPN使用；仍要继续吗？'));}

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
    return normalizeServerUrl(String(envUrl))||'http://127.0.0.1:9527';
  }
  if (!isTauriEnv() && typeof window !== 'undefined' && window.location.origin.startsWith('http')) {
    return window.location.origin;
  }
  return 'http://127.0.0.1:9527';
}

export function hasCustomServer(): boolean {
  return Boolean(localStorage.getItem(LS_SERVER));
}

export function getServerBaseUrl(): string {
  const saved=localStorage.getItem(LS_SERVER);
  return saved?(normalizeServerUrl(saved)||saved.trim()):getDefaultServerUrl();
}

export function setServerBaseUrl(url: string) {
  const previous=getServerBaseUrl();
  const clean=normalizeServerUrl(url);
  if(url.trim()&&!clean)throw new Error('服务器地址格式错误，支持 HTTP 或 HTTPS 完整来源');
  const next=clean||getDefaultServerUrl();
  if(!insecureHttpApproved(next))throw new Error('请先确认 HTTP 明文连接风险');
  if(next!==previous){setToken('');localStorage.removeItem(LS_RECENT);}
  if(clean)localStorage.setItem(LS_SERVER,clean);else localStorage.removeItem(LS_SERVER);
}

export function getToken(): string {
  const origin=getServerBaseUrl();
  return insecureHttpApproved(origin)&&sessionStorage.getItem(TOKEN_ORIGIN)===origin?sessionStorage.getItem(LS_TOKEN)||'':'';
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
  if(!normalizeServerUrl(base))throw new Error('服务器地址格式错误，请填写 HTTP 或 HTTPS 来源。');
  const publicStatus=(path==='/api/setup/status'||path==='/api/health')&&(!options.method||options.method.toUpperCase()==='GET')&&!options.body&&!options.headers;
  // Only unauthenticated read-only status probes are exempt from local HTTP consent.
  if(!publicStatus&&!approveInsecureHttp(base))throw new Error('未确认 HTTP 明文连接，未发送登录或控制请求');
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
    resp = await fetch(`${base}${path}`, { ...options, headers, redirect:'error' });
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
    const resp = await fetch(`${clean}/api/setup/status`, { signal: ctrl.signal, redirect:'error', credentials:'omit' });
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
