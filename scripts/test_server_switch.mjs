import {test} from 'node:test';
import assert from 'node:assert/strict';
import {performServerSwitch} from '../web-ui/src/server-switch.mjs';
function fixture({reachable=true,confirm=true,changeDuringProbe=false,current='https://old.example',target='https://new.example'}={}){
  let active=current;const calls=[];
  const run=()=>performServerSwitch({target,getCurrent:()=>active,
    probe:async value=>{calls.push(`probe:${value}`);if(changeDuringProbe)active='https://other.example';return reachable;},
    stop:async()=>{calls.push('stop');return confirm;},
    commit:()=>{calls.push('commit');active=target;}});
  return {run,calls,getActive:()=>active};
}
test('failed probe preserves working host and original address',async()=>{const f=fixture({reachable:false});assert.equal(await f.run(),'probe_failed');assert.deepEqual(f.calls,['probe:https://new.example']);assert.equal(f.getActive(),'https://old.example');});
test('declined stop does not write address or clear login',async()=>{const f=fixture({confirm:false});assert.equal(await f.run(),'cancelled');assert.deepEqual(f.calls,['probe:https://new.example','stop']);assert.equal(f.getActive(),'https://old.example');});
test('successful probe and stop commit only in that order',async()=>{const f=fixture();assert.equal(await f.run(),'saved');assert.deepEqual(f.calls,['probe:https://new.example','stop','commit']);assert.equal(f.getActive(),'https://new.example');});
test('same-server save does not stop local sharing',async()=>{const f=fixture({target:'https://old.example'});assert.equal(await f.run(),'saved');assert.deepEqual(f.calls,['probe:https://old.example','commit']);});
test('concurrent address change avoids stopping or overwriting',async()=>{const f=fixture({changeDuringProbe:true});assert.equal(await f.run(),'changed');assert.deepEqual(f.calls,['probe:https://new.example']);assert.equal(f.getActive(),'https://other.example');});

import './test_host_readiness.mjs';
