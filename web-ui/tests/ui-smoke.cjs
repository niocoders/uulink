const { chromium } = require('playwright');
const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs');
const preview = new URL(process.env.UULINK_UI_TEST_URL || 'http://127.0.0.1:4179');
if (preview.protocol !== 'http:' || preview.hostname !== '127.0.0.1') throw new Error('Use only a local loopback Vite preview; never run this fixture against a real server.');
const screenshots = process.env.UULINK_UI_SCREENSHOT_DIR;
if(screenshots) fs.mkdirSync(screenshots,{recursive:true});
async function capture(page,name){
 if(!screenshots)return;
 // The test-only label is intentionally absent from the application.
 await page.evaluate(()=>{
   if(document.querySelector('#synthetic-fixture-label'))return;
   const mark=document.createElement('div');
   mark.id='synthetic-fixture-label';mark.textContent='界面预览 · 合成演示数据';
   mark.style.cssText='position:fixed;right:12px;bottom:'+(innerWidth<701?'76':'12')+'px;z-index:9999;pointer-events:none;padding:5px 9px;background:#17253b;color:white;border-radius:5px;font-size:11px;font-weight:600;';
   document.body.append(mark);
 });
 await page.waitForTimeout(200);
 await page.screenshot({path:path.join(screenshots,name+'.png')});
 await page.evaluate(()=>document.querySelector('#synthetic-fixture-label')?.remove());
}
(async () => {
 const browser=await chromium.launch({ ...(process.env.UULINK_UI_TEST_CHROMIUM ? {executablePath:process.env.UULINK_UI_TEST_CHROMIUM} : {}),headless:true,args:['--no-sandbox','--disable-dev-shm-usage'] });
 const now='2026-12-28T13:00:00Z';
 const devices=[
  {device_id:'12345678',owner_id:1,name:'Office-PC',remark:'办公室电脑',os:'Windows',online:true,monitors:[{id:0,name:'Primary',width:1920,height:1080,is_primary:true}],last_seen:now},
  {device_id:'87654321',owner_id:1,name:'Home-PC',remark:'家用工作站',os:'Linux',online:false,monitors:[],last_seen:now},
  {device_id:'76543210',owner_id:1,name:'Lab-01',remark:'测试电脑',os:'Windows',online:true,monitors:[{id:0,width:2560,height:1440}],last_seen:now}];
 const logs=[];
 async function setup(width,height,role,{desktop=false,android=false,logged=false,fail=false,uninitialized=false}={}) {
  const ctx=await browser.newContext({viewport:{width,height}, userAgent:android?'UULinkAndroidController/0.4.1':'UULinkUITest'});
  const p=await ctx.newPage();
  p.on('pageerror',e=>logs.push(e.message));
  const origin=preview.origin, tauriOrigin='http://127.0.0.1:9527';
  const user={id:1,username:role==='admin'?'系统管理员':'示例用户',role};
  if(desktop||logged) await p.addInitScript(({desktop,logged,origin,tauriOrigin})=>{
    if (desktop) Object.defineProperty(window,'__TAURI_INTERNALS__',{value:{invoke:async(name)=> {
      if (name==='get_host_info')return {device_id:'12345678',hostname:'Office-PC',os:'Windows',access_password:'',monitors:[],rdp_enabled:false,agent_running:false,privacy_active:false,agent_connected:false,active_viewers:0};
      if(name==='get_local_host_status')return {running:false,connected:false,stopping:false,active_viewers:0};
      return null;
    }}});
    if(logged){sessionStorage.setItem('uulink_auth_token','synthetic-ui-fixture');sessionStorage.setItem('uulink_auth_origin',desktop?tauriOrigin:origin)}
  },{desktop,logged,origin,tauriOrigin});
  const respond=async(route)=>{
    const path=new URL(route.request().url()).pathname; let body;
    if(path==='/api/setup/status')body={initialized:!uninitialized,brand_name:'UULink 远程',version:'0.4.1',db_mode:'sqlite',allow_register:false,public_url:'',online_hosts:2};
    else if(path==='/api/auth/login')body={token:'synthetic-ui-fixture',user};
    else if(path==='/api/auth/me')body=user;
    else if(path==='/api/admin/overview')body={online_hosts:2,total_devices:3,total_users:5,active_sessions:1,uptime_secs:128401,version:'0.4.1',db_mode:'sqlite'};
    else if(path==='/api/admin/config')body={brand_name:'UULink 远程',public_url:'',allow_register:false,default_fps:60,default_quality:82,max_fps:120,max_quality:96,max_bitrate_mbps:50};
    else if(path==='/api/admin/devices'||path==='/api/devices')body={devices};
    else if(path==='/api/admin/users')body={users:[{id:1,username:'系统管理员',role:'admin',created_at:now,auth_epoch:1},{id:2,username:'普通用户',role:'user',created_at:now,auth_epoch:0}]};
    else if(path==='/api/admin/update/status')body={enabled:true,database_supported:true,running_version:'0.4.1',latest:'0.4.1',state:'up_to_date',signed:false,message:'当前已为最新版本',notes:'',active_sessions:0};
    else body={};
    if(fail&&(path.startsWith('/api/admin/')||path==='/api/devices'))return route.fulfill({status:503,headers:{'access-control-allow-origin':'*','access-control-allow-headers':'*'},json:{error:'测试接口不可用'}});
    if(route.request().method()==='OPTIONS')return route.fulfill({status:204,headers:{'access-control-allow-origin':'*','access-control-allow-headers':'*','access-control-allow-methods':'GET,POST,OPTIONS'}});
    return route.fulfill({status:200,headers:{'access-control-allow-origin':'*','access-control-allow-headers':'*'},json:body});
  };
  await p.route('**/api/**',respond);
  await p.goto(origin);
  await p.waitForTimeout(300);
  return {p,ctx};
 }
 async function noHorizontal(p,label) {
  const widths=await p.evaluate(()=>({scroll:document.documentElement.scrollWidth,client:document.documentElement.clientWidth,content:document.querySelector('.uu-content')?.scrollWidth,contentClient:document.querySelector('.uu-content')?.clientWidth,main:document.querySelector('.uu-main')?.scrollWidth}));
  assert.ok(widths.scroll<=widths.client+1, label+': '+JSON.stringify(widths));
  assert.ok((widths.content||0)<=(widths.contentClient||0)+1,label+': '+JSON.stringify(widths));
  console.log(label,widths);
 }
 const {p:admin,ctx:adminCtx}=await setup(1440,900,'admin');
 await admin.getByRole('button',{name:/登录账号/}).click();
 await admin.getByLabel('用户名').fill('synthetic');
 await admin.getByLabel('登录密码').fill('only-fixture');
 await admin.getByRole('button',{name:/登\s*录/}).last().click();
 await admin.getByRole('heading',{name:'全局管理后台'}).waitFor();
 await admin.getByRole('progressbar',{name:'设备在线率'}).waitFor();
 assert.equal(await admin.getByRole('progressbar').getAttribute('aria-valuenow'),'67');
 assert.equal(await admin.locator('.mini-table tbody tr').count(),3);
 await admin.getByRole('heading',{name:'平台总览'}).waitFor();
 await admin.waitForTimeout(3000); // Wait until login toast and transition finish.
 await capture(admin,'uulink-admin-desktop');
 await noHorizontal(admin,'admin desktop');
 assert.equal(await admin.locator('.rail-item[aria-current=page]').count(),1);
 assert.equal(await admin.locator('.rail-item.active').count(),1);
 await admin.getByRole('button',{name:'设备管理',exact:true}).click();
 await admin.getByRole('textbox',{name:'搜索设备'}).fill('办公室');
 assert.equal(await admin.locator('tbody tr').count(),1);
 await admin.getByRole('button',{name:'用户管理',exact:true}).click();
 assert.equal(await admin.locator('tbody tr').count(),2);
 await admin.getByRole('button',{name:'系统更新',exact:true}).click();
 await admin.getByText('已是最新',{exact:true}).waitFor();
 assert.equal(await admin.getByRole('button',{name:'确认并安装签名更新'}).isDisabled(),true);
 await admin.setViewportSize({width:390,height:844});
 await admin.getByRole('button',{name:'平台总览',exact:true}).click();
 await capture(admin,'uulink-admin-mobile');
 await noHorizontal(admin,'admin mobile');
 await adminCtx.close();

 const {p:user,ctx:userCtx}=await setup(960,640,'user',{desktop:true,logged:true});
 await user.getByRole('heading',{name:'远程控制',exact:true}).waitFor();
 await user.getByText('本机设备代码',{exact:true}).waitFor();
 assert.equal(await user.getByRole('button',{name:'开启本机被控'}).count(),1);
 await user.getByText('Office-PC',{exact:true}).waitFor();
 await user.locator('.quality-control select').selectOption('eco');
 assert.equal(await user.evaluate(()=>localStorage.getItem('uulink_default_preset')),'eco');
 await user.locator('.quality-control select').selectOption('server_default');
 await user.waitForTimeout(2950); // Remove the preset toast before taking a screenshot.

 await capture(user,'uulink-client-desktop');
 await noHorizontal(user,'client desktop 960x640');
 await user.setViewportSize({width:840,height:560});
 await noHorizontal(user,'client Tauri minimum 840x560');
 await user.setViewportSize({width:960,height:640});
 assert.equal(await user.getByRole('button',{name:'管理后台',exact:true}).count(),0);
 await user.getByRole('button',{name:'设备列表',exact:true}).click();
 await user.getByText('办公室电脑',{exact:true}).waitFor();
 assert.equal(await user.locator('.dev-item').count(),3);
 await user.getByRole('button',{name:/离线 1/}).click();
 assert.equal(await user.locator('.dev-item').count(),1);
 assert.equal(await user.locator('.dev-item').getByRole('button',{name:'远程控制'}).isDisabled(),true);
 await user.getByRole('button',{name:/全部 3/}).click();
 await capture(user,'uulink-devices-desktop');
 await noHorizontal(user,'devices desktop');
 await user.getByRole('button',{name:'设置',exact:true}).click();
 await user.getByRole('heading',{name:'自建服务器设置'}).waitFor();
 await noHorizontal(user,'settings desktop');
 await userCtx.close();

 const {p:mobile,ctx:mobileCtx}=await setup(390,844,'user',{android:true,logged:true});
 await mobile.getByRole('heading',{name:'远程控制',exact:true}).waitFor();
 assert.equal(await mobile.getByRole('button',{name:'MSTSC 连接'}).count(),0);
 await capture(mobile,'uulink-client-mobile');
 await noHorizontal(mobile,'client Android 390');
 const mobilePanelBounds=await mobile.evaluate(()=>{
   const bounds=selector=>document.querySelector(selector).getBoundingClientRect();
   return {connectBottom:bounds('.connect-card').bottom,localTop:bounds('.local-card').top,localBottom:bounds('.local-card').bottom,recentTop:bounds('.bottom-card').top};
 });
 assert.ok(mobilePanelBounds.connectBottom<=mobilePanelBounds.localTop+1 && mobilePanelBounds.localBottom<=mobilePanelBounds.recentTop+1,'Mobile workspace panels must not overlap: '+JSON.stringify(mobilePanelBounds));

 await mobile.getByRole('button',{name:'设备列表',exact:true}).click();
 await mobile.getByText('办公室电脑',{exact:true}).waitFor();
 await noHorizontal(mobile,'devices Android 390');
 await mobile.getByRole('button',{name:'设置',exact:true}).click();
 await mobile.getByRole('heading',{name:'自建服务器设置'}).waitFor();
 await capture(mobile,'uulink-settings-mobile');
 await noHorizontal(mobile,'settings Android 390');
 await mobileCtx.close();

 const {p:bad,ctx:badCtx}=await setup(390,844,'admin',{logged:true,fail:true});
 await bad.getByRole('alert').waitFor();
 assert.equal(await bad.getByRole('progressbar').count(),0);
 await noHorizontal(bad,'admin failed-metrics mobile');
 await badCtx.close();
 const {p:wiz,ctx:wizCtx}=await setup(390,844,'user',{uninitialized:true});
 await wiz.locator('.wizard-card').waitFor();
 await capture(wiz,'uulink-setup-mobile');
 await noHorizontal(wiz,'setup mobile');
 await wizCtx.close();
 await browser.close();
 assert.deepEqual(logs,[]);
 console.log('PASS: login, admin tabs/search/progress/update gate, desktop host display, account role nav, device filter, mobile absence of MSTSC, responsive layouts, failure and setup.');
})().catch(e=>{console.error(e);process.exit(1)});
