//! Reliable ordered messages are bounded by count and bytes. Video has a single
//! replaceable latest-frame slot; slow receivers do not accumulate stale frames.
use std::sync::Arc;
use tokio::sync::{mpsc, watch, OwnedSemaphorePermit, Semaphore};

const RELIABLE_COUNT:usize=96;
const RELIABLE_BYTES:usize=40*1024*1024;

pub struct Reliable<T>{pub message:T,_budget:OwnedSemaphorePermit}
pub enum Delivery<T,F>{Reliable(Reliable<T>),Frame(F)}
pub struct QueueSender<T,F>{
    reliable:mpsc::Sender<Reliable<T>>,latest:watch::Sender<Option<F>>,
    closed:watch::Sender<bool>,budget:Arc<Semaphore>,
}
impl<T,F> Clone for QueueSender<T,F>{
    fn clone(&self)->Self{Self{reliable:self.reliable.clone(),latest:self.latest.clone(),closed:self.closed.clone(),budget:self.budget.clone()}}
}
pub struct QueueReceiver<T,F>{reliable:mpsc::Receiver<Reliable<T>>,latest:watch::Receiver<Option<F>>,closed:watch::Receiver<bool>}
pub fn queue<T,F:Clone>()->(QueueSender<T,F>,QueueReceiver<T,F>){
    let(tx,rx)=mpsc::channel(RELIABLE_COUNT);
    let(frame_tx,frame_rx)=watch::channel(None);
    let(close_tx,close_rx)=watch::channel(false);
    (QueueSender{reliable:tx,latest:frame_tx,closed:close_tx,budget:Arc::new(Semaphore::new(RELIABLE_BYTES))},
     QueueReceiver{reliable:rx,latest:frame_rx,closed:close_rx})
}
impl<T,F:Clone> QueueSender<T,F>{
    /// Fail closed instead of discarding ordered keyboard, mouse, protocol, or file messages.
    pub fn send(&self,message:T,bytes:usize)->Result<(),()>{
        if *self.closed.borrow(){return Err(())}
        if bytes>RELIABLE_BYTES{self.close();return Err(())}
        let Ok(permit)=self.budget.clone().try_acquire_many_owned(bytes.max(64) as u32)else{self.close();return Err(())};
        if self.reliable.try_send(Reliable{message,_budget:permit}).is_err(){self.close();return Err(())}
        Ok(())
    }
    pub fn frame(&self,frame:F)->Result<(),()>{
        if *self.closed.borrow()||self.latest.is_closed(){return Err(())}
        self.latest.send_replace(Some(frame));Ok(())
    }
    pub fn close(&self){self.closed.send_replace(true);}
}
impl<T,F:Clone> QueueReceiver<T,F>{
    pub async fn recv(&mut self)->Option<Delivery<T,F>>{
        loop{
            if *self.closed.borrow(){return None}
            tokio::select!{biased;
                _=self.closed.changed()=>return None,
                msg=self.reliable.recv()=>return msg.map(Delivery::Reliable),
                changed=self.latest.changed()=>{
                    if changed.is_err(){return None}
                    if let Some(frame)=self.latest.borrow_and_update().clone(){return Some(Delivery::Frame(frame))}
                }
            }
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[tokio::test]async fn reliable_order_then_only_newest_frame(){
        let(tx,mut rx)=queue::<u32,u32>();
        tx.frame(1).unwrap();tx.send(10,100).unwrap();tx.frame(2).unwrap();tx.send(11,100).unwrap();tx.frame(3).unwrap();
        assert!(matches!(rx.recv().await,Some(Delivery::Reliable(v)) if v.message==10));
        assert!(matches!(rx.recv().await,Some(Delivery::Reliable(v)) if v.message==11));
        assert!(matches!(rx.recv().await,Some(Delivery::Frame(3))));
    }
    #[tokio::test]async fn overflow_closes_instead_of_losing_ordered_input(){
        let(tx,mut rx)=queue::<u32,u32>();
        tx.send(1,RELIABLE_BYTES).unwrap();
        assert!(tx.send(2,64).is_err());assert!(tx.frame(3).is_err());assert!(rx.recv().await.is_none());
        let(tx,mut rx)=queue::<u32,u32>();
        for i in 0..RELIABLE_COUNT{tx.send(i as u32,64).unwrap();}
        assert!(tx.send(100,64).is_err());assert!(rx.recv().await.is_none());
    }
}
