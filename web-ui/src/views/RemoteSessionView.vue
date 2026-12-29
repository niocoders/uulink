<template>
  <div
    ref="rootRef"
    class="session-root"
  >
    <!-- 顶部居中半透明磨砂胶囊控制栏 -->
    <div class="hud-wrap">
      <div
        v-if="hudCollapsed"
        class="hud-mini"
        @click="hudCollapsed = false"
      >
        <span
          class="sig-dot"
          :style="{ background: rttColor }"
        ></span>
        <span class="mono">{{ rttMs }}ms · {{ fps }}FPS</span>
        <span>展开控制栏 ▾</span>
      </div>

      <div
        v-else
        class="hud-bar"
      >
        <div class="hud-stat">
          <span
            class="sig-dot"
            :style="{ background: rttColor }"
          ></span>
          <span
            class="net-tag"
            :class="transportMode === 'p2p' ? 'p2p' : 'relay'"
            :title="p2pDiag"
          >
            {{ transportMode === 'p2p' ? 'P2P 直连' : 'WebSocket 中继' }}
          </span>
          <i>|</i>
          <span class="mono">{{ rttMs }}ms</span>
          <i>|</i>
          <span class="mono" :title="'策略上限 '+streamPolicy.max_fps+' FPS / '+streamPolicy.max_bitrate_mbps+' Mbps 单源视频'">{{ fps }} FPS</span>
          <i>|</i>
          <span class="mono">{{ canvasW }}×{{ canvasH }}</span>
        </div>

        <select
          v-if="monitors.length > 1"
          v-model.number="currentMonitor"
          class="hud-sel"
          @change="changeMonitor"
        >
          <option
            v-for="m in monitors"
            :key="m.id"
            :value="m.id"
          >
            {{ m.name }} ({{ m.width }}×{{ m.height }})
          </option>
        </select>

        <select
          v-model="qualityPreset"
          class="hud-sel"
          @change="applyPreset"
        >
          <option value="server_default">服务端默认</option>
          <option value="office444">办公高画质</option>
          <option value="uhd4k">原始分辨率高画质</option>
          <option value="esports144">最高 120 FPS（目标）</option>
          <option value="eco">弱网流畅</option>
        </select>

        <button
          class="hud-action"
          disabled
          title="真正的系统级显示隔离尚未支持"
        >
          隐私屏（暂不可用）
        </button>

        <button
          class="hud-action"
          :class="{ on: showFiles }"
          :disabled="androidShell"
          :title="androidShell ? 'Android 原生文件选择和下载尚未支持' : '文件传输'"
          @click="toggleFilesDrawer"
        >
          文件传输
        </button>

        <button
          class="hud-action"
          @click="syncClipboard"
        >
          同步剪贴板
        </button>

        <button
          class="hud-action"
          :class="{ on: showShortcuts }"
          @click="showShortcuts = !showShortcuts"
        >
          快捷键
        </button>

        <button
          class="hud-action mstsc"
          :disabled="androidShell"
          @click="emit('switch-mstsc', { deviceId, password })"
        >
          转 MSTSC
        </button>

        <button
          class="hud-action"
          :disabled="androidShell"
          @click="toggleFullscreen"
        >
          {{ isFullscreen ? '退出全屏' : '全屏' }}
        </button>

        <button
          class="hud-action"
          title="收起控制栏"
          @click="hudCollapsed = true"
        >
          ▴
        </button>

        <button
          class="hud-action quit"
          @click="emit('close')"
        >
          结束远控
        </button>
      </div>

      <div
        v-if="showShortcuts && !hudCollapsed"
        class="shortcut-bar"
      >
        <button
          class="hud-action"
          @click="sendCombo(['Control', 'Shift', 'Escape'])"
        >
          任务管理器
        </button>
        <button
          class="hud-action"
          @click="sendCombo(['Alt', 'Tab'])"
        >
          切换窗口 (Alt+Tab)
        </button>
        <button
          class="hud-action"
          @click="sendCombo(['Meta', 'd'])"
        >
          显示桌面 (Win+D)
        </button>
        <button
          class="hud-action"
          @click="sendCombo(['Meta', 'l'])"
        >
          锁定电脑 (Win+L)
        </button>
      </div>
    </div>

    <!-- 远程桌面画布 -->
    <div class="stage">
      <canvas
        ref="canvasRef"
        class="remote-canvas"
        tabindex="0"
        @pointermove="onPointerMove"
        @pointerdown="onPointerDown"
        @pointerup="onPointerUp"
        @pointercancel="onPointerCancel"
        @lostpointercapture="onPointerCancel"
        @wheel.prevent="onWheel"
        @contextmenu.prevent
        @keydown.prevent="onKeyDown"
        @keyup.prevent="onKeyUp"
      ></canvas>
      <div v-if="touchControls && touchMode==='pad' && ready" class="pad-cursor" :style="padMarker" aria-hidden="true"></div>

      <div
        v-if="connecting || statusText"
        class="overlay-msg"
      >
        <div class="uu-spinner"></div>
        <div class="ov-title">{{ statusText || '正在建立加密低延迟通道...' }}</div>
        <button
          class="hud-action"
          style="margin-top: 10px; padding: 0 18px; height: 32px"
          @click="emit('close')"
        >
          返回主界面
        </button>
      </div>
    </div>

    <div v-if="touchControls && ready" class="touch-toolbar" aria-label="移动端控制">
      <button class="hud-action" @click="switchTouchMode">{{touchMode==='pad'?'触控板':'直接触控'}} ↔</button>
      <button class="hud-action" :class="{on: touchRight}" @click="touchRight = !touchRight; dragNext=false">{{touchRight?'右键已准备':'右键'}}</button>
      <button v-if="touchMode==='pad'" class="hud-action" :class="{on:dragNext}" @click="dragNext=!dragNext;touchRight=false">{{dragNext?'下次拖动':'拖动'}}</button>
      <button class="hud-action" aria-label="向上滚动" @click="sendJson({type:'mouse_wheel',dx:0,dy:-120})">滚动 ↑</button>
      <button class="hud-action" aria-label="向下滚动" @click="sendJson({type:'mouse_wheel',dx:0,dy:120})">滚动 ↓</button>
      <button class="hud-action" @click="showMobileText = !showMobileText">文本</button>
      <button class="hud-action" @click="showShortcuts=!showShortcuts;hudCollapsed=false">快捷键</button>
      <button class="hud-action quit" @click="emit('close')">结束远控</button>
      <small class="pad-hint">{{touchMode==='pad'?'滑动移动光标，轻点点击；拖动需先点按钮':'触摸屏幕位置直接操作'}}</small>
    </div>
    <div v-if="showMobileText && ready" class="mobile-text-panel">
      <label for="mobile-text">输入文本并手动发送至远程剪贴板</label>
      <textarea id="mobile-text" v-model="mobileText" maxlength="4096" rows="3" placeholder="输入文本"></textarea>
      <div class="mobile-text-actions">
        <button class="hud-action" @click="sendMobileText" :disabled="!mobileText">发送到剪贴板</button>
        <button class="hud-action" @click="sendCombo(['Control','v'])">粘贴</button>
        <button class="hud-action" @click="requestClipboard">读取远程剪贴板</button>
        <button class="hud-action" @click="showMobileText = false; remoteText=null">关闭</button>
      </div><template v-if="remoteText!==null"><label>远程剪贴板（仅在当前会话中显示）</label><textarea :value="remoteText" readonly rows="3"></textarea><button class="hud-action" @click="copyRemoteText">复制到本机</button></template><small>发送后，请确认远程文本输入位置，再点击粘贴。请勿在此输入不应共享的信息。</small>
    </div>

    <!-- 远程文件传输抽屉 -->
    <aside
      v-if="showFiles && !androidShell"
      class="file-drawer"
    >
      <div class="fd-head">
        <strong>跨端文件传输</strong>
        <button
          class="btn btn-sm"
          @click="showFiles = false"
        >
          关闭
        </button>
      </div>
      <div class="fd-bar">
        <input
          v-model="remoteDir"
          class="input"
          style="height: 32px"
          @keyup.enter="requestFileList(remoteDir)"
        />
        <button
          class="btn btn-sm"
          style="height: 32px"
          @click="requestFileList(remoteDir)"
        >
          前往
        </button>
        <label
          class="btn btn-primary btn-sm"
          style="height: 32px"
        >
          上传文件
          <input
            type="file"
            style="display: none"
            @change="handleUploadFile"
          />
        </label>
      </div>
      <div class="fd-list">
        <div
          v-for="f in fileItems"
          :key="f.path"
          class="fd-row"
          @click="f.is_dir ? requestFileList(f.path) : downloadRemoteFile(f.path)"
        >
          <span class="fd-name">{{ f.is_dir ? '📁' : '📄' }} {{ f.name }}</span>
          <span class="fd-size mono">{{ f.is_dir ? '目录' : formatBytes(f.size) }}</span>
        </div>
        <div
          v-if="!fileItems.length"
          class="fd-empty"
        >
          点击「前往」读取被控端 UULink Transfers 共享目录（25 MiB 上限）
        </div>
      </div>
    </aside>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { apiRequest, getWsBaseUrl, LS_DEFAULT_PRESET } from '../api';
