import {test} from 'node:test';
import assert from 'node:assert/strict';
import {normalizeServerUrl,needsHttpConsent,httpConsentGranted,confirmHttpConsent} from '../web-ui/src/server-origin.mjs';
test('HTTP and HTTPS origins supported explicitly; IP:port is HTTP, bare DNS is HTTPS',()=>{
 for(const [raw,expected] of [['192.168.1.4:9527','http://192.168.1.4:9527'],['http://desk.example.com:9527/','http://desk.example.com:9527'],['desk.example.com','https://desk.example.com'],['https://desk.example.com:443','https://desk.example.com'],['[::1]:9527','http://[::1]:9527']])assert.equal(normalizeServerUrl(raw),expected);
 for(const bad of ['http://user:pass@desk.example.com','file:///tmp/x','https://desk.example.com/api','http://example.com/?x=1','http://example.com/#secret','http://host:0','http://host:65536','https://foo\\bar','https://foo\nbar'])assert.equal(normalizeServerUrl(bad),'',bad);
});
test('remote plaintext needs explicit session origin approval, no scheme/port bypass',()=>{
 const values=new Map();const store={getItem:k=>values.get(k)||null,setItem:(k,v)=>values.set(k,v)};
 const a='http://desk.example.com:9527';assert.equal(needsHttpConsent(a),true);assert.equal(httpConsentGranted(a,store),false);
 assert.equal(confirmHttpConsent(a,store,()=>false),false);assert.equal(values.size,0);
 assert.equal(confirmHttpConsent(a,store,()=>true),true);assert.equal(httpConsentGranted(a,store),true);
 assert.equal(httpConsentGranted('http://desk.example.com:9528',store),false);assert.equal(needsHttpConsent('https://desk.example.com'),false);
 assert.equal(needsHttpConsent('http://127.0.0.1:9527'),false);assert.equal(httpConsentGranted('http://localhost',store),true);
 assert.equal(httpConsentGranted(a,{getItem:()=>null,setItem:()=>{}}),false);
});
