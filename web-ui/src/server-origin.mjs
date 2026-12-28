// Validate origins without changing protocols or allowing embedded credentials.
export function normalizeServerUrl(raw){
  let clean=raw.trim();
  if(!clean||/\s/.test(clean)||clean.includes('\\')||clean.includes('?')||clean.includes('#'))return '';
  if(!/^https?:\/\//i.test(clean)){
    // Bare numeric IP/localhost addresses are common for standalone installations;
    // bare DNS names retain the safer HTTPS default. Users can explicitly type http://.
    if(/^[a-z][a-z0-9+.-]*:\/\//i.test(clean))return '';
    clean=(/^(?:localhost|(?:\d{1,3}\.){3}\d{1,3}|\[[0-9a-f:]+\])(?::\d+)?\/?$/i.test(clean)?'http://':'https://')+clean;
  }
  try{
    const u=new URL(clean);
    if(!['http:','https:'].includes(u.protocol)||!u.hostname||u.username||u.password||u.pathname!=='/'||u.search||u.hash||u.port==='0')return '';
    return u.origin;
  }catch{return '';}
}
export function needsHttpConsent(raw){
  const origin=normalizeServerUrl(raw);if(!origin)return false;
  const u=new URL(origin);
  return u.protocol==='http:'&&!['localhost','127.0.0.1','[::1]'].includes(u.hostname);
}
export function httpConsentGranted(raw,storage){
  const origin=normalizeServerUrl(raw);
  if(!origin)return false;
  return !needsHttpConsent(origin)||storage.getItem('uulink_http_consent:'+origin)==='yes';
}
export function confirmHttpConsent(raw,storage,confirm){
  const origin=normalizeServerUrl(raw);if(!origin)return false;
  if(httpConsentGranted(origin,storage))return true;
  if(!confirm(origin))return false;
  storage.setItem('uulink_http_consent:'+origin,'yes');return true;
}