import {fittedRect,normalizedPoint,cursorDelta,startPad,stepPad,shouldTap,type PadGesture} from '../touch-controller.mjs';

const props = defineProps<{
  deviceId: string;
  password: string;
  openFiles?: boolean;
}>();

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'switch-mstsc', payload: { deviceId: string; password: string }): void;
  (e: 'toast', msg: string): void;
}>();

interface MonitorItem {
  id: number;
  name: string;
  width: number;
  height: number;
}
interface RemoteFileItem {
  name: string;
  path: string;
  is_dir: boolean;
  size: number;
}

const rootRef = ref<HTMLElement | null>(null);
const canvasRef = ref<HTMLCanvasElement | null>(null);
const connecting = ref(true);
const statusText = ref('正在连接目标设备...');
const hudCollapsed = ref(false);
const showShortcuts = ref(false);
const showFiles = ref(Boolean(props.openFiles));
const isFullscreen = ref(false);

const monitors = ref<MonitorItem[]>([]);
const currentMonitor = ref(0);
const qualityPreset = ref(localStorage.getItem(LS_DEFAULT_PRESET) || 'server_default');
const streamPolicy = ref({default_fps:60,default_quality:82,max_fps:120,max_quality:96,max_bitrate_mbps:50});
function applyStreamPolicy(raw:any){
  if(!raw||!Number.isFinite(raw.max_fps)||!Number.isFinite(raw.max_quality)||!Number.isFinite(raw.max_bitrate_mbps))return;
  const mf=Math.min(120,Math.max(10,Number(raw.max_fps))),mq=Math.min(96,Math.max(35,Number(raw.max_quality)));
  streamPolicy.value={default_fps:Math.min(mf,Math.max(10,Number(raw.default_fps)||60)),default_quality:Math.min(mq,Math.max(35,Number(raw.default_quality)||82)),max_fps:mf,max_quality:mq,max_bitrate_mbps:Math.min(500,Math.max(1,Number(raw.max_bitrate_mbps)))};
}
const rttMs = ref(0);
const fps = ref(0);
const canvasW = ref(1920);
const canvasH = ref(1080);
const transportMode = ref<'relay' | 'p2p'>('relay');
const p2pDiag = ref('P2P 初始化中...');

