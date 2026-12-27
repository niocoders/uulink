import {test} from 'node:test';
import assert from 'node:assert/strict';
import {fittedRect,normalizedPoint,cursorDelta,startPad,stepPad,shouldTap} from '../web-ui/src/touch-controller.mjs';
test('letterbox geometry fits actual image and clamps edges',()=>{
 const r=fittedRect({left:10,top:20,width:300,height:600},1920,1080);
 assert.equal(r.width,300);assert.equal(r.height,168.75);
 assert.deepEqual(normalizedPoint(r,160,320),{x:.5,y:.5});
 assert.deepEqual(normalizedPoint(r,-10,999),{x:0,y:1});
});
test('finger jitter performs a tap without cursor movement; pan is never a click',()=>{
 let g=startPad(100,200,0);let step=stepPad(g,104,204);
 assert.deepEqual([step.dx,step.dy],[0,0]);assert.equal(shouldTap(step.gesture,100),true);
 step=stepPad(step.gesture,120,205);assert.deepEqual([step.dx,step.dy],[20,5]);assert.equal(shouldTap(step.gesture,100),false);
 step=stepPad(step.gesture,100,200);assert.equal(shouldTap(step.gesture,120),false);
});
test('native cancel and long hold never create a click; explicit drag moves immediately',()=>{
 let g=startPad(10,10,0);
 assert.equal(shouldTap(g,100,true),false);assert.equal(shouldTap(g,500),false);
 g=startPad(10,10,0,true);const step=stepPad(g,11,12);
 assert.deepEqual([step.dx,step.dy],[1,2]);assert.equal(shouldTap(step.gesture,20),false);
});
test('relative cursor is normalized and bounded',()=>{
 assert.deepEqual(cursorDelta({x:.5,y:.5},40,-20,100,100),{x:1,y:.25});
 assert.deepEqual(cursorDelta({x:.5,y:.5},-100,100,50,50),{x:0,y:1});
});
