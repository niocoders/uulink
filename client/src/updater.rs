use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{sync::{atomic::{AtomicBool, AtomicUsize, Ordering}, Arc, Mutex}, time::Duration};
use tauri::AppHandle;
use tokio::io::AsyncWriteExt;

const BASE: &str = "https://github.com/niocoders/uulink/releases";
const KEY: Option<&str> = option_env!("UULINK_UPDATE_PUBLIC_KEY_DER_BASE64");
const MAX_PACKAGE: u64 = 300 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformAsset {pub filename:String,pub size:u64,pub sha256:String,pub url:String}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateManifest {pub version:String,pub tag:String,pub windows_x64:Option<PlatformAsset>,pub linux_x64:Option<PlatformAsset>}
#[derive(Debug, Clone, Serialize)]
pub struct UpdateStatusDto {
    pub current_version:String,pub latest_version:Option<String>,pub state:String,pub message:String,
    pub auto_update:bool,pub verified:bool,pub can_download:bool,pub downloaded_path:Option<String>,
}
impl Default for UpdateStatusDto {
    fn default()->Self{Self{current_version:env!("CARGO_PKG_VERSION").into(),latest_version:None,state:"idle".into(),message:"仅后台检查；签名验证通过后可手动下载官方更新".into(),auto_update:false,verified:false,can_download:false,downloaded_path:None}}
}
pub struct UpdaterState {pub status:Mutex<UpdateStatusDto>,pub busy:AtomicBool}
impl UpdaterState {
    pub fn new()->Self{Self{status:Mutex::new(UpdateStatusDto::default()),busy:AtomicBool::new(false)}}
    // A self-hosted relay server is never an authority for client updates.
    pub fn set_server_url(&self,_url:&str){}
    pub fn get_status(&self)->UpdateStatusDto{self.status.lock().map(|g|g.clone()).unwrap_or_default()}
    fn update(&self,state:&str,msg:String,latest:Option<String>,verified:bool,can_download:bool,path:Option<String>){
        if let Ok(mut g)=self.status.lock(){g.state=state.into();g.message=msg;g.latest_version=latest;g.verified=verified;g.can_download=can_download;g.downloaded_path=path;}
    }
}
struct BusyGuard<'a>(&'a AtomicBool);
impl Drop for BusyGuard<'_>{fn drop(&mut self){self.0.store(false,Ordering::SeqCst)}}