const remoteDir = ref('.');
const fileItems = ref<RemoteFileItem[]>([]);

let ws: WebSocket | null = null;
let pc: RTCPeerConnection | null = null;
let ctrlDc: RTCDataChannel | null = null;
let framesDc: RTCDataChannel | null = null;
let pendingIce: RTCIceCandidateInit[] = [];
const frameBuckets = new Map<number, { total: number; received: number; parts: Uint8Array[]; started: number; bytes: number }>();
let lastP2pFrame: number | null = null;
let lastP2pAt = 0;
function newerFrame(a:number,b:number){const diff=(a-b)>>>0;return diff!==0 && diff<0x80000000;}

let pingTimer: number | undefined;
let fpsCounter = 0;
let fpsTimer: number | undefined;
let lastMoveTs = 0;
let rendering = false;
let pendingFrame: Blob | null = null;
let disposed = false;
let terminalReason='';
const ready=computed(()=>!connecting.value&&!statusText.value&&!terminalReason);
const androidShell=navigator.userAgent.includes('UULinkAndroidController/');
const touchControls = ref(window.matchMedia('(pointer: coarse)').matches || navigator.maxTouchPoints > 0);
const touchRight = ref(false), showMobileText = ref(false), mobileText = ref('');
const remoteText=ref<string|null>(null);let clipboardPending=false;
const touchMode=ref<'pad'|'direct'>('pad'),dragNext=ref(false);
const padCursor=ref({x:.5,y:.5}),padMarker=ref({left:'50%',top:'50%'});
let padGesture:{id:number;monitor:number;gesture:PadGesture}|null=null;
let resizeObserver:ResizeObserver|null=null;
let activePointer: { id: number; button: string; x: number; y: number; monitor: number } | null = null;
const pressedKeys = new Map<string, {key:string;code:string}>();

const rttColor = computed(() => {
  if (rttMs.value <= 0) return '#94a3b8';
  if (rttMs.value < 45) return '#00d67a';
  if (rttMs.value < 100) return '#f59e0b';
  return '#f53f3f';
});

function sendWs(obj: Record<string, unknown>) {
  if (ws && ws.readyState === WebSocket.OPEN) {
    ws.send(JSON.stringify(obj));
  }
}

function sendJson(obj: Record<string, unknown>) {
  const t=String(obj.type||'');
  // Ordered keys/clicks/wheel and drag movements share the reliable WS queue.
  // Only free cursor motion uses direct P2P; never switch a key pair between transports.
  if(t==='mouse_move' && !activePointer && ctrlDc?.readyState==='open'){
    if(ctrlDc.bufferedAmount>32*1024)return;
    try{ctrlDc.send(JSON.stringify(obj));return;}catch{}
  }
  sendWs(obj);
}

function handleP2pFrameChunk(buf: ArrayBuffer) {
  if (buf.byteLength <= 8) return;
  const dv = new DataView(buf);
  const frameId = dv.getUint32(0, false);
  const chunkIdx = dv.getUint16(4, false);
  const totalChunks = dv.getUint16(6, false);
  if (totalChunks === 0 || totalChunks > 1100 || chunkIdx >= totalChunks || buf.byteLength > 15008) return;

  // Reject late frames after a newer frame was completed; wrap-safe uint32 comparison.
  if(lastP2pFrame!==null && !newerFrame(frameId,lastP2pFrame))return;
  const now=performance.now();
  for(const [id,b] of frameBuckets)if(now-b.started>750)frameBuckets.delete(id);
  let bucket = frameBuckets.get(frameId);
  if (!bucket) {
    if (frameBuckets.size >= 6) {
      const oldest = frameBuckets.keys().next().value;
      if (oldest !== undefined) frameBuckets.delete(oldest);
    }
    bucket = {
      total: totalChunks,
      received: 0,
      started: now,
      bytes: 0,
      parts: new Array<Uint8Array>(totalChunks),
    };
    frameBuckets.set(frameId, bucket);
  }
  if(bucket.total!==totalChunks){frameBuckets.delete(frameId);return;}
  if (!bucket.parts[chunkIdx]) {
    bucket.bytes+=buf.byteLength-8;
    if(bucket.bytes>16*1024*1024){frameBuckets.delete(frameId);return;}
    bucket.parts[chunkIdx] = new Uint8Array(buf, 8);
    bucket.received += 1;
  }
  if (bucket.received === bucket.total) {
    frameBuckets.delete(frameId);
    lastP2pFrame=frameId;lastP2pAt=performance.now();transportMode.value="p2p";
    for(const id of frameBuckets.keys())if(!newerFrame(id,frameId))frameBuckets.delete(id);
    renderFrame(new Blob(bucket.parts as BlobPart[], { type: 'image/jpeg' }));
  }
}

function closeP2p() {
  transportMode.value = 'relay';
  frameBuckets.clear();
  lastP2pFrame=null;lastP2pAt=0;
  pendingIce = [];
  if (ctrlDc) {
    try { ctrlDc.close(); } catch {}
    ctrlDc = null;
  }
  if (framesDc) {
    try { framesDc.close(); } catch {}
    framesDc = null;
  }
  if (pc) {
    try { pc.close(); } catch {}
    pc = null;
  }
}

