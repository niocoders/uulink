use crate::capture::list_monitors;
use enigo::{Axis, Button, Coordinate, Direction, Enigo, Key, Keyboard, Mouse, Settings};

fn map_button(name: &str) -> Option<Button> {
    match name {
        "left"=>Some(Button::Left),
        "right"=>Some(Button::Right),
        "middle"=>Some(Button::Middle),
        _=>None,
    }
}
pub fn valid_button(name:&str)->bool{map_button(name).is_some()}
pub fn valid_key(key:&str)->bool{map_key(key).is_some()}
pub fn canonical_key(key:&str)->String{if key=="Space"{" ".into()}else{key.to_owned()}}

fn map_key(key: &str) -> Option<Key> {
    match key {
        "Enter" => Some(Key::Return),
        "Backspace" => Some(Key::Backspace),
        "Tab" => Some(Key::Tab),
        "Escape" => Some(Key::Escape),
        " " | "Space" => Some(Key::Space),
        "Shift" => Some(Key::Shift),
        "Control" => Some(Key::Control),
        "Alt" => Some(Key::Alt),
        "Meta" => Some(Key::Meta),
        "ArrowUp" => Some(Key::UpArrow),
        "ArrowDown" => Some(Key::DownArrow),
        "ArrowLeft" => Some(Key::LeftArrow),
        "ArrowRight" => Some(Key::RightArrow),
        "Delete" => Some(Key::Delete),
        "Home" => Some(Key::Home),
        "End" => Some(Key::End),
        "PageUp" => Some(Key::PageUp),
        "PageDown" => Some(Key::PageDown),
        "CapsLock" => Some(Key::CapsLock),
        "F1" => Some(Key::F1),
        "F2" => Some(Key::F2),
        "F3" => Some(Key::F3),
        "F4" => Some(Key::F4),
        "F5" => Some(Key::F5),
        "F6" => Some(Key::F6),
        "F7" => Some(Key::F7),
        "F8" => Some(Key::F8),
        "F9" => Some(Key::F9),
        "F10" => Some(Key::F10),
        "F11" => Some(Key::F11),
        "F12" => Some(Key::F12),
        s if s.chars().count() == 1 => s.chars().next().map(Key::Unicode),
        _ => None,
    }
}

use crate::capture::LocalMonitor;
use crate::input_state::Releases;
use std::time::{Duration,Instant};

struct MonitorCache{monitors:Vec<LocalMonitor>,updated:Instant}
impl MonitorCache{
    fn new()->Self{Self{monitors:list_monitors(),updated:Instant::now()}}
    fn to_screen_xy(&mut self,nx:f64,ny:f64,monitor_idx:usize)->Option<(i32,i32)>{
        if !nx.is_finite()||!ny.is_finite(){return None}
        if self.updated.elapsed()>Duration::from_secs(2)||self.monitors.get(monitor_idx).is_none(){
            self.monitors=list_monitors();self.updated=Instant::now();
        }
        let m=self.monitors.get(monitor_idx)?;
        if m.width==0||m.height==0{return None}
        Some((m.x.saturating_add((nx.clamp(0.0,1.0)*m.width.saturating_sub(1) as f64).round() as i32),
              m.y.saturating_add((ny.clamp(0.0,1.0)*m.height.saturating_sub(1) as f64).round() as i32)))
    }
}
pub enum InputCommand{
    Move{nx:f64,ny:f64,monitor:usize},
    Button{nx:f64,ny:f64,monitor:usize,button:String,down:bool},
    Wheel{dx:i32,dy:i32},Key{key:String,down:bool},Combo(Vec<String>),Release(Releases),
}
pub struct InputWorker{sender:tokio::sync::mpsc::Sender<InputCommand>,thread:std::thread::JoinHandle<()>}
impl InputWorker{
    pub fn start()->Self{
        let(sender,mut receiver)=tokio::sync::mpsc::channel(64);
        // Keep one OS input context on its own thread. Enigo releases held keys on Drop;
        // recreating it per key would prematurely release modifiers and break drag/hold.
        let thread=std::thread::spawn(move||{
            let mut engine:Option<Enigo>=None;let mut monitors=MonitorCache::new();
            while let Some(command)=receiver.blocking_recv(){
                if engine.is_none(){engine=Enigo::new(&Settings::default()).ok();}
                let Some(e)=engine.as_mut()else{continue};
                match command{
                    InputCommand::Move{nx,ny,monitor}=>{if let Some((x,y))=monitors.to_screen_xy(nx,ny,monitor){let _=e.move_mouse(x,y,Coordinate::Abs);}},
                    InputCommand::Button{nx,ny,monitor,button,down}=>{
                        if let Some(b)=map_button(&button){
                            if let Some((x,y))=monitors.to_screen_xy(nx,ny,monitor){let _=e.move_mouse(x,y,Coordinate::Abs);}
                            else if down{continue}
                            let _=e.button(b,if down{Direction::Press}else{Direction::Release});
                        }
                    },
                    InputCommand::Wheel{dx,dy}=>{if dy!=0{let steps=(dy/40).clamp(-10,10);if steps!=0{let _=e.scroll(steps,Axis::Vertical);}}if dx!=0{let steps=(dx/40).clamp(-10,10);if steps!=0{let _=e.scroll(steps,Axis::Horizontal);}}},
                    InputCommand::Key{key,down}=>{if let Some(k)=map_key(&key){let _=e.key(k,if down{Direction::Press}else{Direction::Release});}},
                    InputCommand::Combo(keys)=>{let mapped:Vec<_>=keys.iter().filter_map(|k|map_key(k)).collect();for k in &mapped{let _=e.key(*k,Direction::Press);}for k in mapped.iter().rev(){let _=e.key(*k,Direction::Release);}},
                    InputCommand::Release(mut held)=>{
                        held.keys.sort_by_key(|k|matches!(k.as_str(),"Control"|"Shift"|"Alt"|"Meta"));
                        for key in held.keys{if let Some(k)=map_key(&key){let _=e.key(k,Direction::Release);}}
                        for button in held.buttons{if let Some(b)=map_button(&button){let _=e.button(b,Direction::Release);}}
                    }
                }
            }
            // Enigo Drop releases any remaining held key on normal context teardown.
        });
        Self{sender,thread}
    }
    pub async fn send(&self,command:InputCommand)->Result<(),()>{self.sender.send(command).await.map_err(|_|())}
    pub fn free_move(&self,command:InputCommand){let _=self.sender.try_send(command);}
    pub async fn shutdown(self){drop(self.sender);let _=tokio::task::spawn_blocking(move||self.thread.join()).await;}
}
