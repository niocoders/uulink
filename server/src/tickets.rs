//! Short-lived one-use control tickets: a browser must not place its login JWT in a URL.
use crate::auth::Claims;
use crate::config::generate_random_hex;
use std::{collections::HashMap,sync::Mutex,time::{Duration,Instant}};
use sha2::{Sha256,Digest};

pub const TTL_SECONDS:u64=30;
const MAX_TICKETS:usize=4096;
struct Ticket{device:String,claims:Claims,expires:Instant}
#[derive(Default)]
pub struct TicketStore{entries:Mutex<HashMap<String,Ticket>>}
fn key(ticket:&str)->String{hex::encode(Sha256::digest(ticket.as_bytes()))}
impl TicketStore{
    pub fn issue(&self,device:&str,claims:Claims)->Result<String,String>{
        let mut entries=self.entries.lock().map_err(|_|"连接票据服务不可用".to_string())?;
        let now=Instant::now();entries.retain(|_,v|v.expires>now);
        if entries.len()>=MAX_TICKETS||entries.values().filter(|ticket|ticket.claims.sub==claims.sub).count()>=16{return Err("连接请求过多，请稍后再试".into())}
        let token=generate_random_hex(32);
        entries.insert(key(&token),Ticket{device:device.to_owned(),claims,expires:now+Duration::from_secs(TTL_SECONDS)});
        Ok(token)
    }
    pub fn consume(&self,token:&str,device:&str)->Option<Claims>{
        if token.len()!=64||!token.bytes().all(|b|b.is_ascii_hexdigit()){return None}
        let entry=self.entries.lock().ok()?.remove(&key(token))?;
        if entry.device!=device||entry.expires<=Instant::now(){return None}
        Some(entry.claims)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn claims()->Claims{Claims{sub:1,username:"synthetic".into(),role:"user".into(),exp:usize::MAX,auth_epoch:0}}
    #[test]fn ticket_is_one_use_device_bound_and_expires(){
        let store=TicketStore::default();
        let t=store.issue("a",claims()).unwrap();assert!(store.consume(&t,"a").is_some());assert!(store.consume(&t,"a").is_none());
        let wrong=store.issue("a",claims()).unwrap();assert!(store.consume(&wrong,"b").is_none());assert!(store.consume(&wrong,"a").is_none());
        let old=store.issue("a",claims()).unwrap();store.entries.lock().unwrap().get_mut(&key(&old)).unwrap().expires=Instant::now();
        assert!(store.consume(&old,"a").is_none());
    }
}
