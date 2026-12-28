/** Receiver-driven JPEG target selection for the default mode. This is a
 * conservative feedback controller, not a TCP bandwidth or capture latency estimate. */
const clamp=(n,lo,hi)=>Math.max(lo,Math.min(hi,n));
function bounded(n,fallback,lo,hi){return clamp(Number.isFinite(n)?Math.round(n):fallback,lo,hi);}
export function streamLadder(policy){
  const maxFps=bounded(policy?.default_fps,60,10,bounded(policy?.max_fps,120,10,120));
  const maxQ=bounded(policy?.default_quality,82,35,bounded(policy?.max_quality,96,35,96));
  const maxMbps=bounded(policy?.max_bitrate_mbps,50,1,500);
  const raw=[[10,35,.30,1],[12,42,.45,2],[15,52,.55,3],[24,65,.70,5],[30,72,.85,9],[45,78,.95,16],[maxFps,maxQ,1,maxMbps]];
  const ladder=[];
  for(const [fps,quality,scale,bitrate_mbps] of raw){
    const target={fps:Math.min(fps,maxFps),quality:Math.min(quality,maxQ),scale,bitrate_mbps:Math.min(bitrate_mbps,maxMbps)};
    if(!ladder.length||Object.keys(target).some(k=>target[k]!==ladder[ladder.length-1][k]))ladder.push(target);
  }
  return ladder;
}
export class AdaptiveStream {
  constructor(policy){this.reset(policy);}
  reset(policy){
    this.ladder=streamLadder(policy);this.index=Math.min(3,this.ladder.length-1);this.resetSamples();
    return this.target;
  }
  get target(){return {...this.ladder[this.index]};}
  resetSamples(){this.bad=0;this.good=0;this.cooldown=1;this.upHold=0;}
  /** One sample uses the measured duration and complete, non-duplicate video
   * arrivals/actual canvas draws. Ignore throttled/background timer windows. */
  observe(sample){
    const {seconds,received,rendered,replaced}=sample;
    if(![seconds,received,rendered,replaced].every(Number.isFinite)||seconds<1.5||seconds>5||received<0||rendered<0||replaced<0){this.resetSamples();return null;}
    if(this.upHold>0)this.upHold--;
    if(this.cooldown>0){this.cooldown--;return null;}
    const ratio=rendered/(seconds*this.target.fps);
    const loss=replaced/Math.max(1,received);
    // Compromised FPS can be caused by host CPU, loss, WAN throughput, or decode pressure.
    // Constant RTT alone is not a reason to lower picture quality.
    if(ratio<.75||loss>.20){
      this.bad++;this.good=0;
      if(this.bad>=2&&this.index>0){this.index--;this.bad=0;this.cooldown=1;this.upHold=16;return this.target;}
    }else if(ratio>=.90&&loss<.05){
      this.good++;this.bad=0;
      if(this.good>=4&&!this.upHold&&this.index<this.ladder.length-1){this.index++;this.good=0;this.cooldown=1;return this.target;}
    }else{this.bad=0;this.good=0;}
    return null;
  }
}
export class FrameWindow {
  constructor(){this.reset();}
  reset(){this.received=0;this.rendered=0;this.replaced=0;this.bytes=0;}
  arrival(bytes){if(Number.isFinite(bytes)&&bytes>=0){this.received++;this.bytes+=bytes;}}
  draw(){this.rendered++;}
  replace(){this.replaced++;}
  take(seconds){
    const result={seconds,received:this.received,rendered:this.rendered,replaced:this.replaced,
      mbps:seconds>0?this.bytes*8/seconds/1e6:0};this.reset();return result;
  }
}