async function startP2pHandshake(rawIceServers: Array<{ urls: string; username?: string; credential?: string }>) {
  if (typeof RTCPeerConnection === 'undefined') return;
  closeP2p();
  try {
    const iceServers: RTCIceServer[] = (rawIceServers || [])
      .filter((s) => s && s.urls && !String(s.urls).includes('stun.qq.com') && !String(s.urls).includes('stun.miwifi.com'))
      .map((s) => ({
        urls: s.urls,
        ...(s.username ? { username: s.username } : {}),
        ...(s.credential ? { credential: s.credential } : {}),
      }));
    if (!iceServers.some((s) => String(s.urls).includes('bilibili.com'))) {
      iceServers.unshift({ urls: 'stun:stun.chat.bilibili.com:3478' });
    }
    if (iceServers.length < 2) {
      iceServers.push({ urls: 'stun:stun.l.google.com:19302' });
    }

    pc = new RTCPeerConnection({ iceServers });
    let localCands = 0;
    let hasSrflx = false;
    let resolveGather: (() => void) | null = null;

    pc.onicecandidate = (ev) => {
      if (ev.candidate) {
        localCands += 1;
        if (ev.candidate.candidate?.includes(' srflx ')) hasSrflx = true;
        sendWs({ type: 'p2p_ice', candidate: ev.candidate.toJSON() });
        if (hasSrflx && resolveGather) { resolveGather(); resolveGather = null; }
      } else if (resolveGather) {
        resolveGather();
        resolveGather = null;
      }
    };

    pc.oniceconnectionstatechange = () => {
      p2pDiag.value = `ICE: ${pc?.iceConnectionState || '-'} | Conn: ${pc?.connectionState || '-'} | 本地候选: ${localCands}`;
    };

    pc.onconnectionstatechange = () => {
      const st = pc?.connectionState;
      p2pDiag.value = `ICE: ${pc?.iceConnectionState || '-'} | Conn: ${st || '-'} | 本地候选: ${localCands}`;
      if (st === 'failed' || st === 'disconnected' || st === 'closed') {
        transportMode.value = 'relay';
      }
    };

    ctrlDc = pc.createDataChannel('ctrl', { ordered: true });
    framesDc = pc.createDataChannel('frames', { ordered: true });
    framesDc.binaryType = 'arraybuffer';
    framesDc.onopen = () => {
      transportMode.value = 'p2p';
      p2pDiag.value = `P2P 直连已建立 (ICE: ${pc?.iceConnectionState || 'connected'})`;
      emit('toast', '已建立 WebRTC P2P 直连（0 服务器带宽消耗）');
    };
    framesDc.onclose = () => {
      transportMode.value = 'relay';
    };
    framesDc.onmessage = (ev) => {
      if (ev.data instanceof ArrayBuffer) {
        handleP2pFrameChunk(ev.data);
      } else if (ev.data instanceof Blob) {
        ev.data.arrayBuffer().then(handleP2pFrameChunk).catch(() => {});
      }
    };

    const offer = await pc.createOffer();
    await pc.setLocalDescription(offer);
    // 等待最多 1.5 秒让本地 Host + STUN srflx 候选直接内嵌进 SDP Offer，大幅提升打洞成功率
    if (pc.iceGatheringState !== 'complete' && !hasSrflx) {
      await new Promise<void>((resolve) => {
        resolveGather = resolve;
        window.setTimeout(() => {
          resolveGather = null;
          resolve();
        }, 1500);
      });
    }
    const finalOfferSdp = pc.localDescription?.sdp || offer.sdp;
    p2pDiag.value = `已发送 Offer（本地候选 ${localCands} 个），等待被控端 Answer...`;
    sendWs({
      type: 'p2p_offer',
      sdp: finalOfferSdp,
      ice_servers: iceServers,
    });
  } catch {
    closeP2p();
  }
}

