//! Server-approved capture targets and per-source encoded payload pacing.
//! These are not a guarantee of delivered FPS or total on-wire bandwidth.
use serde::{Deserialize,Serialize};
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(default)]
pub struct StreamPolicy{
    pub default_fps:u32,pub default_quality:u8,pub max_fps:u32,pub max_quality:u8,pub max_bitrate_mbps:u32,
}
impl Default for StreamPolicy{fn default()->Self{Self{default_fps:60,default_quality:82,max_fps:120,max_quality:96,max_bitrate_mbps:50}}}
impl StreamPolicy{
    pub fn normalized(mut self)->Self{
        self.max_fps=self.max_fps.clamp(10,120);self.max_quality=self.max_quality.clamp(35,96);
        self.default_fps=self.default_fps.clamp(10,self.max_fps);self.default_quality=self.default_quality.clamp(35,self.max_quality);
        self.max_bitrate_mbps=self.max_bitrate_mbps.clamp(1,500);self
    }
    pub fn request(self,fps:u64,quality:u64,scale:f64)->(u32,u8,u8){
        let p=self.normalized();
        (fps.clamp(10,p.max_fps as u64) as u32,quality.clamp(35,p.max_quality as u64) as u8,
         if scale.is_finite(){(scale*100.0).round().clamp(30.0,100.0) as u8}else{100})
    }
    /// A viewer can lower, but never raise, the administrator's encoded-payload budget.
    pub fn with_target_bitrate(mut self,requested:u64)->Self{
        self=self.normalized();self.max_bitrate_mbps=requested.clamp(1,self.max_bitrate_mbps as u64) as u32;self
    }
    pub fn bytes_per_second(self)->u64{self.normalized().max_bitrate_mbps as u64*125_000}
    pub fn target_frame_bytes(self,fps:u32)->u64{self.bytes_per_second()/fps.max(1) as u64}
    pub fn interval_ms(self,fps:u32,bytes:usize)->u64{
        ((1000+fps.max(1) as u64-1)/fps.max(1) as u64).max((bytes as u64*1000+self.bytes_per_second()-1)/self.bytes_per_second())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn bounds_defaults_and_untrusted_requests(){
        let p=StreamPolicy{max_fps:30,max_quality:70,default_fps:120,default_quality:99,max_bitrate_mbps:0}.normalized();
        assert_eq!((p.default_fps,p.default_quality,p.max_bitrate_mbps),(30,70,1));
        assert_eq!(p.request(u64::MAX,u64::MAX,0.01),(30,70,30));
        assert_eq!(p.request(0,0,f64::NAN),(10,35,100));
    }
    #[test]fn receiver_budget_is_clamped_to_admin_limit(){
        let p=StreamPolicy{max_bitrate_mbps:9,..Default::default()};
        assert_eq!(p.with_target_bitrate(0).max_bitrate_mbps,1);
        assert_eq!(p.with_target_bitrate(u64::MAX).max_bitrate_mbps,9);
        let slow=p.with_target_bitrate(2);
        assert_eq!(slow.target_frame_bytes(20),12_500);
        assert_eq!(slow.interval_ms(20,50_000),200);
    }
    #[test]fn payload_interval_never_faster_than_fps_or_budget(){
        let p=StreamPolicy{max_bitrate_mbps:2,..Default::default()};
        assert_eq!(p.bytes_per_second(),250_000);assert_eq!(p.interval_ms(60,250_000),1000);
        assert_eq!(p.interval_ms(60,100),17);
    }
}
