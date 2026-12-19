//! UI endpoint and native owner. No raw OBS handle can reach an egui window.
//! Only one frame may be in flight, so a slow driver never builds up a queue.
use super::*;
use crate::desk::{Desk,Feed,Project,Transition,Kind};
use std::sync::mpsc::{self,Sender,Receiver as Inbox};

struct Info{
    settings:Settings,version:String,plugins:Vec<String>,modules:Vec<Plugin>,
    effects:[&'static str;4],queries:properties::Queries,monitor:bool,
}
#[derive(Default)]
struct Metrics{
    fps:f64,dropped:usize,paused:bool,rec:Option<f64>,stream:bool,virtual_cam:bool,
}
struct Request{
    generation:u64,p:Project,feeds:Vec<Feed>,trans:Option<Transition>,
    black:bool,monitor:bool,meters:[f32;2],
}
struct Completed{
    request:Box<Request>,preview:Option<Frame>,program:Option<Frame>,progress:Result<f32,String>,
}
enum Destination{File(PathBuf),Stream(String,String),Virtual}
enum Command{
    Draw(Box<Request>),Reset,Offline,Start(Destination,i32,i32),Stop(usize),Pause,Close,
    #[cfg(test)] Devices(Sender<Vec<crate::practice::Device>>),
}
struct Reply{
    frame:Option<Completed>,message:Option<String>,metrics:Metrics,output_changed:bool,
}
pub struct Studio{
    commands:Sender<Command>,updates:Inbox<Reply>,thread:Option<thread::JoinHandle<()>>,
    info:Info,pub(super) queries:properties::Queries,in_flight:bool,generation:u64,
    pub preview:Option<Frame>,metrics:Metrics,pub bitrate:i32,pub quality:i32,
    pub output_pending:bool,unavailable:bool,
}

fn run(settings:Settings,ready:Sender<Result<Info,String>>,commands:Inbox<Command>,results:Sender<Reply>){
    let _com=DeviceThread::enter();
    let mut engine=match Engine::with_settings(settings){
        Ok(e)=>e,Err(e)=>{let _=ready.send(Err(e));return}
    };
    let worker=properties::Worker::start(engine.core.api.clone());
    let info=Info{
        settings,version:engine.version().into(),plugins:engine.plugins().to_vec(),modules:engine.modules().to_vec(),
        effects:std::array::from_fn(|i|engine.effect_name(i as u8)),queries:worker.client.clone(),monitor:engine.monitor(true)
    };
    engine.picker=Some(worker);
    if ready.send(Ok(info)).is_err(){return}
    while let Ok(command)=commands.recv(){
        let mut message=None;
        let mut frame=None;
        let mut output_changed=false;
        match command{
            Command::Close=>break,
            Command::Reset=>{engine.reset_live();continue}
            Command::Offline=>{engine.offline_practice();continue}
            Command::Draw(mut req)=>{
                let progress=engine.drive(&mut req.p,&mut req.feeds,req.trans.as_ref(),req.black,req.monitor,&mut req.meters);
                frame=Some(Completed{request:req,preview:engine.preview.clone(),program:engine.rendered.clone(),progress});
            }
            Command::Start(target,quality,bitrate)=>{
                output_changed=true;
                engine.quality=quality;engine.bitrate=bitrate;
                let (mode,label)=match &target{
                    Destination::File(path)=>(Mode::File(path),"Grabación iniciada."),
                    Destination::Stream(server,key)=>(Mode::Stream(server,key),"Transmisión iniciada."),
                    Destination::Virtual=>(Mode::Virtual,"Cámara virtual iniciada.")
                };
                message=Some(match engine.start(mode){Ok(())=>label.into(),Err(e)=>e});
            }
            Command::Pause=>{
                output_changed=true;
                if !engine.pause(){message=Some("No se pudo cambiar la pausa de la grabación.".into());}
            }
            Command::Stop(id)=>{
                output_changed=true;
                message=Some(if engine.stop(id){
                    match id{0=>"Grabación guardada.",1=>"Transmisión detenida.",_=>"Cámara virtual detenida."}
                }else{"No se pudo finalizar la salida."}.into());
            }
            #[cfg(test)]Command::Devices(reply)=>{let _=reply.send(engine.devices());continue}
        }
        if let Some(error)=engine.error(){message=Some(error);}
        let metrics=Metrics{fps:engine.fps(),dropped:engine.dropped(),paused:engine.paused(),
            rec:engine.rec.as_ref().map(Output::elapsed),stream:engine.stream.is_some(),virtual_cam:engine.virtual_cam.is_some()};
        if results.send(Reply{frame,metrics,message,output_changed}).is_err(){break}
    }
}
impl Studio{
    pub fn open()->Result<Self,String>{Self::with_settings(Settings::initialize()?)}
    pub fn with_settings(settings:Settings)->Result<Self,String>{
        let (tx,rx)=mpsc::channel();let (out,updates)=mpsc::channel();let (ready,init)=mpsc::channel();
        let handle=thread::Builder::new().name("pampa-motor".into()).spawn(move||run(settings,ready,rx,out)).map_err(|e|e.to_string())?;
        let info=init.recv().map_err(|_|"Se interrumpió el inicio del motor.")??;
        Ok(Self{commands:tx,updates,thread:Some(handle),queries:info.queries.clone(),info,in_flight:false,generation:0,
            preview:None,metrics:Metrics::default(),bitrate:4500,quality:20,output_pending:false,unavailable:false})
    }
    pub fn settings(&self)->Settings{self.info.settings}
    pub fn version(&self)->&str{&self.info.version}
    pub fn modules(&self)->&[Plugin]{&self.info.modules}
    pub fn plugins(&self)->&[String]{&self.info.plugins}
    pub fn effect_name(&self,id:u8)->&'static str{self.info.effects[id as usize]}
    pub fn monitor(&self,on:bool)->bool{!on||self.info.monitor}
    pub fn fps(&self)->f64{self.metrics.fps}
    pub fn paused(&self)->bool{self.metrics.paused}
    pub fn dropped(&self)->usize{self.metrics.dropped}
    pub fn recording(&self)->Option<f64>{self.metrics.rec}
    pub fn streaming(&self)->bool{self.metrics.stream}
    pub fn virtual_active(&self)->bool{self.metrics.virtual_cam}
    pub fn busy(&self)->bool{self.output_pending||self.recording().is_some()||self.streaming()||self.virtual_active()}
    pub fn choices(&self,window:bool)->Inbox<Vec<(String,String)>>{self.queries.capture(window)}
    #[cfg(test)]pub fn devices(&self)->Vec<crate::practice::Device>{
        let (tx,rx)=mpsc::channel();self.commands.send(Command::Devices(tx)).unwrap();
        rx.recv_timeout(Duration::from_secs(30)).unwrap()
    }
    fn output(&mut self,command:Command)->Result<(),String>{
        if self.output_pending{return Err("Esperá a que termine el cambio de salida.".into())}
        self.commands.send(command).map_err(|_|"Motor desconectado.")?;
        self.output_pending=true;Ok(())
    }
    pub fn start(&mut self,mode:Mode<'_>)->Result<(),String>{
        let target=match mode{
            Mode::Virtual=>Destination::Virtual,Mode::File(p)=>Destination::File(p.into()),
            Mode::Stream(s,k)=>Destination::Stream(s.into(),k.into()),
        };
        self.output(Command::Start(target,self.quality,self.bitrate))
    }
    pub fn stop(&mut self,id:usize)->bool{self.output(Command::Stop(id)).is_ok()}
    pub fn pause(&mut self)->bool{self.output(Command::Pause).is_ok()}
    pub fn reset_live(&mut self){
        self.generation+=1;self.preview=None;
        let _=self.commands.send(Command::Reset);
    }
    pub fn offline_practice(&self){let _=self.commands.send(Command::Offline);}
    pub fn draw(&mut self,d:&mut Desk){
        if self.in_flight||self.unavailable{return}
        let request=Request{generation:self.generation,p:d.p.clone(),feeds:d.feeds.clone(),trans:d.trans.clone(),
            black:d.black,monitor:d.monitor,meters:d.meters};
        if self.commands.send(Command::Draw(Box::new(request))).is_ok(){
            self.in_flight=true;
            for f in &mut d.feeds{if let Some(player)=&mut f.player{player.changed=false;player.seek_to=None;}}
        }
    }
    pub fn poll(&mut self,d:&mut Desk){
        loop{
            let reply=match self.updates.try_recv(){
                Ok(r)=>r,
                Err(mpsc::TryRecvError::Empty)=>return,
                Err(mpsc::TryRecvError::Disconnected)=>{
                    if !self.unavailable{d.notice="Se desconectó el motor. Volvé a iniciar PAMPA.".into();}
                    self.unavailable=true;self.output_pending=false;return
                }
            };
            if let Some(message)=reply.message{d.notice=message;}
            if reply.output_changed{self.output_pending=false;}
            self.metrics=reply.metrics;
            let Some(frame)=reply.frame else{continue};
            self.in_flight=false;
            let req=frame.request;
            if req.generation!=self.generation{continue}
            self.preview=frame.preview;
            if let Some(image)=frame.program{d.output=image;}
            d.meters=req.meters;
            // Keep any edits made while the native thread was rendering.
            for (i,(mut feed,src)) in req.feeds.into_iter().zip(req.p.sources).enumerate(){
                let Some(current)=d.feeds.get_mut(i) else{continue};
                if (feed.id,feed.revision,feed.suspended)!=(current.id,current.revision,current.suspended){continue}
                if current.player.as_ref().is_some_and(|p|p.changed||p.seek_to.is_some()){
                    feed.player=current.player.take();
                }
                *current=feed;
                let dst=&mut d.p.sources[i];
                if matches!(dst.kind,Kind::Device(..)){dst.kind=src.kind;}
                if dst.original["uuid"].is_null()||dst.original["uuid"]==src.original["uuid"]{dst.original=src.original;}
            }
            if let Err(err)=&frame.progress{d.notice=err.clone();}
            if let (Some(t),Some(sent))=(&mut d.trans,req.trans) && t.same_take(&sent){
                match frame.progress{
                    Ok(progress)=>{t.fraction=progress;if progress>=1.{d.cut();}}
                    Err(_)=>d.trans=None,
                }
            }
        }
    }
}
impl Drop for Studio{
    fn drop(&mut self){
        let _=self.commands.send(Command::Close);
        if let Some(handle)=self.thread.take(){let _=handle.join();}
    }
}