function imageRect(){
  const canvas=canvasRef.value;if(!canvas)return null;
  return fittedRect(canvas.getBoundingClientRect(),canvas.width,canvas.height);
}
function getNormCoords(e: MouseEvent) {
  const rect=imageRect();return rect?normalizedPoint(rect,e.clientX,e.clientY):{x:0,y:0};
}
function updatePadMarker(){
  const rect=imageRect();if(rect)padMarker.value={left:(rect.left+rect.width*padCursor.value.x)+'px',top:(rect.top+rect.height*padCursor.value.y)+'px'};
}
function resetPadCursor(){padCursor.value={x:.5,y:.5};updatePadMarker();}
function sendPadMove(){
  if(!padGesture)return;
  sendWs({type:'mouse_move',...padCursor.value,monitor:padGesture.monitor});
}
function startPadPointer(e:PointerEvent){
  const rect=imageRect();if(!rect)return;
  if(e.clientX<rect.left||e.clientX>rect.left+rect.width||e.clientY<rect.top||e.clientY>rect.top+rect.height)return;
  const dragging=dragNext.value;dragNext.value=false;
  padGesture={id:e.pointerId,monitor:currentMonitor.value,gesture:startPad(e.clientX,e.clientY,performance.now(),dragging)};
  if(dragging)sendWs({type:'mouse_down',...padCursor.value,button:'left',monitor:padGesture.monitor});
  try{canvasRef.value?.setPointerCapture(e.pointerId)}catch{}
}
function movePadPointer(e:PointerEvent,force=false){
  if(!padGesture||padGesture.id!==e.pointerId)return;
  const rect=imageRect();if(!rect)return;
  const step=stepPad(padGesture.gesture,e.clientX,e.clientY);padGesture.gesture=step.gesture;
  if(step.dx||step.dy){
    padCursor.value=cursorDelta(padCursor.value,step.dx,step.dy,rect.width,rect.height);updatePadMarker();
  }
  const now=performance.now();
  if(force||((step.dx||step.dy)&&now-lastMoveTs>=12)){lastMoveTs=now;sendPadMove();}
}
function releasePadPointer(e?:PointerEvent,cancelled=true){
  const p=padGesture;if(!p||(e&&p.id!==e.pointerId))return;
  if(e&&!cancelled)movePadPointer(e,true);
  padGesture=null;
  if(p.gesture.dragging)sendWs({type:'mouse_up',...padCursor.value,button:'left',monitor:p.monitor});
  else if(shouldTap(p.gesture,performance.now(),cancelled)){
    const button=touchRight.value?'right':'left';touchRight.value=false;
    sendWs({type:'mouse_down',...padCursor.value,button,monitor:p.monitor});
    sendWs({type:'mouse_up',...padCursor.value,button,monitor:p.monitor});
  }
  try{if(canvasRef.value?.hasPointerCapture(p.id))canvasRef.value.releasePointerCapture(p.id)}catch{}
}
function switchTouchMode(){
  releaseInputs();dragNext.value=false;touchRight.value=false;touchMode.value=touchMode.value==='pad'?'direct':'pad';resetPadCursor();
}
function changeMonitor(){releaseInputs();dragNext.value=false;touchRight.value=false;resetPadCursor();pushQualityConfig();}
function onMouseMove(e: MouseEvent) {
  const now = performance.now();
  if (now - lastMoveTs < 12) return;
  lastMoveTs = now;
  const { x, y } = getNormCoords(e);
  sendJson({ type: 'mouse_move', x, y, monitor: currentMonitor.value });
}

function mapButton(btn: number): string {
  if (btn === 2) return 'right';
  if (btn === 1) return 'middle';
  return 'left';
}

function onPointerDown(e: PointerEvent) {
  if (!ready.value) return;
  if(!e.isPrimary){releaseInputs();return;}
  if(activePointer||padGesture)return;
  if(e.pointerType==='touch'&&touchMode.value==='pad'){e.preventDefault();startPadPointer(e);return;}
  if (e.pointerType !== 'mouse') e.preventDefault();
  else canvasRef.value?.focus();
  const rect=imageRect();if(rect&&(e.clientX<rect.left||e.clientX>rect.left+rect.width||e.clientY<rect.top||e.clientY>rect.top+rect.height))return;
  const {x,y}=getNormCoords(e);
  const button=e.pointerType === 'touch' && touchRight.value ? 'right' : mapButton(e.button);
  if (e.pointerType === 'touch') touchRight.value=false;
  activePointer={id:e.pointerId,button,x,y,monitor:currentMonitor.value};
  try{canvasRef.value?.setPointerCapture(e.pointerId)}catch{}
  sendJson({type:'mouse_down',x,y,button,monitor:currentMonitor.value});
}
function onPointerMove(e: PointerEvent) {
  if (!ready.value) return;
  if(padGesture){e.preventDefault();movePadPointer(e);return;}
  if (activePointer) {
    if(activePointer.id!==e.pointerId)return;
    const {x,y}=getNormCoords(e);activePointer.x=x;activePointer.y=y;
    if(e.pointerType!=='mouse')e.preventDefault();
    onMouseMove(e);
  } else if(e.pointerType==='mouse') onMouseMove(e);
}
function releasePointer(e?: PointerEvent) {
  const p=activePointer;
  if(!p || (e && e.pointerId!==p.id))return;
  activePointer=null;
  const coords=e && e.type==='pointerup' ? getNormCoords(e) : p;
  sendJson({type:'mouse_up',x:coords.x,y:coords.y,button:p.button,monitor:p.monitor});
  try{if(canvasRef.value?.hasPointerCapture(p.id))canvasRef.value.releasePointerCapture(p.id)}catch{}
}
function onPointerUp(e:PointerEvent){if(e.pointerType!=='mouse')e.preventDefault();if(padGesture)releasePadPointer(e,false);else releasePointer(e)}
function onPointerCancel(e:PointerEvent){releasePadPointer(e,true);releasePointer(e)}
function releaseInputs(){
  releasePadPointer();releasePointer();
  for(const v of pressedKeys.values())sendJson({type:'key_up',...v});
  pressedKeys.clear();
}
function sendMobileText(){
  if(!mobileText.value || !ready.value)return;
  sendJson({type:'clipboard_set',text:mobileText.value});
  mobileText.value='';
  emit('toast','已请求写入远程剪贴板；请确认目标输入位置后粘贴');
}
function onWheel(e: WheelEvent) {
  sendJson({ type: 'mouse_wheel', dx: Math.round(e.deltaX), dy: Math.round(e.deltaY) });
}

function onKeyDown(e: KeyboardEvent) {
  if (!ready.value || e.repeat) return;
  pressedKeys.set(e.code || e.key, {key:e.key,code:e.code});
  sendJson({ type: 'key_down', key: e.key, code: e.code });
}

function onKeyUp(e: KeyboardEvent) {
  const pressed=pressedKeys.get(e.code || e.key);
  if(!pressed)return;
  pressedKeys.delete(e.code||e.key);
  sendJson({type:'key_up',...pressed});
}

