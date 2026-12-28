//! Track only inputs pressed by current, authorized viewers, not local physical keys.
use std::collections::{HashMap,HashSet};

#[derive(Default)]
struct Held{keys:HashSet<String>,buttons:HashSet<String>}
#[derive(Default,Debug,PartialEq,Eq)]
pub struct Releases{pub keys:Vec<String>,pub buttons:Vec<String>}
#[derive(Default)]
pub struct InputState{viewers:HashMap<String,Held>}
impl InputState{
    pub fn join(&mut self,id:&str){if !id.is_empty(){self.viewers.entry(id.to_owned()).or_default();}}
    pub fn active(&self,id:&str)->bool{self.viewers.contains_key(id)}
    pub fn count(&self)->usize{self.viewers.len()}
    pub fn key_held(&self,key:&str)->bool{self.viewers.values().any(|h|h.keys.contains(key))}
    fn button_held(&self,button:&str)->bool{self.viewers.values().any(|h|h.buttons.contains(button))}
    pub fn key(&mut self,id:&str,key:&str,down:bool)->bool{
        let held=self.key_held(key);
        let Some(viewer)=self.viewers.get_mut(id)else{return false};
        if down{if viewer.keys.len()>=64{return false}return viewer.keys.insert(key.to_owned())&&!held}
        if !viewer.keys.remove(key){return false}
        !self.key_held(key)
    }
    pub fn button(&mut self,id:&str,button:&str,down:bool)->bool{
        let held=self.button_held(button);
        let Some(viewer)=self.viewers.get_mut(id)else{return false};
        if down{return viewer.buttons.insert(button.to_owned())&&!held}
        if !viewer.buttons.remove(button){return false}
        !self.button_held(button)
    }
    pub fn leave(&mut self,id:&str)->Releases{
        let Some(held)=self.viewers.remove(id)else{return Releases::default()};
        Releases{keys:held.keys.into_iter().filter(|k|!self.key_held(k)).collect(),buttons:held.buttons.into_iter().filter(|b|!self.button_held(b)).collect()}
    }
    pub fn drain(&mut self)->Releases{
        let mut keys=HashSet::new();let mut buttons=HashSet::new();
        for (_,held) in self.viewers.drain(){keys.extend(held.keys);buttons.extend(held.buttons);}
        Releases{keys:keys.into_iter().collect(),buttons:buttons.into_iter().collect()}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn last_viewer_releases_shared_keys_and_buttons(){
        let mut s=InputState::default();s.join("a");s.join("b");
        assert!(s.key("a","Control",true));assert!(!s.key("b","Control",true));
        assert!(!s.key("unknown","x",true));assert!(s.button("a","left",true));
        let r=s.leave("a");assert!(r.keys.is_empty());assert_eq!(r.buttons,vec!["left"]);
        assert!(!s.key("a","Control",false));assert_eq!(s.leave("b").keys,vec!["Control"]);
    }
    #[test]fn duplicate_down_and_unowned_up_are_ignored(){
        let mut s=InputState::default();s.join("v");
        assert!(s.key("v","a",true));assert!(!s.key("v","a",true));assert!(!s.key("v","b",false));
        assert!(s.key("v","a",false));assert!(!s.key("v","a",false));assert!(s.drain().keys.is_empty());
    }
}
