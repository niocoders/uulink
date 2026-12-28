//! Host-only persistent authorization. Disabled unless an administrator explicitly
//! chooses a validated HTTPS origin behind a trusted loopback reverse proxy.
use axum::http::HeaderMap;
use rand::{rngs::OsRng,RngCore};
use sha2::{Digest,Sha256};
use std::net::SocketAddr;
use tokio::sync::watch;

pub const HEADER_SCHEME:&str="UULinkHost ";
pub const MAX_GRANT_SECONDS:i64=30*24*60*60;
const TOKEN_PREFIX:&str="uuhg1_";

#[derive(Clone)]
pub struct GrantTransport { pub origin:String, pub generation:String }
fn hex_lower(s:&str,n:usize)->bool{s.len()==n&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
pub fn https_origin(raw:&str)->Option<String>{
    if raw.trim()!=raw||raw.is_empty()||raw.contains('\\')||raw.chars().any(char::is_whitespace){return None}
    let u=url::Url::parse(raw).ok()?;
    if u.scheme()!="https"||u.host_str().is_none()||!u.username().is_empty()||u.password().is_some()||
        u.path()!="/"||u.query().is_some()||u.fragment().is_some()||u.port()==Some(0){return None}
    Some(u.origin().ascii_serialization())
}
impl GrantTransport{
    pub fn from_values(origin:&str,generation:&str,bind:&str)->Option<Self>{
        if !bind.parse::<SocketAddr>().ok()?.ip().is_loopback()||!hex_lower(generation,32){return None}
        Some(Self{origin:https_origin(origin)?,generation:generation.into()})
    }
    pub fn configured(bind:&str)->Option<Self>{
        Self::from_values(&std::env::var("UULINK_HOST_GRANTS_ORIGIN").ok()?,
            &std::env::var("UULINK_HOST_GRANTS_GENERATION").ok()?,bind)
    }
    /// The app deliberately serves HTTP on loopback behind a TLS terminator.
    /// Never accept forwarded HTTPS metadata from an external peer, public listener,
    /// duplicate header, or a different public Host. Proxy MUST replace incoming header.
    pub fn permits(&self,peer:Option<SocketAddr>,headers:&HeaderMap)->bool{
        if !peer.is_some_and(|p|p.ip().is_loopback()){return false}
        if one_header(headers,"x-forwarded-proto")!=Some("https"){return false}
        let Some(host)=one_header(headers,"host")else{return false};
        https_origin(&format!("https://{host}")).as_deref()==Some(self.origin.as_str())
    }
}
pub fn one_header<'a>(headers:&'a HeaderMap,name:&str)->Option<&'a str>{
    let all=headers.get_all(name);
    let mut values=all.iter();
    let value=values.next()?.to_str().ok()?;
    if values.next().is_some(){None}else{Some(value)}
}
pub fn generate_secret()->Result<String,String>{
    let mut bytes=[0u8;32];OsRng.try_fill_bytes(&mut bytes).map_err(|_|"设备授权随机数不可用".to_string())?;
    Ok(format!("{TOKEN_PREFIX}{}",hex::encode(bytes)))
}
pub fn secret_digest(secret:&str)->Option<String>{
    if !hex_lower(secret.strip_prefix(TOKEN_PREFIX)?,64){return None}
    Some(hex::encode(Sha256::digest(secret.as_bytes())))
}
/// Revoked sessions stop accepting new controllers immediately and wake both WS
/// loops; expiry is checked locally and DB validity is rechecked periodically.
#[derive(Clone)]
pub struct GrantSession{pub id:String,pub expires_at:i64,revoked:watch::Sender<bool>}
impl GrantSession{
    pub fn new(id:String,expires_at:i64)->Self{let (revoked,_)=watch::channel(false);Self{id,expires_at,revoked}}
    pub fn active(&self)->bool{!*self.revoked.borrow()&&chrono::Utc::now().timestamp()<self.expires_at}
    pub fn cancel(&self){self.revoked.send_replace(true);}
    pub fn subscribe(&self)->watch::Receiver<bool>{self.revoked.subscribe()}
}
pub async fn wait_revoked(receiver:&mut Option<watch::Receiver<bool>>){
    let Some(rx)=receiver.as_mut()else{return std::future::pending::<()>().await};
    loop{if *rx.borrow(){return}if rx.changed().await.is_err(){return}}
}

#[cfg(test)]
mod tests{
    use super::*;
    use axum::http::HeaderValue;
    fn fixture()->GrantTransport{GrantTransport::from_values("https://desk.example:9443",&"a".repeat(32),"127.0.0.1:9527").unwrap()}
    #[test]fn persistent_transport_needs_https_loopback_and_exact_proxy_origin(){
        let generation="a".repeat(32);
        for (origin,bind) in [("http://desk.example:9443","127.0.0.1:9527"),("https://desk.example:9443","0.0.0.0:9527"),("https://user@desk.example","127.0.0.1:9527"),("https://desk.example/api","127.0.0.1:9527")]{
            assert!(GrantTransport::from_values(origin,&generation,bind).is_none());
        }
        assert!(GrantTransport::from_values("https://desk.example","","127.0.0.1:9527").is_none());
        let transport=fixture();let mut headers=HeaderMap::new();headers.insert("host",HeaderValue::from_static("desk.example:9443"));
        let peer=Some("127.0.0.1:1234".parse().unwrap());assert!(!transport.permits(peer,&headers));
        headers.insert("x-forwarded-proto",HeaderValue::from_static("https"));
        assert!(transport.permits(peer,&headers));
        assert!(!transport.permits(None,&headers));
        assert!(!transport.permits(Some("192.0.2.3:1234".parse().unwrap()),&headers));
        headers.append("x-forwarded-proto",HeaderValue::from_static("http"));assert!(!transport.permits(peer,&headers));
        headers.insert("x-forwarded-proto",HeaderValue::from_static("https"));
        headers.insert("host",HeaderValue::from_static("other.example:9443"));assert!(!transport.permits(peer,&headers));
    }
    #[test]fn distinct_opaque_secret_never_a_login_jwt(){
        let a=generate_secret().unwrap();let b=generate_secret().unwrap();assert_ne!(a,b);
        let digest=secret_digest(&a).unwrap();assert_ne!(digest,a);assert_eq!(digest.len(),64);
        assert!(secret_digest("not-a-grant").is_none());
        assert!(secret_digest(&format!(" {a}")).is_none());
        assert!(crate::auth::decode_token(&a,"test").is_err());
        let jwt=crate::auth::issue_token(1,"owner","user","test",0).unwrap();assert!(secret_digest(&jwt).is_none());
    }
    #[tokio::test]async fn cancel_before_or_after_subscribe_is_not_lost(){
        let session=GrantSession::new("test".into(),chrono::Utc::now().timestamp()+60);assert!(session.active());
        let mut receiver=Some(session.subscribe());session.cancel();assert!(!session.active());
        tokio::time::timeout(std::time::Duration::from_millis(50),wait_revoked(&mut receiver)).await.unwrap();
        let mut receiver=Some(session.subscribe());tokio::time::timeout(std::time::Duration::from_millis(50),wait_revoked(&mut receiver)).await.unwrap();
        assert!(!GrantSession::new("expired".into(),chrono::Utc::now().timestamp()).active());
    }
}