fn parse_semver(raw:&str)->Option<(u64,u64,u64)> {
    let p:Vec<_>=raw.split('.').collect(); if p.len()!=3{return None}
    let n=|s:&str|if s.is_empty()||s.len()>9||!s.bytes().all(|x|x.is_ascii_digit())||(s.len()>1&&s.starts_with('0')){None}else{s.parse::<u64>().ok()};
    Some((n(p[0])?,n(p[1])?,n(p[2])?))
}
pub fn is_newer_version(remote:&str,current:&str)->bool{
    matches!((parse_semver(remote),parse_semver(current)),(Some(a),Some(b)) if a>b)
}
fn verify_signature(key:&[u8],manifest:&[u8],signature:&[u8])->Result<(),String>{
    ring::signature::UnparsedPublicKey::new(&ring::signature::RSA_PKCS1_2048_8192_SHA256,key)
        .verify(manifest,signature).map_err(|_|"官方更新签名验证失败".into())
}
fn valid_asset(m:&UpdateManifest,a:&PlatformAsset,suffix:&str)->bool{
    parse_semver(&m.version).is_some()&&m.tag==format!("v{}",m.version)&&
    a.filename.len()<=160&&!a.filename.is_empty()&&!a.filename.starts_with('.')&&
    a.filename.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))&&a.filename.ends_with(suffix)&&
    a.size>0&&a.size<=MAX_PACKAGE&&a.sha256.len()==64&&a.sha256.bytes().all(|b|b.is_ascii_hexdigit())&&
    a.url==format!("{BASE}/download/{}/{}",m.tag,a.filename)
}
fn asset(m:&UpdateManifest)->Option<&PlatformAsset>{
    if cfg!(target_os="windows"){m.windows_x64.as_ref().filter(|a|valid_asset(m,a,"-setup.exe"))}
    else if cfg!(target_os="linux"){m.linux_x64.as_ref().filter(|a|valid_asset(m,a,".deb"))}
    else{None}
}
fn client()->Result<reqwest::Client,String>{
    reqwest::Client::builder().user_agent(format!("UULink/{}",env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::custom(|a|{
            let u=a.url();
            if a.previous().len()>=5||u.scheme()!="https"||!matches!(u.host_str(),Some("github.com"|"release-assets.githubusercontent.com"|"objects.githubusercontent.com"|"github-releases.githubusercontent.com"))||!u.username().is_empty()||u.password().is_some(){a.error("untrusted update redirect")}else{a.follow()}
        })).connect_timeout(Duration::from_secs(8)).build().map_err(|_|"初始化更新网络失败".into())
}
async fn response(c:&reqwest::Client,url:&str,timeout:Duration)->Result<reqwest::Response,String>{
    c.get(url).timeout(timeout).send().await.map_err(|_|"官方更新服务暂不可用".to_string())?
        .error_for_status().map_err(|_|"官方更新文件不可用".to_string())
}
async fn bounded(c:&reqwest::Client,url:&str,limit:usize)->Result<Vec<u8>,String>{
    let mut r=response(c,url,Duration::from_secs(15)).await?;
    if r.content_length().is_some_and(|n|n>limit as u64){return Err("更新元数据超出大小限制".into())}
    let mut buf=Vec::new();
    while let Some(piece)=r.chunk().await.map_err(|_|"读取更新元数据失败".to_string())?{
        if buf.len().saturating_add(piece.len())>limit{return Err("更新元数据超出大小限制".into())}
        buf.extend_from_slice(&piece);
    }Ok(buf)
}
async fn verified_manifest(c:&reqwest::Client)->Result<UpdateManifest,String>{
    let key=KEY.filter(|s|!s.is_empty()).ok_or_else(||"此构建未配置可信发布公钥；安全更新不可用".to_string())?;
    let key=STANDARD.decode(key).map_err(|_|"可信发布公钥格式无效".to_string())?;
    let raw=bounded(c,&format!("{BASE}/latest/download/latest.json"),128*1024).await?;
    let sig=bounded(c,&format!("{BASE}/latest/download/latest.json.sig"),2048).await?;
    verify_signature(&key,&raw,&sig)?;
    let m:UpdateManifest=serde_json::from_slice(&raw).map_err(|_|"签名清单内容无效".to_string())?;
    if parse_semver(&m.version).is_none()||m.tag!=format!("v{}",m.version){return Err("签名版本号无效".into())}
    Ok(m)
}
pub async fn check_and_apply_silent_update(_app:AppHandle,updater:Arc<UpdaterState>,_active_viewers:Arc<AtomicUsize>)->UpdateStatusDto{
    if updater.busy.swap(true,Ordering::SeqCst){return updater.get_status()}
    let _guard=BusyGuard(&updater.busy);
    updater.update("checking","正在校验官方更新签名…".into(),None,false,false,None);
    let result=async{let c=client()?;verified_manifest(&c).await}.await;
    match result{
        Err(e)=>updater.update("unverified",e,None,false,false,None),
        Ok(m)=>{
            let new=is_newer_version(&m.version,env!("CARGO_PKG_VERSION"));
            let available=new&&asset(&m).is_some();
            let msg=if available{format!("v{} 签名已验证，可下载官方安装包",m.version)}else if new{format!("v{} 无此平台安装包",m.version)}else{"当前已是最新版本或更高版本".into()};
            updater.update(if available{"update_available"}else if new{"no_package"}else{"up_to_date"},msg,Some(m.version),true,available,None);
        }
    }updater.get_status()
}
async fn download_verified(c:&reqwest::Client,a:&PlatformAsset)->Result<String,String>{
    let base=dirs::download_dir().filter(|p|p.is_dir()).ok_or_else(||"未找到下载目录".to_string())?;
    // Random private staging folder avoids overwriting existing user files. No execution.
    let folder=base.join(format!("UULink-update-{:016x}",rand::random::<u64>()));
    tokio::fs::create_dir(&folder).await.map_err(|_|"创建下载目录失败".to_string())?;
    let path=folder.join(&a.filename);
    let result=async{
        let mut r=response(c,&a.url,Duration::from_secs(300)).await?;
        if r.content_length().is_some_and(|n|n!=a.size){return Err("下载安装包大小与签名清单不符".to_string())}
        let mut file=tokio::fs::OpenOptions::new().write(true).create_new(true).open(&path).await.map_err(|_|"无法创建安装包文件".to_string())?;
        let mut hash=Sha256::new();let mut total=0u64;
        while let Some(chunk)=r.chunk().await.map_err(|_|"安装包下载中断".to_string())?{
            total=total.saturating_add(chunk.len() as u64);
            if total>a.size||total>MAX_PACKAGE{return Err("安装包超出签名大小".into())}
            hash.update(&chunk);file.write_all(&chunk).await.map_err(|_|"写入安装包失败".to_string())?;
        }
        if total!=a.size||!hex::encode(hash.finalize()).eq_ignore_ascii_case(&a.sha256){return Err("安装包哈希或大小校验失败".into())}
        file.sync_all().await.map_err(|_|"保存安装包失败".to_string())?;
        Ok(path.to_string_lossy().into_owned())
    }.await;
    if result.is_err(){let _=tokio::fs::remove_file(&path).await;let _=tokio::fs::remove_dir(&folder).await;}
    result
}
pub async fn download_update(updater:Arc<UpdaterState>,expected:String)->Result<UpdateStatusDto,String>{
    if updater.busy.swap(true,Ordering::SeqCst){return Err("正在检查或下载更新，请稍后再试".into())}
    let _guard=BusyGuard(&updater.busy);
    updater.update("downloading","重新验证签名并下载官方安装包…".into(),Some(expected.clone()),false,false,None);
    let result=async{
        let c=client()?;let m=verified_manifest(&c).await?;
        if m.version!=expected||!is_newer_version(&m.version,env!("CARGO_PKG_VERSION")){return Err("版本已变化或并非更高版本，请重新检查".to_string())}
        let a=asset(&m).ok_or_else(||"当前平台没有有效签名安装包".to_string())?;
        download_verified(&c,a).await
    }.await;
    match result{
        Ok(path)=>{updater.update("downloaded",format!("已校验并保存：{path}；请在结束远程会话后手动安装"),Some(expected),true,false,Some(path));Ok(updater.get_status())},
        Err(e)=>{updater.update("error",e.clone(),None,false,false,None);Err(e)}
    }
}
pub fn spawn_background_updater(app:AppHandle,updater:Arc<UpdaterState>,active_viewers:Arc<AtomicUsize>){
    tauri::async_runtime::spawn(async move{tokio::time::sleep(Duration::from_secs(8)).await;loop{
        if updater.get_status().state!="downloaded"{let _=check_and_apply_silent_update(app.clone(),updater.clone(),active_viewers.clone()).await;}
        tokio::time::sleep(Duration::from_secs(30*60)).await;
    }});
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn stable_version_and_asset(){
        assert!(is_newer_version("0.4.2","0.4.1"));assert!(!is_newer_version("0.4.2-beta","0.4.1"));assert!(!is_newer_version("9","0.4.1"));assert!(!is_newer_version("0.04.2","0.4.1"));
        let m=UpdateManifest{version:"0.4.2".into(),tag:"v0.4.2".into(),windows_x64:None,linux_x64:None};
        let mut a=PlatformAsset{filename:"UULink-setup.exe".into(),size:10,sha256:"a".repeat(64),url:format!("{BASE}/download/v0.4.2/UULink-setup.exe")};
        assert!(valid_asset(&m,&a,"-setup.exe"));a.url="https://example.com/UULink-setup.exe".into();assert!(!valid_asset(&m,&a,"-setup.exe"));
        a.filename="../UULink-setup.exe".into();assert!(!valid_asset(&m,&a,"-setup.exe"));
    }
    #[test]fn verifies_rsa_and_rejects_tampering(){
        let key=STANDARD.decode("MIIBCgKCAQEAzWuin0+jdf4NEYbHtdhHBpOwjve2j9VQpzYbMQD/4UAT3sJQh1GK2KF3rWF7kA10ludSlGAdIVyxg+aMq1A6tOEEEyGgFG8pe+if+bSUKS8pZQeMJnm7HUHhEeyMrtX0MEGSpqUy5T7mH75Pl/ani9M5j1/j/24vDDu7EHrYoIvLjD/bSMUziuedeE35vRDJA2XTAY3526bkK+Nm5qhE46XKyuxuAntUKJCjniWNVJjkSyLCTjEaZ071adDet9zHSBWvC1B55c2CuLEb2BOh4LQnUJZvSGCbVp65wk9shqGdl1YCsUC4RuV0kfcOK95mS8Q9YwxjKe2/B3NeusqoswIDAQAB").unwrap();
        let sig=STANDARD.decode("aZsh+DvJOr8PiQYi+JbhvFmeoqIBF3ZyrTdLfTYgbeuqQvmYHgpGSHFa9k6BssGV7t2qt53qQTEWTCYOR4cC964uVLtaDyH9OlQqPLOnF7Ea6tMUC4JwDYLB/73qAX1B/gjy5ACpktJL0iNWnvIU5X0OLurqkptEvFtenox+Wbg4Gfmv/2EbLawGQ9WDl5wFMnPRBSaz61eJSyZMxb2U8K7rtdSGWdrxRQ7Xr9tono4UfsJ0QeZ1F6gpQ0hAWQUA8efCKbaOFrmcvhrL2rvS3SRsjxmIGZNFsXs6CE7WTfq4RXQg9WrLFrLCz/Eo/ZPrSaoaOUM33UM7u6W4gTBNjw==").unwrap();
        assert!(verify_signature(&key,b"uulink fixture manifest test",&sig).is_ok());
        assert!(verify_signature(&key,b"uulink fixture manifest tampered",&sig).is_err());
        let mut bad=sig;bad[0]^=1;assert!(verify_signature(&key,b"uulink fixture manifest test",&bad).is_err());
    }
}
