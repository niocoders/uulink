// Classify only the ICE pair actually selected for this WebRTC data connection.
// Do not store or expose candidate addresses or credentials.
export const P2P_CONNECT_TIMEOUT_MS = 10_000;
export const P2P_STALL_TIMEOUT_MS = 4_000;

export function selectedIcePath(report) {
  const unknown = { path: 'unknown', rttMs: null };
  if (!report || typeof report.values !== 'function' || typeof report.get !== 'function') return unknown;
  const all = Array.from(report.values());
  const ids = new Set(all.filter(s => s.type === 'transport' && typeof s.selectedCandidatePairId === 'string' && s.selectedCandidatePairId)
    .map(s => s.selectedCandidatePairId));
  let pair;
  if (ids.size > 1) return unknown; // no single observed data-channel path
  if (ids.size === 1) {
    pair = report.get(ids.values().next().value);
  } else {
    // Older WebKit implementations may omit transport.selectedCandidatePairId.
    // Multiple eligible pairs are ambiguous; never infer direct from one of them.
    const selected = all.filter(s => s.type === 'candidate-pair' && s.state === 'succeeded' && s.selected === true);
    const nominated = all.filter(s => s.type === 'candidate-pair' && s.state === 'succeeded' && s.nominated === true);
    const candidates = selected.length ? selected : nominated;
    if (candidates.length !== 1) return unknown;
    pair = candidates[0];
  }
  if (!pair || pair.type !== 'candidate-pair' || pair.state !== 'succeeded') return unknown;
  const local = report.get(pair.localCandidateId);
  const remote = report.get(pair.remoteCandidateId);
  const localType = local?.type === 'local-candidate' ? local.candidateType : undefined;
  const remoteType = remote?.type === 'remote-candidate' ? remote.candidateType : undefined;
  const directTypes = ['host', 'srflx', 'prflx'];
  const path = localType === 'relay' || remoteType === 'relay'
    ? 'turn'
    : directTypes.includes(localType) && directTypes.includes(remoteType) ? 'direct' : 'unknown';
  const raw = pair.currentRoundTripTime;
  const rttMs = typeof raw === 'number' && Number.isFinite(raw) && raw >= 0
    ? Math.round(raw * 1000) : null;
  return { path, rttMs };
}

export function p2pDeadlineExceeded(now, startedAt, lastRenderedAt) {
  if (startedAt === null) return false;
  if (lastRenderedAt === null) return now - startedAt >= P2P_CONNECT_TIMEOUT_MS;
  return now - lastRenderedAt >= P2P_STALL_TIMEOUT_MS;
}

export function connectionPresentation(phase, source, path) {
  if (phase === 'closed') return { label: '已断开', tone: 'neutral', detail: '连接已结束' };
  if (source === 'rtc') {
    if (path === 'direct') return { label: 'P2P 直连', tone: 'p2p', detail: 'WebRTC 视频：实际 ICE 选中双方非中继候选' };
    if (path === 'turn') return { label: 'TURN 中继', tone: 'relay', detail: 'WebRTC 视频：实际 ICE 选中 TURN 中继候选' };
    return { label: 'WebRTC · 链路未确认', tone: 'neutral', detail: 'WebRTC 视频已收到，浏览器尚未提供可确认的选中 ICE 路径' };
  }
  if (source === 'ws') {
    const trying = phase === 'negotiating' ? ' · P2P 协商中' : phase === 'active' ? ' · P2P 恢复检测' : '';
    return { label: 'WebSocket 中继' + trying, tone: 'relay', detail: '当前视频由服务端 WebSocket 中继；可靠键鼠控制始终经 WebSocket' };
  }
  if (phase === 'negotiating') return { label: 'P2P 协商中', tone: 'neutral', detail: '优先尝试 WebRTC，失败自动使用 WebSocket 中继' };
  if (phase === 'fallback') return { label: '等待 WebSocket 中继', tone: 'neutral', detail: '已关闭失败或停滞的 WebRTC，等待中继画面' };
  return { label: '正在连接', tone: 'neutral', detail: '正在建立授权远控会话' };
}