function sendCombo(keys: string[]) {
  sendJson({ type: 'key_combo', keys });
  showShortcuts.value = false;
}

function applyPreset() {
  pushQualityConfig();
  emit('toast', '已切换实时画质与帧率');
}

function pushQualityConfig() {
  const map: Record<string, { fps: number; quality: number; scale: number }> = {
    server_default: { fps: streamPolicy.value.default_fps, quality: streamPolicy.value.default_quality, scale: 1.0 },
    office444: { fps: 60, quality: 88, scale: 1.0 },
    uhd4k: { fps: 60, quality: 95, scale: 1.0 },
    esports144: { fps: 120, quality: 78, scale: 1.0 },
    eco: { fps: 30, quality: 55, scale: 0.75 },
  };
  const cfg = map[qualityPreset.value] || map.server_default;
  sendJson({
    type: 'stream_config',
    monitor: currentMonitor.value,
    fps: Math.min(cfg.fps,streamPolicy.value.max_fps),
    quality: Math.min(cfg.quality,streamPolicy.value.max_quality),
    scale: cfg.scale,
  });
}

function requestClipboard(){
  if(!ready.value)return;
  clipboardPending=true;remoteText.value=null;showMobileText.value=true;sendWs({type:'clipboard_get'});
}
async function copyRemoteText(){
  if(remoteText.value===null)return;
  try{await navigator.clipboard.writeText(remoteText.value);emit('toast','已复制到本机剪贴板')}
  catch{emit('toast','本机剪贴板不可用，请长按文本手动复制')}
}
async function syncClipboard() {
  if(!ready.value)return;
  if(touchControls.value){showMobileText.value=true;return;}
  try {
    const text = await navigator.clipboard.readText();
    if (text) {
      sendJson({ type: 'clipboard_set', text });
      emit('toast', '已请求写入远程剪贴板');
    } else {
      requestClipboard();
    }
  } catch {
    requestClipboard();
  }
}

function toggleFilesDrawer() {
  showFiles.value = !showFiles.value;
  if (showFiles.value && !androidShell) {
    requestFileList(remoteDir.value);
  }
}

function requestFileList(dir: string) {
  remoteDir.value = dir;
  sendJson({ type: 'file_list', path: dir });
}

function downloadRemoteFile(path: string) {
  sendJson({ type: 'file_download', path });
  emit('toast', '正在下载远程文件...');
}

function handleUploadFile(e: Event) {
  const input = e.target as HTMLInputElement;
  const file = input.files?.[0];
  if (!file) return;
  if (file.size > 25 * 1024 * 1024) {
    emit('toast', '单文件上限 25 MiB，目前仅支持 UULink Transfers 共享目录');
    input.value = '';
    return;
  }
  const reader = new FileReader();
  reader.onload = () => {
    const b64 = String(reader.result || '').split(',')[1] || '';
    sendJson({
      type: 'file_upload',
      dir: remoteDir.value,
      name: file.name,
      content_base64: b64,
    });
    emit('toast', `正在上传 ${file.name} ...`);
  };
  reader.readAsDataURL(file);
  input.value = '';
}

function formatBytes(n: number) {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}

function toggleFullscreen() {
  if (!document.fullscreenElement) {
    rootRef.value?.requestFullscreen?.().then(() => {
      isFullscreen.value = true;
    }).catch(() => {});
  } else {
    document.exitFullscreen?.().then(() => {
      isFullscreen.value = false;
    }).catch(() => {});
  }
}

async function renderFrame(blob: Blob) {
  if (disposed || terminalReason) return;
  if (blob.size > 16 * 1024 * 1024) return;
  if (rendering) { pendingFrame = blob; return; }
  rendering = true;
  try {
    const bmp = await createImageBitmap(blob);
    const canvas = canvasRef.value;
    if (canvas && !disposed && !terminalReason) {
      if (canvas.width !== bmp.width || canvas.height !== bmp.height) {
        canvas.width = bmp.width;
        canvas.height = bmp.height;
        canvasW.value = bmp.width;
        canvasH.value = bmp.height;
        requestAnimationFrame(updatePadMarker);
      }
      const ctx = canvas.getContext('2d');
      ctx?.drawImage(bmp, 0, 0);
      connecting.value = false;
      statusText.value = '';
      fpsCounter += 1;
    }
    bmp.close();
  } catch {
    // skip corrupt frame
  } finally {
    rendering = false;
    const latest = pendingFrame;
    pendingFrame = null;
    if (latest && !disposed) void renderFrame(latest);
  }
}

