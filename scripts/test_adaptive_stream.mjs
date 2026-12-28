import test from 'node:test';
import assert from 'node:assert/strict';
import {AdaptiveStream,FrameWindow,streamLadder} from '../web-ui/src/adaptive-stream.mjs';
const policy={default_fps:60,default_quality:82,max_fps:120,max_quality:96,max_bitrate_mbps:50};
const sample=(target,ratio=1,replaced=0)=>({seconds:2,received:Math.floor(target.fps*2*ratio)+replaced,rendered:Math.floor(target.fps*2*ratio),replaced,mbps:0});
function modelStep(controller,capacity,decoderFps=Infinity){
  const target=controller.target,received=Math.floor(target.fps*2*Math.min(1,capacity/target.bitrate_mbps));
  const rendered=Math.min(received,Math.floor(decoderFps*2));
  return controller.observe({seconds:2,received,rendered,replaced:received-rendered,mbps:Math.min(capacity,target.bitrate_mbps)});
}
test('starts conservatively and never exceeds server default/administrative ceilings',()=>{
  assert.deepEqual(new AdaptiveStream(policy).target,{fps:24,quality:65,scale:.7,bitrate_mbps:5});
  const low={default_fps:120,default_quality:100,max_fps:20,max_quality:52,max_bitrate_mbps:3};
  const ladder=streamLadder(low);assert.ok(ladder.every(t=>t.fps<=20&&t.quality<=52&&t.bitrate_mbps<=3));
  for(let i=1;i<ladder.length;i++)for(const k of ['fps','quality','scale','bitrate_mbps'])assert.ok(ladder[i][k]>=ladder[i-1][k]);
});
test('simulated 2 Mbps WAN descends to ≤2 Mbps then recovers slowly when network improves',()=>{
  const a=new AdaptiveStream(policy);let reductions=0;
  for(let i=0;i<16;i++){const before=a.target;modelStep(a,2);if(a.target.bitrate_mbps<before.bitrate_mbps)reductions++;}
  assert.ok(reductions>=2);assert.ok(a.target.bitrate_mbps<=2);
  const before=a.target.bitrate_mbps;modelStep(a,50);assert.equal(a.target.bitrate_mbps,before);
  for(let i=0;i<45;i++)modelStep(a,50);
  assert.deepEqual(a.target,{fps:60,quality:82,scale:1,bitrate_mbps:50});
});
test('slow decoder decreases setting even on fast network',()=>{
  const a=new AdaptiveStream(policy);
  for(let i=0;i<15;i++)modelStep(a,100,10);
  assert.ok(a.target.fps<=12);
});
test('a brief stall, timer throttling and invalid samples do not induce downshift',()=>{
  const a=new AdaptiveStream(policy), start=a.target;
  a.observe(sample(start));a.observe(sample(start,0));a.observe(sample(start));
  a.observe({seconds:15,received:0,rendered:0,replaced:0,mbps:0});
  assert.deepEqual(a.target,start);
  a.observe({seconds:2,received:Infinity,rendered:0,replaced:0,mbps:0});assert.deepEqual(a.target,start);
});
test('steady congested path has bounded settings and no immediate recovery after downgrade',()=>{
  const a=new AdaptiveStream(policy);modelStep(a,2);modelStep(a,2);modelStep(a,2);
  const down=a.target.bitrate_mbps;assert.ok(down<5);
  for(let i=0;i<5;i++)modelStep(a,50);assert.equal(a.target.bitrate_mbps,down);
  for(let i=0;i<100;i++)modelStep(a,.1);
  assert.deepEqual(a.target,{fps:10,quality:35,scale:.3,bitrate_mbps:1});
});
test('receive stats count complete JPEG payload, actual draws and replaced frames; take resets',()=>{
  const w=new FrameWindow();w.arrival(250_000);w.arrival(250_000);w.draw();w.replace();
  assert.deepEqual(w.take(2),{seconds:2,received:2,rendered:1,replaced:1,mbps:2});
  assert.deepEqual(w.take(2),{seconds:2,received:0,rendered:0,replaced:0,mbps:0});
});
