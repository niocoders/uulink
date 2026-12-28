import test from 'node:test';
import assert from 'node:assert/strict';
import {
  selectedIcePath, p2pDeadlineExceeded, connectionPresentation,
  P2P_CONNECT_TIMEOUT_MS, P2P_STALL_TIMEOUT_MS,
} from '../web-ui/src/transport-status.mjs';

const stats=(...items)=>new Map(items.map(s=>[s.id,s]));
const transport=(id,pair)=>({id,type:'transport',selectedCandidatePairId:pair});
const pair=(id,local,remote,extra={})=>({id,type:'candidate-pair',state:'succeeded',nominated:true,localCandidateId:local,remoteCandidateId:remote,currentRoundTripTime:0.036,...extra});
const local=(id,candidateType)=>({id,type:'local-candidate',candidateType});
const remote=(id,candidateType)=>({id,type:'remote-candidate',candidateType});

test('selected direct ICE path and RTT are real candidate-pair measurements',()=>{
  const report=stats(transport('t','p'),pair('p','l','r'),local('l','host'),remote('r','srflx'));
  assert.deepEqual(selectedIcePath(report),{path:'direct',rttMs:36});
});
test('TURN on either side is relay even when an older direct pair exists',()=>{
  const direct=pair('old','x','y');
  for(const [a,b] of [['relay','host'],['srflx','relay']]){
    const report=stats(transport('t','active'),direct,pair('active','l','r'),local('x','host'),remote('y','host'),local('l',a),remote('r',b));
    assert.equal(selectedIcePath(report).path,'turn');
  }
});
test('missing/unknown candidates never imply direct; only the trusted pair RTT is used',()=>{
  const report=stats(transport('t','p'),pair('p','l','r'),local('l','host'));
  assert.deepEqual(selectedIcePath(report),{path:'unknown',rttMs:36});
  assert.deepEqual(selectedIcePath(stats()),{path:'unknown',rttMs:null});
});
test('nominated/succeeded fallback only when unambiguous',()=>{
  const candidates=[local('l','srflx'),remote('r','prflx')];
  assert.equal(selectedIcePath(stats(pair('p','l','r'),...candidates)).path,'direct');
  assert.equal(selectedIcePath(stats(pair('p','l','r'),pair('q','l','r'),...candidates)).path,'unknown');
  assert.equal(selectedIcePath(stats(pair('p','l','r',{selected:true}),pair('q','l','r'),...candidates)).path,'direct');
  assert.equal(selectedIcePath(stats(pair('p','l','r',{nominated:false}),...candidates)).path,'unknown');
});
test('explicit selected pair cannot be replaced by stale, failed or ambiguous candidates',()=>{
  const candidates=[local('l','host'),remote('r','host'),pair('stale','l','r')];
  assert.equal(selectedIcePath(stats(transport('t','missing'),...candidates)).path,'unknown');
  assert.equal(selectedIcePath(stats(transport('t','p'),pair('p','l','r',{state:'failed'}),...candidates)).path,'unknown');
  assert.equal(selectedIcePath(stats(transport('t','p'),transport('t2','stale'),pair('p','l','r'),...candidates)).path,'unknown');
});
test('invalid RTT is unknown rather than a guessed zero',()=>{
  for(const invalid of [undefined,NaN,Infinity,-1,'0.03']){
    assert.deepEqual(selectedIcePath(stats(pair('p','l','r',{currentRoundTripTime:invalid}),local('l','host'),remote('r','host'))),{path:'direct',rttMs:null});
  }
});
test('negotiation and rendered-frame deadline are bounded, using monotonic timestamps',()=>{
  assert.equal(p2pDeadlineExceeded(999999,null,null),false);
  assert.equal(p2pDeadlineExceeded(P2P_CONNECT_TIMEOUT_MS-1,0,null),false);
  assert.equal(p2pDeadlineExceeded(P2P_CONNECT_TIMEOUT_MS,0,null),true);
  assert.equal(p2pDeadlineExceeded(500+P2P_STALL_TIMEOUT_MS-1,0,500),false);
  assert.equal(p2pDeadlineExceeded(500+P2P_STALL_TIMEOUT_MS,0,500),true);
});
test('connection label follows rendered source, not merely connected data channel',()=>{
  assert.equal(connectionPresentation('negotiating','none','direct').label,'P2P 协商中');
  assert.equal(connectionPresentation('negotiating','ws','direct').label,'WebSocket 中继 · P2P 协商中');
  assert.equal(connectionPresentation('active','rtc','direct').label,'P2P 直连');
  assert.equal(connectionPresentation('active','rtc','turn').label,'TURN 中继');
  assert.equal(connectionPresentation('active','rtc','unknown').label,'WebRTC · 链路未确认');
  assert.equal(connectionPresentation('active','ws','direct').label,'WebSocket 中继 · P2P 恢复检测');
  assert.equal(connectionPresentation('fallback','none','unknown').label,'等待 WebSocket 中继');
  assert.equal(connectionPresentation('fallback','ws','unknown').label,'WebSocket 中继');
  assert.equal(connectionPresentation('closed','rtc','direct').label,'已断开');
});
