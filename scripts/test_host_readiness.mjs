import test from 'node:test';
import assert from 'node:assert/strict';
import {loadHostReminder,saveHostReminder,requestHostStart,withHostStartBlocked} from '../web-ui/src/host-readiness.mjs';

const options=()=>{
  const session={serverUrl:'https://desk.example.test',token:'synthetic-current-login',allowInsecureHttp:true};
  const calls=[];
  return {session, calls, args:{
    session:()=>({...session}),
    status:async()=>({running:false,stopping:false,active_viewers:0}),
    confirm:()=>true,
    start:async p=>calls.push(p),
  }};
};
test('preference defaults off and stores only a boolean, fails closed if storage unavailable',()=>{
  const data=new Map();const storage={getItem:k=>data.get(k),setItem:(k,v)=>data.set(k,v),removeItem:k=>data.delete(k)};
  assert.equal(loadHostReminder(storage),false);
  assert.equal(saveHostReminder(storage,true),true);
  assert.equal(loadHostReminder(storage),true);
  assert.deepEqual([...data.values()],['1']);
  saveHostReminder(storage,false);assert.equal(loadHostReminder(storage),false);
  const blocked={getItem(){throw new Error()},setItem(){throw new Error()}};
  assert.equal(loadHostReminder(blocked),false);assert.equal(saveHostReminder(blocked,true),false);
});
test('never starts without explicit affirmative local consent',async()=>{
  const x=options();x.args.confirm=()=>false;
  assert.equal(await requestHostStart(x.args),'cancelled');assert.equal(x.calls.length,0);
  x.args.confirm=()=>undefined;assert.equal(await requestHostStart(x.args),'cancelled');assert.equal(x.calls.length,0);
});
test('current login and exact origin consent are prerequisites',async()=>{
  const x=options();x.session.token='';
  assert.equal(await requestHostStart(x.args),'login_required');
  x.session.token='synthetic';x.session.allowInsecureHttp=false;
  assert.equal(await requestHostStart(x.args),'origin_unapproved');assert.equal(x.calls.length,0);
});
test('unknown, running, stopping, or active-viewer status is fail closed',async()=>{
  for(const s of [null,{}, {running:true,stopping:false,active_viewers:0}, {running:false,stopping:true,active_viewers:0},{running:false,stopping:false,active_viewers:1}]){
    const x=options();x.args.status=async()=>s;
    assert.equal(await requestHostStart(x.args),'not_idle');assert.equal(x.calls.length,0);
  }
});
test('switching account or exact server during confirmation aborts stale start',async()=>{
  for(const change of [s=>s.token='new-token',s=>s.serverUrl='https://other.example.test',s=>s.allowInsecureHttp=false]){
    const x=options();x.args.confirm=()=>{change(x.session);return true;};
    assert.equal(await requestHostStart(x.args),'session_changed');assert.equal(x.calls.length,0);
  }
});
test('permitted startup forwards only the captured current-session consent once',async()=>{
  const x=options();assert.equal(await requestHostStart(x.args),'started');
  assert.deepEqual(x.calls,[{serverUrl:x.session.serverUrl,token:x.session.token,accessPassword:'',confirmed:true,allowInsecureHttp:true}]);
});
test('duplicate requests and lifecycle transitions cannot race startup',async()=>{
  const x=options();let resume;let finish;const entered=new Promise(r=>finish=r);
  x.args.start=async p=>{x.calls.push(p);finish();await new Promise(r=>resume=r);};
  const first=requestHostStart(x.args);await entered;
  assert.equal(await requestHostStart(x.args),'busy');
  const steps=[];const transition=withHostStartBlocked(async()=>{steps.push('stopped');});
  assert.deepEqual(steps,[]);
  assert.equal(await requestHostStart(x.args),'busy');
  resume();assert.equal(await first,'started');await transition;
  assert.deepEqual(steps,['stopped']);assert.equal(x.calls.length,1);
});
test('logout/switch pending while status check resolves cancels startup rather than asking',async()=>{
  const x=options();let resume;let entered;const ready=new Promise(r=>entered=r);
  let prompted=false;x.args.confirm=()=>{prompted=true;return true;};
  x.args.status=async()=>{entered();return await new Promise(r=>resume=r);};
  const first=requestHostStart(x.args);await ready;
  const transition=withHostStartBlocked(async()=>{});
  resume({running:false,stopping:false,active_viewers:0});
  assert.equal(await first,'session_changed');await transition;
  assert.equal(prompted,false);assert.equal(x.calls.length,0);
});
test('multiple lifecycle transitions are serialized and failures release the lock',async()=>{
  const x=options();const steps=[];let resume;let entered;const ready=new Promise(r=>entered=r);
  const first=withHostStartBlocked(async()=>{steps.push('first');entered();await new Promise(r=>resume=r);throw new Error('stop failed');});
  const second=withHostStartBlocked(async()=>{steps.push('second');});
  await ready;assert.equal(await requestHostStart(x.args),'busy');assert.deepEqual(steps,['first']);
  resume();await assert.rejects(first,/stop failed/);await second;
  assert.deepEqual(steps,['first','second']);assert.equal(await requestHostStart(x.args),'started');
});
