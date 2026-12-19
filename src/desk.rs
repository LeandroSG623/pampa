use crate::{art::{self,Frame,Color},media::*};
use std::time::{Instant,Duration};
use serde::{Serialize,Deserialize};
use crate::obs::{Studio,Look};
#[cfg(test)] use crate::obs::Engine;

#[derive(Clone,Serialize,Deserialize,PartialEq)]
pub enum Kind {
    Landscape(bool),Bars,Matte(Color),Title(String,String,Color),File(String),Device(String,bool),Display(String,bool),External(String)
}
impl Kind{
    pub fn mic(&self)->bool{matches!(self,Self::Device(_,false))}
    pub fn title(&self)->bool{matches!(self,Self::Title(..))}
    pub fn label(&self)->&'static str{match self {Self::External(id) if id=="browser_source"=>"Navegador",Self::External(_)=>"Fuente OBS",Self::Landscape(_)=>"Escena",Self::Bars=>"Patrón",Self::Matte(_)=>"Color",Self::Title(..)=>"Título",Self::File(_)=>"Archivo",Self::Device(_,v)=>if *v{"Cámara"}else{"Micrófono"},Self::Display(_,win)=>if *win{"Ventana"}else{"Pantalla"}}}
}
#[derive(Clone,Serialize,Deserialize)]
pub struct Source {
    #[serde(skip)]pub original:serde_json::Value,
    #[serde(skip)]pub card:serde_json::Value,
    pub name:String,pub kind:Kind,pub gain:f32,pub muted:bool,pub follow:bool,pub repeat:bool,#[serde(default)]pub look:Look}
impl Source{
    pub fn device(name:&str,key:&str,video:bool)->Self{
        let mut s=Self::new(name,Kind::Device(key.to_owned(),video));
        let id=if video{"dshow_input"}else{"wasapi_input_capture"};
        s.original=serde_json::json!({"id":id,"versioned_id":id,"settings":{}});
        s
    }
    pub fn new(name:&str,kind:Kind)->Self{let follow=!matches!(kind,Kind::Device(_,false));Self{original:Default::default(),card:Default::default(),name:name.chars().take(120).collect(),kind,gain:1.,muted:false,follow,repeat:false,look:Look::default()}}
}
#[derive(Serialize,Deserialize,Clone)]
pub struct Scene {#[serde(skip)]pub original:serde_json::Value,pub title:String,pub program:usize,pub overlays:[Option<usize>;4]}
#[derive(Serialize,Deserialize,Clone)]
pub struct Project{
    #[serde(skip)]pub collection:serde_json::Value,
    #[serde(default)]pub scenes:Vec<Scene>,
    pub sources:Vec<Source>,pub preview:usize,pub program:usize,pub overlays:[Option<usize>;4],
    pub master:f32,pub muted:bool,pub duration:[u32;4],pub effects:[u8;4],pub quick:u32,
}
impl Project{
    pub fn demo()->Self{
        Self{collection:Default::default(),scenes:vec![],sources:vec![
        Source::new("Lago del Sur",Kind::Landscape(false)),
        Source::new("Bahía azul",Kind::Landscape(true)),
        Source::new("Barras de color",Kind::Bars),
        Source::new("Zócalo principal",Kind::Title("Lago del Sur".into(),"Patagonia argentina".into(),[107,222,227]))],
        preview:1,program:0,overlays:[Some(3),None,None,None],master:1.,muted:false,duration:[750,650,500,550],effects:[0,2,3,1],quick:QUICK_MS}
    }
    pub fn blank()->Self{Self{sources:vec![Source::new("Negro",Kind::Matte([0;3]))],preview:0,program:0,overlays:[None;4],..Self::demo()}}
    pub fn validate(&self)->bool{
        let n=self.sources.len();
        (1..=64).contains(&n)&&self.preview<n&&self.program<n&&self.overlays.iter().flatten().all(|i|*i<n)&&self.effects.iter().all(|i|*i<4)&&self.duration.iter().chain([&self.quick]).all(|v|(50..=20000).contains(v))&&self.sources.iter().all(|s|s.name.chars().count()<=200&&s.gain.is_finite()&&(0.0..=2.).contains(&s.gain)&&match &s.kind{Kind::File(p)=>std::path::Path::new(p).is_file(),Kind::Title(a,b,..)=>a.len()+b.len()<1000,_=>true})&&(0.0..=2.).contains(&self.master)
    }
}
#[derive(Clone)]
pub struct Feed{
    pub id:u64,pub frame:Frame,pub player:Option<Player>,pub meters:[f32;2],
    pub failed:bool,pub suspended:bool,pub visible:bool,pub revision:u64,pub retry:u64,pub audio:bool,pub warning:String,
}
impl Feed{
    pub fn open(k:&Kind)->Result<Self,String>{
        use std::sync::atomic::{AtomicU64,Ordering};
        static NEXT:AtomicU64=AtomicU64::new(1);
        let mut player=None;
        let frame=match k{
            Kind::Landscape(d)=>art::scene(*d),Kind::Bars=>art::bars(),Kind::Matte(c)=>art::solid(*c),
            Kind::Title(a,b,c)=>art::title(a,b,*c),
            Kind::Device(..)=>{player=Some(Player::new(true));art::black()},
            Kind::File(path)=>{
                let ext=std::path::Path::new(path).extension().unwrap_or_default().to_string_lossy().to_lowercase();
                if !matches!(ext.as_str(),"jpg"|"jpeg"|"png"|"bmp"){player=Some(Player::new(false));}
                art::black()
            }
            _=>art::black(),
        };
        let audio=player.is_some()&&!matches!(k,Kind::Device(_,true));
        Ok(Self{id:NEXT.fetch_add(1,Ordering::Relaxed),frame,player,meters:[0.;2],failed:false,suspended:false,
                visible:!k.mic(),revision:0,retry:0,audio,warning:String::new()})
    }
    pub fn offline(&mut self,why:&str){
        if !self.failed{self.frame=art::black();}
        self.failed=true;self.warning=why.into();self.meters=[0.;2];
    }
}
pub const QUICK_MS:u32=600;
pub const BLACK_MS:u64=800;
#[derive(Clone)]
struct Clock { start:Instant, duration:Duration }
impl Clock{
    fn fraction(&self,now:Instant)->f32{
        let elapsed=now.saturating_duration_since(self.start);
        if elapsed>=self.duration{1.0}else{elapsed.div_duration_f64(self.duration) as f32}
    }
}
#[derive(Clone)]
pub struct Transition{pub effect:u8,pub fraction:f32,clock:Option<Clock>}
impl Transition{
    pub fn same_take(&self,other:&Self)->bool{
        matches!((&self.clock,&other.clock),(Some(a),Some(b)) if a.start==b.start)
    }
    pub fn duration(&self)->Option<u32>{self.clock.as_ref().map(|c|c.duration.as_millis() as u32)}
    fn timed(effect:u8,ms:u32)->Self{
        Self{effect,fraction:0.,clock:Some(Clock{start:Instant::now(),duration:Duration::from_millis(ms.into())})}
    }
    fn advance(&mut self,now:Instant)->bool{
        let Some(clock)=&self.clock else{return false};
        self.fraction=clock.fraction(now);
        now.saturating_duration_since(clock.start)>=clock.duration
    }
}
pub struct Desk {
    pub studio:Option<Studio>,
    #[cfg(test)]pub engine:Option<Engine>,
    pub p:Project,pub feeds:Vec<Feed>,pub output:Frame,pub trans:Option<Transition>,
    pub black:bool,pub darkness:f32,pub meters:[f32;2],pub monitor:bool,
    pub notice:String,
    pub ticks:usize,dirty:bool,next:Instant,fade:Option<(Clock,f32)>
}
impl Desk {
    pub fn new(p:Project)->Result<Self,String>{
        if !p.validate(){return Err("Proyecto no válido o con archivos que faltan.".into())}
        let feeds=p.sources.iter().map(|s|Feed::open(&s.kind)).collect::<Result<Vec<_>,_>>()?;
        let mut desk=Self{studio:None,#[cfg(test)]engine:None,p,feeds,output:art::black(),trans:None,black:false,darkness:0.,meters:[0.;2],monitor:false,notice:String::new(),ticks:0,dirty:true,next:Instant::now(),fade:None};
        desk.start(desk.p.program);Ok(desk)
    }
    pub fn add(&mut self,s:Source)->Result<(),String>{
        if self.feeds.len()>=64{return Err("Se alcanzó el límite de 64 entradas.".into())}
        if matches!(s.kind,Kind::Device(..)|Kind::Display(..)) && self.p.sources.iter().any(|v|v.kind==s.kind){
            return Err("Esa fuente ya está en la mesa.".into())
        }
        let feed=Feed::open(&s.kind)?;
        let select=!s.kind.mic();
        self.feeds.push(feed);self.p.sources.push(s);if select{self.select(self.feeds.len()-1);}Ok(())
    }
    pub fn update_source(&mut self,i:usize,s:Source)->Result<(),String>{
        let old=&self.p.sources[i];
        if old.kind!=s.kind {
            if matches!(s.kind,Kind::Device(..)) && self.p.sources.iter().enumerate().any(|(n,other)|n!=i&&other.kind==s.kind){
                return Err("Ese dispositivo ya tiene una entrada en la mesa.".into())
            }
            self.feeds[i]=Feed::open(&s.kind)?;
        }else if !matches!(s.kind,Kind::Device(..)) || old.original["settings"]!=s.original["settings"]
            || old.original["filters"]!=s.original["filters"] || old.look!=s.look {
            self.feeds[i].revision+=1;
            self.feeds[i].failed=false;
        }
        self.p.sources[i]=s;self.dirty=true;Ok(())
    }
    pub fn remove(&mut self,i:usize){
        if self.feeds.len()==1{return}
        self.trans=None;self.p.sources.remove(i);self.feeds.remove(i);
        let adjust=|k:usize|if k==i{0}else{k-usize::from(k>i)};
        self.p.preview=adjust(self.p.preview);self.p.program=adjust(self.p.program);
        for slot in &mut self.p.overlays{*slot=slot.filter(|&v|v!=i).map(adjust);}
        self.p.scenes.retain(|s|s.program!=i);
        for scene in &mut self.p.scenes{
            scene.program=adjust(scene.program);
            for slot in &mut scene.overlays{*slot=slot.filter(|&v|v!=i).map(adjust);}
        }
        self.dirty=true;self.start(self.p.program)
    }
    pub fn select(&mut self,i:usize){if self.trans.is_none()&&i<self.feeds.len()&&!self.p.sources[i].kind.mic(){self.p.preview=i;}}
    pub fn busy(&self)->bool{self.studio.as_ref().is_some_and(Studio::busy)}
    pub fn remember(&mut self,name:String){
        self.p.scenes.push(Scene{original:Default::default(),title:name,program:self.p.program,overlays:self.p.overlays});
    }
    pub fn recall(&mut self,id:usize){
        let Some(sc)=self.p.scenes.get(id).cloned() else{return};
        if sc.program>=self.feeds.len()||sc.overlays.iter().flatten().any(|&i|i>=self.feeds.len()){return}
        self.trans=None;
        self.p.overlays=sc.overlays;
        self.p.preview=sc.program;self.cut();
        for i in sc.overlays.into_iter().flatten(){self.start(i);}
    }
    fn start(&mut self,i:usize){if let Some(v)=self.feeds[i].player.as_mut(){v.run(true);}}
    pub fn overlay(&mut self,i:usize,slot:usize){
        if self.p.overlays[slot]==Some(i){self.p.overlays[slot]=None;}
        else{for a in &mut self.p.overlays{if *a==Some(i){*a=None;}}self.p.overlays[slot]=Some(i);self.start(i);}
        self.dirty=true;
    }
    pub fn cut(&mut self){
        if self.black{return}
        self.trans=None;std::mem::swap(&mut self.p.preview,&mut self.p.program);
        let i=self.p.preview;
        if i!=self.p.program && !self.p.overlays.contains(&Some(i)) && let Some(v)=&mut self.feeds[i].player && !v.live {v.run(false);}
        self.start(self.p.program);self.dirty=true;
    }
    pub fn begin(&mut self,effect:u8,ms:u32){
        if self.trans.is_some()||self.black{return}
        self.start(self.p.preview);
        if self.p.program==self.p.preview{return}
        self.trans=Some(Transition::timed(effect,ms));
    }
    pub fn manual(&mut self,t:f32){
        if self.black||self.p.preview==self.p.program{return}
        if t<=0. {self.trans=None;self.dirty=true;}else if t>=1. {self.cut();}
        else{if self.trans.is_none(){self.start(self.p.preview);}
            self.trans=Some(Transition{effect:self.p.effects[0],fraction:t,clock:None});self.dirty=true;}
    }
    pub fn toggle_black(&mut self){
        self.toggle_black_at(Instant::now());
    }
    fn toggle_black_at(&mut self,now:Instant){
        if self.trans.is_some(){self.trans=None;}
        self.advance_fade(now);
        self.black=!self.black;
        self.fade=Some((Clock{start:now,duration:Duration::from_millis(BLACK_MS)},self.darkness));
    }
    fn advance_fade(&mut self,now:Instant){
        if let Some((clock,from))=&self.fade{
            let t=clock.fraction(now);
            let goal=if self.black{1.0}else{0.0};
            self.darkness=from+(goal-from)*t;
            if t>=1.0 {self.darkness=goal;self.fade=None;}
            self.dirty=true;
        }
    }
    pub fn options(&self)->crate::studio::Settings{
        #[cfg(test)]if let Some(e)=&self.engine{return e.settings()}
        self.studio.as_ref().map(Studio::settings).unwrap_or_default()
    }
    pub fn pump(&mut self){
        if let Some(mut studio)=self.studio.take(){studio.poll(self);self.studio=Some(studio);}
        let now=Instant::now();
        let period=self.options().interval();
        if self.next+period*3<now{self.next=now;}
        while now>=self.next {
            let at=self.next;
            self.next+=period;self.tick(at)
        }
        
    }
    fn tick(&mut self,now:Instant){
        self.advance_fade(now);
        if let Some(mut studio)=self.studio.take(){studio.draw(self);self.studio=Some(studio);return}
        #[cfg(test)]
        if let Some(engine)=&mut self.engine {
            let result=engine.drive(&mut self.p,&mut self.feeds,self.trans.as_ref(),self.black,self.monitor,&mut self.meters);
            if let Some(image)=&engine.rendered{self.output=image.clone();}
            if let Some(error)=engine.error(){self.notice=error;}
            match result {
                Ok(progress)=>{
                    if let Some(t)=self.trans.as_mut() && t.clock.is_some(){
                        t.fraction=progress;
                        if progress>=1. {self.cut();}
                    }
                }
                Err(e)=>{self.notice=e;self.trans=None;}
            }
            return
        }
        if let Some(t)=&mut self.trans && t.advance(now){self.cut();}
        self.ticks+=1;
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]
    fn published_settings_match_the_desk() {
        let sheet: serde_json::Value = serde_json::from_str(include_str!("../mechanics.json")).unwrap();
        assert_eq!(sheet["version"], 1);
        let mut values = std::collections::HashMap::new();
        for row in sheet["values"].as_array().unwrap() {
            let name = row["name"].as_str().unwrap();
            assert!(!row["group"].as_str().unwrap().is_empty());
            assert!(!row["source"].as_str().unwrap().is_empty());
            assert!(values.insert(name, &row["value"]).is_none(), "{name}");
        }
        let p = Project::demo();
        for (name, actual) in [
            ("Ancho de salida", crate::studio::Settings::default().width as usize),
            ("Alto de salida", crate::studio::Settings::default().height as usize),
            ("Cuadros por segundo", FPS),
            ("Frecuencia de muestreo", SAMPLE_RATE),
            ("Canales de audio", SAMPLES / AUDIO_FRAMES),
            ("Muestras por canal y cuadro", AUDIO_FRAMES),
            ("Capas disponibles", p.overlays.len()),
        ] {
            assert_eq!(values[name].as_u64(), Some(actual as u64), "{name}");
        }
        assert_eq!(values["Máster silenciado al inicio"].as_bool(), Some(p.muted));
        assert_eq!(values["Volumen inicial del máster"].as_f64(), Some(p.master as f64 * 100.));
        for (name, color) in [("Color de previa", crate::PREVIEW), ("Color de programa", crate::PROGRAM)] {
            let rgb = format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
            assert_eq!(values[name].as_str(), Some(rgb.as_str()));
        }

        // Drive the actual transition clock with deliberately uneven sample times.
        let effects = p.effects.into_iter().zip(p.duration)
            .map(|(id, ms)| (crate::EFFECTS[id as usize], id, ms));
        for (name, id, ms) in effects.chain([("Pase rápido", 0, p.quick)]) {
            let duration = Duration::from_millis(values[name].as_u64().unwrap());
            let mut transition = Transition::timed(id, ms);
            let start = transition.clock.as_ref().unwrap().start;
            for elapsed in [Duration::ZERO, duration / 4, duration * 3 / 4, duration] {
                assert_eq!(transition.advance(start + elapsed), elapsed == duration, "{name}");
                assert!((transition.fraction - elapsed.div_duration_f32(duration)).abs() < 1e-6, "{name}");
            }
        }
        let mut desk = Desk::new(p).unwrap();
        let fade = Duration::from_millis(values["A negro"].as_u64().unwrap());
        let now = Instant::now();
        for (start, end) in [(now, 1.0), (now + fade, 0.0)] {
            desk.toggle_black_at(start);
            desk.advance_fade(start + fade / 2);
            assert_eq!(desk.darkness, 0.5);
            desk.advance_fade(start + fade);
            assert_eq!(desk.darkness, end);
        }
    }
    #[test]fn timing_and_audio(){
        let mut tr=Transition::timed(0,QUICK_MS);
        let start=tr.clock.as_ref().unwrap().start;
        for ms in [0,17,75,300,599,599]{
            assert!(!tr.advance(start+Duration::from_millis(ms)));
            assert!((tr.fraction-ms as f32/600.).abs()<0.00001);
        }
        assert!(tr.advance(start+Duration::from_millis(600)));
        assert_eq!(tr.fraction,1.);
        assert_eq!(FPS,30);assert_eq!(AUDIO_FRAMES*FPS,48000);
        let mut d=Desk::new(Project::demo()).unwrap();
        let now=Instant::now();
        d.tick(now);assert_eq!(d.meters,[0.;2]);
        d.toggle_black_at(now);d.tick(now+Duration::from_millis(400));assert_eq!(d.darkness,0.5);
        d.tick(now+Duration::from_millis(800));assert_eq!(d.darkness,1.);
        d.toggle_black_at(now+Duration::from_millis(800));d.tick(now+Duration::from_millis(1600));assert_eq!(d.darkness,0.);
        d.begin(2,1000);let then=d.trans.as_ref().unwrap().clock.as_ref().unwrap().start;
        d.tick(then+Duration::from_millis(999));assert_eq!(d.p.program,0);
        d.tick(then+Duration::from_millis(1140));assert_eq!(d.p.program,1);
        d.p.muted=true;d.meters=[0.;2];d.tick(then+Duration::from_secs(2));assert_eq!(d.meters,[0.;2]);
    }
    #[test]fn first_device_settings_survive_save(){
        let mut s=Source::device("Webcam","usb",true);
        s.original["settings"]=serde_json::json!({"res_type":1,"resolution":"640x480","video_format":0});
        let node=crate::collection::source(&s,&s.name,std::path::Path::new("target"),crate::studio::Settings::default()).unwrap();
        assert_eq!(node["settings"]["video_device_id"],"usb");
        assert_eq!(node["settings"]["resolution"],"640x480");
        assert_eq!(node["settings"]["res_type"],1);
    }
    #[test]fn device_edits_are_transactional(){
        let mut d=Desk::new(Project::blank()).unwrap();
        let mut s=Source::new("Webcam",Kind::Device("usb".into(),true));
        s.original=serde_json::json!({"settings":{"resolution":"640x480"}});
        d.add(s.clone()).unwrap();
        let id=d.feeds[1].id;
        s.name="Frente".into();s.muted=true;s.gain=0.4;
        d.update_source(1,s.clone()).unwrap();
        assert_eq!((d.feeds[1].id,d.feeds[1].revision),(id,0));
        s.original["settings"]["resolution"]=serde_json::json!("1280x720");
        d.update_source(1,s.clone()).unwrap();
        d.update_source(1,s.clone()).unwrap();
        assert_eq!((d.feeds[1].id,d.feeds[1].revision),(id,1));
        s.kind=Kind::Device("otra".into(),true);
        d.update_source(1,s).unwrap();
        assert_ne!(d.feeds[1].id,id);
    }
    #[test]fn switching(){
        let mut d=Desk::new(Project::blank()).unwrap();
        d.add(Source::new("A",Kind::Matte([255,80,0]))).unwrap();d.manual(0.5);assert_eq!(d.trans.as_ref().unwrap().fraction,0.5);
        d.manual(1.);assert_eq!(d.p.program,1);assert_eq!(d.p.preview,0);
        d.overlay(0,0);assert_eq!(d.p.overlays[0],Some(0));
        d.overlay(0,0);assert_eq!(d.p.overlays[0],None);
        d.remove(0);assert_eq!(d.p.program,0);assert!(d.p.validate());
    }
    #[test]fn persistence(){let p=Project::demo();let r:Project=serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();assert!(r.validate());assert_eq!(r.overlays[0],Some(3));assert_eq!(r.quick,600);}
    #[test]fn scene_recall_and_reindex(){
        let mut d=Desk::new(Project::demo()).unwrap();
        d.remember("Base".into());d.cut();d.overlay(3,0);d.remember("Bahía".into());
        d.recall(0);assert_eq!(d.p.program,0);assert_eq!(d.p.overlays[0],Some(3));
        d.remove(2);d.recall(0);assert_eq!(d.p.overlays[0],Some(2));
        d.remove(0);assert_eq!(d.p.scenes.len(),1);assert_eq!(d.p.scenes[0].program,0);
    }
}