function onVisibilityChange(){if(document.hidden){releaseInputs();if(touchControls.value){emit('toast','移动端离开前台，已结束远控');emit('close')}}}
onMounted(async () => {
  window.addEventListener('blur',releaseInputs);
  document.addEventListener('visibilitychange',onVisibilityChange);
  if(canvasRef.value&&typeof ResizeObserver!=='undefined'){resizeObserver=new ResizeObserver(updatePadMarker);resizeObserver.observe(canvasRef.value);}
  window.addEventListener('resize',updatePadMarker);
  let ticket:string;
  try{
    const result=await apiRequest<{ticket:string}>(`/api/devices/${encodeURIComponent(props.deviceId)}/control-ticket`,{method:'POST'});
    ticket=result.ticket;if(!ticket)throw new Error('连接票据未签发');
  }catch(e:any){connecting.value=false;statusText.value=e?.message||'无法取得远控连接票据';return;}
  if(disposed)return;
  const url=`${getWsBaseUrl()}/ws/control/${encodeURIComponent(props.deviceId)}?ticket=${encodeURIComponent(ticket)}`;
  ws = new WebSocket(url);
  ws.binaryType = 'blob';

  ws.onopen = () => {
    pingTimer = window.setInterval(() => {
      sendJson({ type: 'ping', ts: Date.now() });
    }, 2000);
    fpsTimer = window.setInterval(() => {
      fps.value = fpsCounter;
      fpsCounter = 0;
    }, 1000);
  };

  ws.onmessage = (ev) => {
    if(disposed||terminalReason)return;
    if (ev.data instanceof Blob) {
      // Mixed transport hosts may send duplicate relay frames. Fall back if P2P stops delivering.
      if(framesDc?.readyState==='open' && (lastP2pAt===0 || performance.now()-lastP2pAt<3000))return;
      if(lastP2pAt>0 && performance.now()-lastP2pAt<1500)return;
      transportMode.value="relay";
      renderFrame(ev.data);
      return;
    }
    try {
      const msg = JSON.parse(String(ev.data));
      if (msg.type === 'pong') {
        rttMs.value = Math.max(1, Date.now() - Number(msg.ts || Date.now()));
      } else if (msg.type === 'stream_policy') {
        applyStreamPolicy(msg.policy);pushQualityConfig();
      } else if (msg.type === 'session_ready') {
        applyStreamPolicy(msg.stream_policy);
        monitors.value = msg.monitors || [];
        statusText.value = '握手成功，正在加载远程桌面画面...';
        pushQualityConfig();
        startP2pHandshake(msg.ice_servers || []);
        if (props.openFiles && !androidShell) requestFileList('.');
      } else if (msg.type === 'p2p_answer' && msg.sdp && pc) {
        pc.setRemoteDescription({ type: 'answer', sdp: msg.sdp })
          .then(async () => {
            for (const c of pendingIce) {
              await pc?.addIceCandidate(c).catch(() => {});
            }
            pendingIce = [];
          })
          .catch(() => {});
      } else if (msg.type === 'p2p_ice' && msg.candidate && pc) {
        const normCand = { ...msg.candidate };
        if (normCand.sdpMid == null && normCand.sdpMLineIndex == null) {
          normCand.sdpMLineIndex = 0;
        }
        if (pc.remoteDescription) {
          pc.addIceCandidate(normCand).catch(() => {});
        } else {
          pendingIce.push(normCand);
        }
      } else if (msg.type === 'monitors') {
        monitors.value = msg.monitors || [];
      } else if (msg.type === 'file_list_res') {
        remoteDir.value = msg.path || remoteDir.value;
        fileItems.value = msg.items || [];
      } else if (msg.type === 'file_upload_res') {
        emit('toast', msg.ok ? '文件上传完成' : `上传失败: ${msg.error}`);
        requestFileList(remoteDir.value);
      } else if (msg.type === 'file_download_res') {
        if (msg.ok && msg.content_base64) {
          const bin = atob(msg.content_base64);
          const arr = new Uint8Array(bin.length);
          for (let i = 0; i < bin.length; i += 1) arr[i] = bin.charCodeAt(i);
          const urlObj = URL.createObjectURL(new Blob([arr]));
          const a = document.createElement('a');
          a.href = urlObj;
          a.download = msg.name || 'download.bin';
          a.click();
          URL.revokeObjectURL(urlObj);
        } else {
          emit('toast', `下载失败: ${msg.error || '未知错误'}`);
        }
      } else if (msg.type === 'clipboard_data' && clipboardPending) {
        clipboardPending=false;remoteText.value=String(msg.text||'').slice(0,65536);showMobileText.value=true;
        emit('toast',remoteText.value?'已读取远程剪贴板，确认后可复制':'远程剪贴板为空');
      } else if (msg.type === 'error' || msg.type === 'host_offline') {
        terminalReason=msg.message || '远程设备已离线';statusText.value=terminalReason;connecting.value=true;
        releaseInputs();closeP2p();ws?.close();
      }
    } catch {
      // ignore
    }
  };

  ws.onclose = () => {
    releaseInputs();
    closeP2p();
    if (pingTimer) clearInterval(pingTimer);
    if (fpsTimer) clearInterval(fpsTimer);
    if (!disposed) {
      terminalReason=terminalReason||'连接已断开，请关闭会话后重新连接';statusText.value=terminalReason;
      connecting.value = true;
    }
  };
  ws.onerror = () => {
    terminalReason='无法连接服务器，请检查「设置 - 服务器设置」';statusText.value=terminalReason;
    connecting.value = true;
  };
});

onUnmounted(() => {
  releaseInputs();
  window.removeEventListener('blur',releaseInputs);
  document.removeEventListener('visibilitychange',onVisibilityChange);
  window.removeEventListener('resize',updatePadMarker);resizeObserver?.disconnect();remoteText.value=null;mobileText.value='';clipboardPending=false;
  disposed = true;
  pendingFrame = null;
  if (pingTimer) clearInterval(pingTimer);
  if (fpsTimer) clearInterval(fpsTimer);
  closeP2p();
  if (ws) ws.close();
});
</script>

