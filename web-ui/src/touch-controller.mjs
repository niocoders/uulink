// Pure geometry and gesture helpers shared by the pointer UI and regression tests.
export function clamp01(n){return Math.max(0,Math.min(1,n));}
export function fittedRect(box,frameWidth,frameHeight){
  const w=Math.max(1,box.width),h=Math.max(1,box.height);
  const scale=Math.min(w/Math.max(1,frameWidth),h/Math.max(1,frameHeight));
  const width=Math.max(1,frameWidth*scale),height=Math.max(1,frameHeight*scale);
  return {left:box.left+(w-width)/2,top:box.top+(h-height)/2,width,height};
}
export function normalizedPoint(rect,x,y){
  return {x:clamp01((x-rect.left)/rect.width),y:clamp01((y-rect.top)/rect.height)};
}
export function cursorDelta(cursor,dx,dy,width,height){
  return {x:clamp01(cursor.x+dx/Math.max(1,width)*1.25),y:clamp01(cursor.y+dy/Math.max(1,height)*1.25)};
}
export function startPad(x,y,now,dragging=false){
  return {startX:x,startY:y,lastX:x,lastY:y,started:now,moved:false,dragging};
}
export function stepPad(gesture,x,y){
  const moved=gesture.moved||Math.hypot(x-gesture.startX,y-gesture.startY)>=8;
  if(!moved&&!gesture.dragging)return {gesture,dx:0,dy:0};
  return {gesture:{...gesture,lastX:x,lastY:y,moved},dx:x-gesture.lastX,dy:y-gesture.lastY};
}
export function shouldTap(gesture,now,cancelled=false){
  return !cancelled&&!gesture.dragging&&!gesture.moved&&now-gesture.started>=0&&now-gesture.started<=350;
}
