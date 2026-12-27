import { isTauriEnv } from './tauri-bridge';

const LS_SERVER = 'uulink_server_url';
const LS_TOKEN = 'uulink_auth_token';

export function getServerBaseUrl(): string {
  const saved = localStorage.getItem(LS_SERVER);
  if (saved && saved.trim()) return saved.trim().replace(/\/+$/, '');
  const envUrl = (import.meta as any).env?.VITE_SERVER_URL;
  if (envUrl && String(envUrl).trim()) {
    return String(envUrl).trim().replace(/\/+$/, '');
  }
  if (!isTauriEnv() && typeof window !== 'undefined' && window.location.origin.startsWith('http')) {
    return window.location.origin;
  }
  return 'http://127.0.0.1:9527';
}

export function setServerBaseUrl(url: string) {
  const clean = url.trim().replace(/\/+$/, '');
  if (clean) localStorage.setItem(LS_SERVER, clean);
  else localStorage.removeItem(LS_SERVER);
}

export function getToken(): string {
  return localStorage.getItem(LS_TOKEN) || '';
}

export function setToken(token: string) {
  if (token) localStorage.setItem(LS_TOKEN, token);
  else localStorage.removeItem(LS_TOKEN);
}

export function getWsBaseUrl(): string {
  const base = getServerBaseUrl();
  if (base.startsWith('https://')) return base.replace(/^https:\/\//, 'wss://');
  return base.replace(/^http:\/\//, 'ws://');
}

export async function apiRequest<T = any>(
  path: string,
  options: RequestInit = {}
): Promise<T> {
  const base = getServerBaseUrl();
  const token = getToken();
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...((options.headers as Record<string, string>) || {}),
  };
  if (token) {
    headers.Authorization = `Bearer ${token}`;
  }
  const resp = await fetch(`${base}${path}`, {
    ...options,
    headers,
  });
  const data = await resp.json().catch(() => ({}));
  if (!resp.ok) {
    throw new Error(data.error || `请求失败 (HTTP ${resp.status})`);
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