<style scoped>
.session-root {
  position: fixed;
  inset: 0;
  z-index: 1500;
  background: #0d1017;
  display: flex;
  flex-direction: column;
}
.hud-wrap {
  position: fixed;
  top: 10px;
  left: 50%;
  transform: translateX(-50%);
  z-index: 1600;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
}
.hud-mini,
.hud-bar {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 12px;
  border-radius: 999px;
  background: rgba(20, 25, 35, 0.88);
  backdrop-filter: blur(16px);
  border: 1px solid rgba(255, 255, 255, 0.14);
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45);
  color: #f1f5f9;
  font-size: 12px;
}
.hud-mini {
  cursor: pointer;
}
.hud-stat {
  display: flex;
  align-items: center;
  gap: 6px;
  padding-right: 6px;
}
.hud-stat i {
  font-style: normal;
  color: rgba(255, 255, 255, 0.22);
}
.sig-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
}
.net-tag {
  padding: 1px 7px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 600;
}
.net-tag.p2p {
  background: rgba(0, 185, 107, 0.28);
  color: #4ade80;
}
.net-tag.relay {
  background: rgba(47, 107, 255, 0.25);
  color: #93c5fd;
}
.hud-sel {
  height: 26px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.1);
  border: 1px solid rgba(255, 255, 255, 0.15);
  color: #fff;
  font-size: 11px;
  padding: 0 10px;
  outline: none;
}
.hud-sel option {
  background: #1a202c;
  color: #fff;
}
.hud-action {
  height: 26px;
  padding: 0 11px;
  border-radius: 999px;
  border: none;
  background: rgba(255, 255, 255, 0.1);
  color: #f1f5f9;
  font-size: 11px;
  cursor: pointer;
  transition: all 0.15s ease;
}
.hud-action:hover {
  background: rgba(255, 255, 255, 0.2);
}
.hud-action.on {
  background: #00b96b;
  color: #fff;
}
.hud-action.mstsc {
  background: rgba(47, 107, 255, 0.85);
  color: #fff;
}
.hud-action.quit {
  background: #f53f3f;
  color: #fff;
}
.shortcut-bar {
  display: flex;
  gap: 6px;
  padding: 7px 10px;
  border-radius: 12px;
  background: rgba(20, 25, 35, 0.92);
  border: 1px solid rgba(255, 255, 255, 0.14);
}
.stage {
  flex: 1;
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  position: relative;
  overflow: hidden;
}
.remote-canvas {
  touch-action: none;
  user-select: none;
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
  outline: none;
}
.overlay-msg {
  position: absolute;
  inset: 0;
  background: rgba(13, 16, 23, 0.9);
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  color: #e2e8f0;
}
.ov-title {
  font-size: 14px;
}
.uu-spinner {
  width: 34px;
  height: 34px;
  border-radius: 50%;
  border: 3px solid rgba(0, 185, 107, 0.22);
  border-top-color: #00b96b;
  animation: spin 0.75s linear infinite;
}
@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

.file-drawer {
  position: fixed;
  top: 58px;
  right: 16px;
  bottom: 16px;
  width: 360px;
  max-width: 92vw;
  z-index: 1650;
  background: #fff;
  color: var(--text-1);
  border-radius: 14px;
  padding: 16px;
  box-shadow: 0 20px 50px rgba(0, 0, 0, 0.35);
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.fd-head,
.fd-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}
.fd-list {
  flex: 1;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.fd-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 10px;
  border-radius: 8px;
  background: var(--bg-soft);
  font-size: 12px;
  cursor: pointer;
}
.fd-row:hover {
  background: var(--primary-soft);
  color: var(--primary);
}
.fd-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  flex: 1;
}
.fd-size {
  color: var(--text-3);
  font-size: 11px;
  margin-left: 8px;
}
.fd-empty {
  padding: 24px 12px;
  text-align: center;
  color: var(--text-3);
  font-size: 12px;
}
 .touch-toolbar{display:flex;gap:6px;position:relative;flex-shrink:0;z-index:1610;margin:4px 8px max(4px,env(safe-area-inset-bottom));justify-content:center;flex-wrap:wrap;padding:8px;border-radius:15px;background:#111927e8;border:1px solid #566579}
.pad-hint{width:100%;text-align:center;color:#b8c8d8;font-size:11px}
.pad-cursor{position:fixed;z-index:1550;pointer-events:none;transform:translate(-50%,-50%);width:18px;height:18px;border:2px solid #fff;border-radius:50%;box-shadow:0 0 0 2px #00a97a,0 2px 8px #000;background:#00a97a66}
.touch-toolbar .hud-action,.mobile-text-actions .hud-action{min-height:42px;font-size:13px;border-radius:10px}
.mobile-text-panel{position:fixed;z-index:1620;bottom:110px;left:12px;right:12px;max-width:520px;max-height:55dvh;overflow-y:auto;margin:auto;background:#172232;color:#fff;padding:14px;border:1px solid #617085;border-radius:15px;display:flex;flex-direction:column;gap:9px}
.mobile-text-panel textarea{font:inherit;resize:vertical;min-height:78px;padding:10px;border-radius:10px}.mobile-text-actions{display:flex;gap:7px;flex-wrap:wrap}.mobile-text-panel small{color:#c7d1df}
@media(max-width:850px),(pointer:coarse){.hud-wrap{left:8px;right:8px;transform:none;align-items:stretch;top:max(8px,env(safe-area-inset-top))}.hud-bar,.shortcut-bar{width:100%;max-width:100%;overflow-x:auto;flex-wrap:nowrap;border-radius:14px;white-space:nowrap;scrollbar-width:thin}.hud-action,.hud-sel{flex-shrink:0;min-height:36px}.hud-stat{flex-shrink:0}.hud-mini{align-self:center}.stage{padding:52px 0 0;min-height:0;box-sizing:border-box}.file-drawer{max-width:100vw!important;width:min(440px,100vw)!important}}
</style>
