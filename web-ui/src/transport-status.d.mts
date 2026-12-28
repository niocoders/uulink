export type IcePath = 'direct' | 'turn' | 'unknown';
export type PeerPhase = 'waiting' | 'negotiating' | 'active' | 'fallback' | 'closed';
export type VideoSource = 'none' | 'ws' | 'rtc';
export const P2P_CONNECT_TIMEOUT_MS: number;
export const P2P_STALL_TIMEOUT_MS: number;
export function selectedIcePath(report: RTCStatsReport): { path: IcePath; rttMs: number | null };
export function p2pDeadlineExceeded(now: number, startedAt: number | null, lastRenderedAt: number | null): boolean;
export function connectionPresentation(phase: PeerPhase, source: VideoSource, path: IcePath): { label: string; tone: 'p2p' | 'relay' | 'neutral'; detail: string };
