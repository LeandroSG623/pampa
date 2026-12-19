//! Timing and transport controls. Playback, devices, monitoring and encoding belong to OBS.

#[cfg(test)]use std::time::Duration;

pub const FPS:usize = 30;
pub const SAMPLE_RATE:usize = 48_000;
#[cfg(test)]pub const AUDIO_FRAMES:usize = SAMPLE_RATE/FPS;
#[cfg(test)]pub const SAMPLES:usize = AUDIO_FRAMES*2;
#[cfg(test)]pub const FRAME_TIME:Duration = Duration::from_nanos(1_000_000_000/FPS as u64);

#[derive(Clone)]
pub struct Player {
    pub live:bool,
    pub play:bool,
    pub pos:f64,
    pub duration:f64,
    pub seek_to:Option<f64>,
    pub changed:bool,
    pub ended:bool,
    pub error:bool,

}
impl Player{
    pub fn new(live:bool)->Self{
        Self{live,play:live,pos:0.,duration:0.,seek_to:None,changed:true,ended:false,error:false}
    }
    pub fn seek(&mut self,seconds:f64){
        self.seek_to=Some(seconds.clamp(0.,self.duration));
        self.ended=false;
    }
    pub fn run(&mut self,play:bool){
        if play&&self.ended{self.seek(0.);}
        self.play=play;
        self.changed=true;
    }
}
