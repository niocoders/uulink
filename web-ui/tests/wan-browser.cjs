// Requires a running local production UI and Playwright/Chromium. Uses no external network/device.
// UULINK_UI_ORIGIN=http://127.0.0.1:4180 CHROMIUM_PATH=/path/chromium node web-ui/tests/wan-browser.cjs
const {chromium}=require('playwright');const assert=require('node:assert/strict');
(async()=>{
 const origin=process.env.UULINK_UI_ORIGIN||'http://127.0.0.1:4180';
 const browser=await chromium.launch({executablePath:process.env.CHROMIUM_PATH,headless:true,args:['--no-sandbox','--disable-dev-shm-usage']});
 try{
  const page=await browser.newPage({viewport:{width:390,height:844},hasTouch:true});const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript((origin)=>{
   sessionStorage.setItem('uulink_auth_token','synthetic-only');sessionStorage.setItem('uulink_auth_origin',origin);
   window.RTCPeerConnection=undefined;window.__streamCommands=[];
   class FixtureSocket {
    static OPEN=1;readyState=1;bufferedAmount=0;
    constructor(){
     window.__fixtureWs=this;
     setTimeout(async()=>{
      this.onopen?.();this.message({type:'session_ready',viewer_id:'test-viewer',adaptive_video:true,viewer_count:1,monitors:[{id:0,name:'Synthetic',width:640,height:360}],stream_policy:{default_fps:60,default_quality:82,max_fps:120,max_quality:96,max_bitrate_mbps:50},ice_servers:[]});
      const c=document.createElement('canvas');c.width=640;c.height=360;const g=c.getContext('2d');g.fillStyle='rgb(22,80,155)';g.fillRect(0,0,640,360);
      const jpeg=await new Promise(r=>c.toBlob(r,'image/jpeg',.65));
      // Intentional constrained fixture cadence (not a measured WAN connection).
      this.timer=setInterval(()=>this.onmessage?.({data:jpeg}),125);
     },50);
    }
    message(obj){this.onmessage?.({data:JSON.stringify(obj)});}
    send(raw){const m=JSON.parse(raw);if(m.type==='stream_config')window.__streamCommands.push(m);if(m.type==='ping')setTimeout(()=>this.message({type:'pong',ts:m.ts}),150);}
    close(){this.readyState=3;clearInterval(this.timer);this.onclose?.();}
   }
   window.WebSocket=FixtureSocket;
  },origin);
  await page.route('**/api/**',route=>{
   const p=new URL(route.request().url()).pathname;
   let body={};
   if(p==='/api/setup/status')body={initialized:true,brand_name:'UULink fixture',version:'0.4.1',db_mode:'sqlite',allow_register:false};
   else if(p==='/api/auth/me')body={id:1,username:'fixture',role:'user'};
   else if(p==='/api/devices')body={devices:[{device_id:'12345678',owner_id:1,name:'Synthetic PC',os:'Windows',online:true,monitors:[{id:0,width:640,height:360}]}]};
   else if(p.endsWith('/control-ticket'))body={ticket:'fixture-ticket'};
   return route.fulfill({status:200,json:body});
  });
  await page.goto(origin);
  await page.getByRole('button',{name:'设备列表',exact:true}).click();
  await page.locator('.dev-item').getByRole('button',{name:'远程控制'}).click();
  await page.waitForFunction(()=>document.querySelector('.remote-canvas')?.width===640);
  const commands=()=>page.evaluate(()=>window.__streamCommands);
  const first=(await commands())[0];assert.deepEqual({fps:first.fps,quality:first.quality,scale:first.scale,bitrate_mbps:first.bitrate_mbps,adaptive:first.adaptive},{fps:24,quality:65,scale:.7,bitrate_mbps:5,adaptive:true});
  await page.waitForFunction(()=>window.__streamCommands.some(m=>m.adaptive&&m.bitrate_mbps<5),{},{timeout:12000});
  assert.match(await page.locator('.net-tag').innerText(),/WebSocket/);
  await page.waitForFunction(()=>document.querySelector('.hud-stat')?.innerText.includes('Mbps'));
  await page.evaluate(()=>window.__fixtureWs.message({type:'viewer_count',viewer_count:2}));
  await page.getByText('自适应暂停',{exact:true}).waitFor();const count=(await commands()).length;
  await page.waitForTimeout(6500);assert.equal((await commands()).length,count,'shared capture must not receive automatic config');
  await page.locator('.hud-sel').selectOption('eco');const manual=(await commands()).at(-1);assert.equal(manual.adaptive,undefined);assert.equal(manual.fps,30);assert.equal(manual.bitrate_mbps,5);
  const quit=page.locator('.hud-bar .quit');assert.ok(await quit.isVisible());const b=await quit.boundingBox();assert.ok(b.x>=0&&b.x+b.width<=390,'quit visible without horizontal scroll');
  await page.getByTitle('收起控制栏').click();
  const mini=page.locator('.hud-mini');assert.ok(await mini.isVisible());const m=await mini.boundingBox();assert.ok(m.x>=0&&m.x+m.width<=390.5,'compact HUD fits viewport');
  await mini.getByRole('button',{name:'结束远控'}).click();await page.locator('.session-root').waitFor({state:'detached'});assert.deepEqual(errors,[]);
  console.log('PASS actual browser UI: mock JPEG relay render, constrained cadence downshift, measured payload display, shared-view pause, manual preset, mobile HUD and stop.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exit(1)});
