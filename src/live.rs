//! Live OBS routing. The UI receives frames from OBS views and never sends
//! monitor pixels back to the program bus. Each card owns one shared source.
use super::*;
use crate::desk::{Feed,Project,Source,Kind,Transition,BLACK_MS};
use std::collections::HashMap;
use serde_json::Value;


struct View{raw:P,tap:P,rx:Arc<Receiver>}
impl View{
    unsafe fn open(a:&Api,name:&str,src:P,size:(usize,usize))->Result<Self,String>{
        let mut v:Video=std::mem::zeroed();
        if !(a.obs_get_video_info)(&mut v){return Err("OBS no tiene video.".into());}
        v.width=size.0 as u32; v.height=size.1 as u32;v.bw=v.width;v.bh=v.height;
        // Let the OBS graphics thread scale the UI views directly to BGRA.
        v.format=8;v.gpu=false;
        let raw=(a.obs_view_create)();
        if raw.is_null(){return Err("No se pudo crear la vista.".into());}
        (a.obs_view_set_source)(raw,0,src);
        let video=(a.obs_view_add2)(raw,&mut v);
        let rx:Arc<Receiver>=Receiver::sized(size.0,size.1).into();
        let mut view=Self{raw,tap:nil(),rx};
        if !video.is_null(){
            NEW_TAP.with(|slot|slot.replace(Some(ViewTap{output:nil(),receiver:view.rx.clone(),
                begin:a.obs_output_begin_data_capture,end:a.obs_output_end_data_capture})));
            view.tap=(a.obs_output_create)(c"pampa_preview".as_ptr(),string(name).as_ptr(),nil(),nil());
            NEW_TAP.with(|slot|slot.take());
            if !view.tap.is_null(){
                (a.obs_output_set_media)(view.tap,video,nil());
                let scale=Scale{width:v.width,height:v.height,..RGB};
                (a.obs_output_set_video_conversion)(view.tap,&scale);
                if (a.obs_output_start)(view.tap){return Ok(view);}
            }
        }
        view.close(a);
        Err("OBS no pudo iniciar la vista en vivo.".into())
    }
    unsafe fn close(self,a:&Api){
        if !self.tap.is_null(){
            (a.obs_output_stop)(self.tap);
            let until=Instant::now()+Duration::from_secs(2);
            while (a.obs_output_active)(self.tap)&&Instant::now()<until {thread::sleep(Duration::from_millis(4));}
            if (a.obs_output_active)(self.tap){(a.obs_output_force_stop)(self.tap);}
            (a.obs_output_release)(self.tap);
        }
        (a.obs_view_set_source)(self.raw,0,nil());
        (a.obs_view_remove)(self.raw);
        (a.obs_view_destroy)(self.raw);
    }
}
unsafe extern "C" fn meter(ctx:P,_m:*const f32,db:*const f32,_in:*const f32){
    if ctx.is_null()||db.is_null(){return}
    if let Ok(mut peak)=(*ctx.cast::<Peaks>()).try_lock(){
        for i in 0..2{let d=*db.add(i); if d.is_finite(){peak[i]=peak[i].max(10f32.powf(d/20.));}}
    }
}
unsafe extern "C" fn master(ctx:P,_index:usize,data:*const AudioData){capture_peak(ctx,nil(),data,false);}
fn levels(peaks:&Peaks,prev:[f32;2])->[f32;2]{
    let latest=peaks.lock().map(|mut v|std::mem::take(&mut *v)).unwrap_or_default();
    std::array::from_fn(|i|latest[i].max(prev[i]*0.84))
}
unsafe fn fit(a:&Api,item:P,w:f32,h:f32,x:f32,y:f32){
    (a.obs_sceneitem_set_alignment)(item,5);
    (a.obs_sceneitem_set_bounds_type)(item,2);
    (a.obs_sceneitem_set_bounds)(item,&[w,h]);
    (a.obs_sceneitem_set_pos)(item,&[x,y]);
}
struct Channel{
    scene:P,input:P,item:P,meter:P,peak:Box<Peaks>,filters:Vec<P>,
    applied:Value,rev:u64,heartbeat:Option<Pulse>,sound:bool,always:P,levels:Option<(f32,bool,bool)>,repeat:bool,ready:bool,
}
impl Channel{
    unsafe fn open(a:&Api,v:Settings,s:&Source,data:&Value)->Result<Self,String>{
        let scene=(a.obs_scene_create_private)(string(&s.name).as_ptr());
        if scene.is_null(){return Err("OBS no pudo crear la escena.".into());}
        let mut c=Self{scene,input:nil(),item:nil(),meter:nil(),peak:Box::new(Mutex::new([0.;2])),
                       filters:vec![],applied:Value::Null,rev:0,heartbeat:None,sound:false,always:nil(),levels:None,repeat:s.repeat,ready:false};
        if let Err(e)=c.configure(a,v,s,data){c.close(a);return Err(e);}
        Ok(c)
    }
    unsafe fn configure(&mut self,a:&Api,v:Settings,s:&Source,data:&Value)->Result<(),String>{
        let id=data["id"].as_str().unwrap_or_default();
        let actual=data["versioned_id"].as_str().filter(|x|!x.is_empty()&&*x!=id)
            .map(str::to_owned).unwrap_or_else(||a.latest(id));
        if self.input.is_null(){
            let mut settings=data["settings"].clone();
            if id=="ffmpeg_source"{
                settings["restart_on_activate"]=json!(false);settings["clear_on_media_end"]=json!(false);
                settings["close_when_inactive"]=json!(false);
            }
            // Only the test harness can stand in for a USB camera. It pushes
            // frames through an OBS async input and the same watchdog filter.
            #[cfg(test)]
            let actual=if matches!(&s.kind,Kind::Device(key,true) if key.starts_with("test://")){"pampa_frame".to_owned()}else{actual};
            self.input=a.source(&actual,&s.name,settings)?;

            self.item=(a.obs_scene_add)(self.scene,self.input);
            if self.item.is_null(){return Err("OBS no pudo agregar la fuente.".into());}
            self.sound=(a.obs_source_get_output_flags)(self.input)&2!=0;
            if self.sound {
                self.meter=(a.obs_volmeter_create)(0);
                if !self.meter.is_null(){
                    (a.obs_volmeter_add_callback)(self.meter,meter,self.peak.as_ref() as *const _ as P);
                    (a.obs_volmeter_attach_source)(self.meter,self.input);
                }
            }
        }else if !matches!(s.kind,Kind::Device(..)) || self.applied!=data["settings"]{
            let d=a.data(data["settings"].clone());(a.obs_source_update)(self.input,d.1);
        }
        // Filter, position, level and name edits must never reopen a camera.
        if matches!(s.kind,Kind::Device(..)){self.applied=data["settings"].clone();}
        fit(a,self.item,v.width as f32,v.height as f32,0.,0.);
        for f in self.filters.drain(..){(a.obs_source_filter_remove)(self.input,f);(a.obs_source_release)(f);}
        if matches!(s.kind,Kind::Device(_,true)){
            let pulse=Arc::new(AtomicU64::new(milliseconds()));
            WATCH.with(|slot|slot.replace(Some(pulse.clone())));
            let watch=a.source("pampa_watch","Estado de cámara",json!({}));
            WATCH.with(|slot|slot.take());
            if let Ok(f)=watch{
                (a.obs_source_filter_add)(self.input,f); self.filters.push(f);
                if self.heartbeat.is_none(){(a.obs_source_inc_showing)(self.input);}
                self.heartbeat=Some(pulse);
            }
        }
        for f in data["filters"].as_array().into_iter().flatten().rev(){
            let id=f["versioned_id"].as_str().or_else(||f["id"].as_str()).unwrap_or("");
            let title=f["name"].as_str().unwrap_or("Filtro");
            if let Ok(filter)=a.source(id,title,f["settings"].clone()){
                (a.obs_source_set_enabled)(filter,f["enabled"].as_bool().unwrap_or(true));
                (a.obs_source_filter_add)(self.input,filter);
                self.filters.push(filter);
            }
        }
        Ok(())
    }
    unsafe fn tick(&mut self,a:&Api,v:Settings,program:P,s:&Source,f:&mut Feed,gain:f32,listen:bool){
        if !self.ready && (a.obs_source_get_width)(self.input)>0 && (a.obs_source_get_height)(self.input)>0{
            fit(a,self.item,v.width as f32,v.height as f32,0.,0.);
            self.ready=true;
        }
        if self.sound{
            let state=(s.gain*gain,s.muted||gain==0.,listen);
            if self.levels!=Some(state){
                (a.obs_source_set_volume)(self.input,state.0);
                (a.obs_source_set_muted)(self.input,state.1);
                if self.levels.is_none_or(|old|old.2!=listen){
                    (a.obs_source_set_monitoring_type)(self.input,if listen{2}else{0});
                }
                self.levels=Some(state);
            }
            if !s.follow && self.always.is_null(){
                self.always=(a.obs_scene_add)(program,self.input);
                if !self.always.is_null(){(a.obs_sceneitem_set_pos)(self.always,&[2.*v.width as f32,0.]);}
            }else if s.follow && !self.always.is_null(){
                (a.obs_sceneitem_remove)(self.always);self.always=nil();
            }
            f.meters=if state.1{[0.;2]}else{levels(&self.peak,f.meters)};
        }
        if let Some(p)=&mut f.player && !p.live {
            if self.repeat!=s.repeat{
                self.repeat=s.repeat;let d=a.data(json!({"looping":s.repeat}));(a.obs_source_update)(self.input,d.1);
            }
            let state=(a.obs_source_media_get_state)(self.input);
            p.duration=(a.obs_source_media_get_duration)(self.input).max(0) as f64/1000.;
            p.pos=(a.obs_source_media_get_time)(self.input).max(0) as f64/1000.;
            if state==7{p.error=true;f.failed=true;}
            if let Some(pos)=p.seek_to.take(){
                if state==6{(a.obs_source_media_restart)(self.input);}
                (a.obs_source_media_set_time)(self.input,(pos*1000.) as i64);
                p.changed=true;
            }else if state==6 && !p.changed{
                if s.repeat&&p.play{(a.obs_source_media_restart)(self.input);}
                else{p.ended=true;p.play=false;}
            }
            if p.changed || (!p.play && state==1){
                if p.play&&matches!(state,0|5|6){(a.obs_source_media_restart)(self.input);}
                else{(a.obs_source_media_play_pause)(self.input,!p.play);}
                p.changed=false;
            }
        }
    }
    unsafe fn close(mut self,a:&Api){
        if self.heartbeat.is_some(){(a.obs_source_dec_showing)(self.input);}

        if !self.always.is_null(){(a.obs_sceneitem_remove)(self.always);}
        if !self.meter.is_null(){
            (a.obs_volmeter_remove_callback)(self.meter,meter,self.peak.as_ref() as *const _ as P);
            (a.obs_volmeter_destroy)(self.meter);
        }
        (a.obs_scene_release)(self.scene);
        for f in self.filters.drain(..){(a.obs_source_release)(f);}
        if !self.input.is_null(){(a.obs_source_release)(self.input);}
    }
}

// No image data is copied here. A timestamp on the original OBS video
// callback distinguishes a frozen device from a perfectly still picture.
use std::sync::atomic::{AtomicU64,Ordering};
type Pulse=Arc<AtomicU64>;
thread_local!{static WATCH:std::cell::RefCell<Option<Pulse>>=const{std::cell::RefCell::new(None)};}
fn milliseconds()->u64{
    static ZERO:std::sync::OnceLock<Instant>=std::sync::OnceLock::new();
    ZERO.get_or_init(Instant::now).elapsed().as_millis() as u64+1
}
extern "C" fn heartbeat_new(_:P,_:P)->P{
    WATCH.with(|w|w.take().map_or(nil(),|p|Arc::into_raw(p) as P))
}
extern "C" fn heartbeat_free(data:P){if !data.is_null(){unsafe{drop(Arc::from_raw(data.cast::<AtomicU64>()));}}}
unsafe extern "C" fn heartbeat(data:P,frame:P)->P{
    if !data.is_null()&&!frame.is_null(){(*data.cast::<AtomicU64>()).store(milliseconds(),Ordering::Relaxed);}
    frame
}
pub(super) unsafe fn register_watch(a:&Api){
    // obs_source_info through filter_video: eleven optional callbacks lie
    // between destroy and filter_video in the public OBS source ABI.
    let mut info=Input{id:c"pampa_watch".as_ptr(),kind:1,flags:5,name,create:heartbeat_new,destroy:heartbeat_free,zero:[0;120]};
    info.zero[11]=heartbeat as *const () as usize;
    (a.obs_register_source_s)(&info,std::mem::offset_of!(Input,zero)+12*std::mem::size_of::<usize>());
}

type Device=(String,String,bool);
struct Scan{
    pending:Option<thread::JoinHandle<Vec<Device>>>,
    next:Instant,
    list:Option<Vec<Device>>,
}
impl Scan{
    fn poll(&mut self,a:&Api){
        if self.pending.as_ref().is_some_and(|h|h.is_finished()){
            if let Ok(found)=self.pending.take().unwrap().join(){self.list=Some(found);}
            self.next=Instant::now()+Duration::from_secs(2);
        }
        if self.pending.is_some()||Instant::now()<self.next{return}
        // Only copy the function pointers. close() joins before unloading OBS.
        let (props,get,count,item,label,destroy,latest)=(a.obs_get_source_properties,a.obs_properties_get,
            a.obs_property_list_item_count,a.obs_property_list_item_string,a.obs_property_list_item_name,
            a.obs_properties_destroy,a.obs_get_latest_input_type_id);
        self.pending=Some(thread::spawn(move||unsafe{
            let _com=DeviceThread::enter();
            let mut found=Vec::new();
            for (base,field,video) in [(c"dshow_input",c"video_device_id",true),(c"wasapi_input_capture",c"device_id",false)]{
                let ver=latest(base.as_ptr());
                let p=props(if ver.is_null(){base.as_ptr()}else{ver});
                if p.is_null(){continue}
                let list=get(p,field.as_ptr());
                if !list.is_null(){
                    for i in 0..count(list){
                        let key=text(item(list,i));let name=text(label(list,i));
                        if !key.is_empty()&&!name.is_empty(){found.push((name,key,video));}
                    }
                }
                destroy(p);
            }
            crate::devices::supplement(&mut found);
            found
        }));
    }
}

pub(super) struct Graph{
    program:P,black:P,black_source:P,fade:P,take:P,base:P,current:P,preview:Option<View>,
    board:P,tiles:Vec<P>,grid:Vec<P>,
    route:Option<(P,u8,bool)>,effect:u8,blacked:bool,overlays:[P;4],layout:Vec<(u64,u64,usize)>,
    inputs:HashMap<u64,Channel>,levels:Box<Peaks>,scan:Scan,
}
impl Graph{
    unsafe fn open(a:&Api,v:Settings)->Result<Self,String>{
        let make=|id:&str,label:&str|->Result<P,String>{
            let src=a.source(id,label,json!({}))?;
            (a.obs_transition_set_size)(src,v.width,v.height);
            Ok(src)
        };
        let fade=make("fade_transition","PAMPA · A negro")?;
        let black_source=match a.source(&a.latest("color_source"),"Negro PAMPA",json!({"color":4278190080u32,"width":v.width,"height":v.height})){
            Ok(s)=>s,Err(e)=>{(a.obs_source_release)(fade);return Err(e)}
        };
        let program=(a.obs_scene_create_private)(c"PAMPA Programa".as_ptr());
        let black=(a.obs_scene_create_private)(c"PAMPA Negro".as_ptr());
        if program.is_null()||black.is_null(){
            if !program.is_null(){(a.obs_scene_release)(program);}
            if !black.is_null(){(a.obs_scene_release)(black);}
            (a.obs_source_release)(fade);(a.obs_source_release)(black_source);
            return Err("OBS no pudo crear el programa.".into())
        }
        (a.obs_scene_add)(black,black_source);
        (a.obs_transition_set)(fade,(a.obs_scene_get_source)(program));
        (a.obs_set_output_source)(0,fade);
        let levels=Box::new(Mutex::new([0.;2]));
        (a.obs_add_raw_audio_callback)(0,nil(),master,levels.as_ref() as *const _ as P);
        Ok(Self{board:nil(),tiles:vec![],grid:vec![],program,black,black_source,fade,take:nil(),base:nil(),current:nil(),preview:None,route:None,
            effect:255,blacked:false,overlays:[nil();4],layout:vec![],inputs:HashMap::new(),levels,
            scan:Scan{pending:None,next:Instant::now(),list:None}})
    }
    unsafe fn close(mut self,a:&Api){
        if let Some(worker)=self.scan.pending.take(){let _=worker.join();}
        (a.obs_remove_raw_audio_callback)(0,master,self.levels.as_ref() as *const _ as P);
        (a.obs_set_output_source)(0,nil());
        if let Some(view)=self.preview.take(){view.close(a);}
        if !self.board.is_null(){(a.obs_scene_release)(self.board);}
        (a.obs_transition_set)(self.fade,nil());
        (a.obs_source_release)(self.fade);
        if !self.take.is_null(){(a.obs_transition_set)(self.take,nil());(a.obs_source_release)(self.take);}
        for (_,input) in self.inputs.drain(){input.close(a);}
        (a.obs_scene_release)(self.program);
        (a.obs_scene_release)(self.black);(a.obs_source_release)(self.black_source);
    }
    unsafe fn select_effect(&mut self,a:&Api,v:Settings,effect:u8,from:P)->Result<(),String>{
        if self.effect==effect{return Ok(())}
        let id=effect_id(a,effect);
        let next=a.source(id,"PAMPA · Pase",json!({})).or_else(|_|a.source("fade_transition","Fundido",json!({})))?;
        (a.obs_transition_set_size)(next,v.width,v.height);
        (a.obs_transition_set_manual_torque)(next,0.,0.);
        (a.obs_transition_set)(next,from);
        let base=(a.obs_scene_add)(self.program,next);
        if base.is_null(){(a.obs_source_release)(next);return Err("No se pudo conectar la transición.".into());}
        (a.obs_sceneitem_set_order)(base,3);
        if !self.base.is_null(){(a.obs_sceneitem_remove)(self.base);}
        if !self.take.is_null(){(a.obs_transition_set)(self.take,nil());(a.obs_source_release)(self.take);}
        self.take=next; self.base=base; self.effect=effect;
        Ok(())
    }
    unsafe fn switch(&mut self,a:&Api,v:Settings,pgm:P,pvw:P,t:Option<&Transition>,black:bool)->Result<f32,String>{
        if self.current.is_null(){
            self.select_effect(a,v,4,pgm)?;
            self.current=pgm;
        }
        let mut progress=0.;
        if let Some(t)=t{
            let manual=t.duration().is_none();
            let key=(pvw,t.effect,manual);
            if self.route!=Some(key)||self.current!=pgm{
                self.select_effect(a,v,t.effect,pgm)?;
                (a.obs_transition_set)(self.take,pgm);
                self.current=pgm;
                if pgm==pvw || !(a.obs_transition_start)(self.take,i32::from(manual),t.duration().unwrap_or(300),pvw){
                    (a.obs_transition_set)(self.take,pvw);
                    return Ok(1.)
                }
                self.route=Some(key);
            }
            if manual{(a.obs_transition_set_manual_time)(self.take,t.fraction.clamp(0.,1.));progress=t.fraction;}
            else{progress=(a.obs_transition_get_time)(self.take).clamp(0.,1.);}
        }else if self.route.take().is_some(){
            (a.obs_transition_set)(self.take,pgm);
            self.current=pgm;
        }else if self.current!=pgm{
            self.select_effect(a,v,4,self.current)?;
            (a.obs_transition_start)(self.take,0,0,pgm);
            (a.obs_transition_set)(self.take,pgm);
            self.current=pgm;
        }
        if self.blacked!=black{
            let target=(a.obs_scene_get_source)(if black{self.black}else{self.program});
            if !(a.obs_transition_start)(self.fade,0,BLACK_MS as u32,target){(a.obs_transition_set)(self.fade,target);}
            self.blacked=black;
        }
        Ok(progress)
    }
    unsafe fn layers(&mut self,a:&Api,v:Settings,p:&Project,feeds:&[Feed]){
        let next:Vec<_>=p.overlays.iter().enumerate().filter_map(|(slot,i)|i.map(|i|(&feeds[i],slot)))
            .filter(|(f,_)|self.inputs.contains_key(&f.id)).map(|(f,k)|(f.id,f.revision,k)).collect();
        if self.layout==next{return;}
        for item in &mut self.overlays{if !item.is_null(){(a.obs_sceneitem_remove)(*item);*item=nil();}}
        self.layout=next;
        for &(id,_,k) in &self.layout{
            let i=p.overlays[k].unwrap();
            let s=&p.sources[i];
            let source=(a.obs_scene_get_source)(self.inputs[&id].scene);
            let item=(a.obs_scene_add)(self.program,source);
            if item.is_null(){continue}
            let (w,h)=(v.width as f32,v.height as f32);
            let l=&s.look;
            let size=if s.kind.title()||!l.pip{1.}else{l.scale.clamp(0.1,1.)};
            let dx=w*(1.-size);let dy=h*(1.-size);let gap=30.*w/W as f32;
            let x=if l.x>=0.{dx*l.x.clamp(0.,1.)}else if k%2==0{(dx-gap).max(0.)}else{gap.min(dx)};
            let y=if s.kind.title(){-(k as f32)*140.*h/H as f32}
                else if l.y>=0.{dy*l.y.clamp(0.,1.)}else if k<2{gap.min(dy)}else{(dy-gap).max(0.)};
            fit(a,item,w*size,h*size,x,y);
            self.overlays[k]=item;
        }
    }
}
unsafe fn effect_id(a:&Api,id:u8)->&'static str{
    if id==1{
        let mut name=std::ptr::null();
        let mut i=0;
        while (a.obs_enum_transition_types)(i,&mut name){
            match text(name).as_str(){
                "move_transition"=>return "move_transition",
                "zoom_transition"=>return "zoom_transition",
                _=>i+=1,
            }
        }
    }
    match id{1=>"wipe_transition",2=>"swipe_transition",3=>"slide_transition",4=>"cut_transition",_=>"fade_transition"}
}

impl Graph{
    unsafe fn sync_channel(&mut self,a:&Api,v:Settings,s:&mut Source,f:&mut Feed,master:f32,listen:bool)->Result<(),String>{
        if f.suspended{return Ok(());}
        let now=milliseconds();
        if let Kind::Device(_,video)=s.kind{
            let Some(devices)=&self.scan.list else{f.offline("Buscando dispositivo…");return Ok(())};
            let found=crate::practice::resolve(s,devices);
            if let Some(key)=found{
                if s.kind!=Kind::Device(key.clone(),video){
                    if let Some(c)=self.inputs.remove(&f.id){c.close(a);}
                    s.kind=Kind::Device(key,video);
                    f.retry=0;
                }
            }else{
                if let Some(c)=self.inputs.remove(&f.id){c.close(a);}
                f.offline(if video{"Cámara desconectada"}else{"Micrófono desconectado"});
                f.retry=0;
                return Ok(())
            }
            if self.inputs.get(&f.id).and_then(|c|c.heartbeat.as_ref()).is_some_and(|ts|now.saturating_sub(ts.load(Ordering::Relaxed))>5500){
                if let Some(c)=self.inputs.remove(&f.id){c.close(a);}
                f.retry=now+1500;
                f.offline("Sin video · reconectando");
            }
        }
        if now<f.retry{return Ok(())}
        if self.inputs.get(&f.id).is_none_or(|c|c.rev!=f.revision){
            let data=crate::collection::source(s,&s.name,&crate::studio::config().join("basic/pampa-media"),v)?;
            if let Some(c)=self.inputs.get_mut(&f.id){
                c.configure(a,v,s,&data)?;
                c.rev=f.revision;
            }else{
                let mut c=Channel::open(a,v,s,&data)?;
                c.rev=f.revision;
                self.inputs.insert(f.id,c);
            }
            s.original=data;
            f.failed=false;f.warning.clear();
        }
        let c=self.inputs.get_mut(&f.id).unwrap();
        f.audio=c.sound||s.kind.mic();
        c.tick(a,v,self.program,s,f,master,listen);
        if matches!(s.kind,Kind::Device(_,true)){
            if c.ready{f.failed=false;f.warning.clear();}
            else{f.offline("Esperando video…");}
        }
        Ok(())
    }
}
impl Engine{
    pub fn offline_practice(&mut self){unsafe{
        if let Ok(mut g)=Graph::open(&self.core.api,self.core.settings){
            g.scan.list=Some(vec![]);g.scan.next=Instant::now()+Duration::from_secs(3600);
            self.live=Some(g);
        }
    }}
    pub fn reset_live(&mut self){unsafe{
        if let Some(g)=self.live.take(){g.close(&self.core.api);}
        self.preview=None; self.rendered=None;
    }}
    pub fn effect_name(&self,id:u8)->&'static str{unsafe{
        if id==1 {return match effect_id(&self.core.api,id){"wipe_transition"=>"Cortina","move_transition"=>"Mover",_=>"Zoom"};}
        crate::EFFECTS[id as usize]
    }}
    pub fn drive(&mut self,p:&mut Project,feeds:&mut [Feed],trans:Option<&Transition>,black:bool,listen:bool,meters:&mut [f32;2])->Result<f32,String>{unsafe{
        let a=&self.core.api;let v=self.core.settings;
        #[cfg(test)] if self.callback{(a.obs_remove_raw_video_callback)(receive,self.rx.ptr());self.callback=false;}
        if self.live.is_none(){
            self.live=Some(Graph::open(a,v)?);
        }
        let g=self.live.as_mut().unwrap();

        if p.sources.iter().any(|s|matches!(s.kind,Kind::Device(..))){g.scan.poll(a);}
        let stale=g.inputs.keys().copied().filter(|k|!feeds.iter().any(|f|f.id==*k)).collect::<Vec<_>>();
        for key in stale{if let Some(c)=g.inputs.remove(&key){c.close(a);}}
        let gain=if p.muted{0.}else{p.master};
        for(s,f)in p.sources.iter_mut().zip(feeds.iter_mut()){
            if let Err(error)=g.sync_channel(a,v,s,f,gain,listen){
                f.offline(&error);f.retry=milliseconds()+3500;
            }
        }
        let scene=|idx:usize|g.inputs.get(&feeds[idx].id).map(|c|(a.obs_scene_get_source)(c.scene))
            .unwrap_or_else(||(a.obs_scene_get_source)(g.black));
        let (pgm,pvw)=(scene(p.program),scene(p.preview));
        let t=g.switch(a,v,pgm,pvw,trans,black)?;
        g.layers(a,v,p,feeds);
        *meters=levels(&g.levels,*meters);
        if let Some(frame)=g.multiview(a,pvw,feeds)?{
            self.preview=Some(tile(&frame,0,0,640,360));
            self.rendered=Some(tile(&frame,640,0,640,360));
            for (k,f) in feeds.iter_mut().filter(|f|f.visible).take(8).enumerate(){
                if !f.failed{f.frame=tile(&frame,k%4*320,360+k/4*180,320,180);}
            }
        }
        Ok(t)
    }}
    pub(super) fn live_input(&self,key:u64)->P{
        self.live.as_ref().and_then(|g|g.inputs.get(&key)).map_or(nil(),|c|c.input)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::desk::Desk;
    fn run(d:&mut Desk,ms:u64){
        let end=Instant::now()+Duration::from_millis(ms);
        while Instant::now()<end{
            d.pump();
            thread::sleep(Duration::from_millis(12));
        }
    }
    fn sample(frame:&Frame)->[u8;3]{
        let (w,h)=if frame.len()==640*360*3{(640,360)}else{(W,H)};let k=(w*h/2+w/2)*3;
        frame[k..k+3].try_into().unwrap()
    }
    #[test] #[ignore]
    fn reconnects_on_live_bus(){
        let path=crate::practice::setup(&[],Settings::default()).unwrap();
        let (mut p,_)=crate::collection::read(&path).unwrap();
        p.program=1;p.preview=3;
        let mut d=Desk::new(p).unwrap();
        let mut engine=Engine::with_settings(Settings::default()).unwrap();
        engine.offline_practice();d.engine=Some(engine);
        run(&mut d,450);
        assert!(d.feeds[1].failed);
        for (name,key) in [("Smart Connect Video","test://phone-1"),("Smart Connect Camera","test://phone-2")]{
            d.engine.as_mut().unwrap().live.as_mut().unwrap().scan.list=Some(vec![(name.to_owned(),key.to_owned(),true)]);
            run(&mut d,180);
            let id=d.feeds[1].id;
            let mut pixels=[63u8,191,40,255].repeat(320*180);
            let start=Instant::now();
            while start.elapsed()<Duration::from_millis(950){
                let e=d.engine.as_ref().unwrap();
                let a=&e.core.api;
                let camera=e.live_input(id);
                assert!(!camera.is_null(),"{}",d.feeds[1].warning);
                unsafe{
                    let mut frame:VideoFrame=std::mem::zeroed();
                    frame.planes[0]=pixels.as_mut_ptr().cast();frame.stride[0]=320*4;frame.width=320;frame.height=180;
                    frame.ts=(a.os_gettime_ns)();frame.format=6;frame.full=true;
                    (a.obs_source_output_video)(camera,&frame);
                }
                run(&mut d,32);
            }
            let channel=&d.engine.as_ref().unwrap().live.as_ref().unwrap().inputs[&id];
            let stamp=channel.heartbeat.as_ref().expect("falta el detector de cuadros").load(Ordering::Relaxed);
            assert!(milliseconds().saturating_sub(stamp)<500,"heartbeat sin cuadros");
            let pixel=sample(&d.output);
            eprintln!("{name}: imagen en Programa {pixel:?}, señal recuperada {}",!d.feeds[1].failed);
            assert!(pixel[1]>145&&!d.feeds[1].failed);
            d.engine.as_mut().unwrap().live.as_mut().unwrap().scan.list=Some(vec![]);
            run(&mut d,500);
            assert!(d.feeds[1].failed && d.feeds[1].warning.contains("desconectada"));
            assert!(sample(&d.output).iter().all(|x|*x<15));
            assert!(!d.feeds[3].failed && sample(d.engine.as_ref().unwrap().preview.as_ref().unwrap())[2]>40);
            assert_eq!(d.p.program,1);
        }
    }
    #[test] #[ignore]
    fn rehearsal_without_devices(){
        let path=crate::practice::setup(&[],Settings::default()).unwrap();
        let (p,_)=crate::collection::read(&path).unwrap();
        let mut d=Desk::new(p).unwrap();
        let mut e=Engine::with_settings(Settings::default()).unwrap();
        assert!(e.types(false).iter().any(|(_,id)|id=="browser_source"));
        assert!(e.types(true).iter().any(|(_,id)|id.starts_with("color_filter")));
        e.offline_practice();
        d.engine=Some(e);
        run(&mut d,1800);
        assert!(d.feeds[0].failed&&d.feeds[1].failed&&d.feeds[4].failed);
        assert!(!d.feeds[2].failed&&!d.feeds[3].failed);
        let mut last=-1.;let mut wrapped=false;let mut changed=false;
        let initial=d.output.clone();
        for _ in 0..52{
            run(&mut d,150);
            let v=d.feeds[2].player.as_ref().unwrap();
            if v.pos+0.35<last{wrapped=true;}
            if *d.output!=*initial {changed=true;}
            last=v.pos;
            if wrapped&&changed{break;}
        }
        let v=d.feeds[2].player.as_ref().unwrap();
        eprintln!("Práctica sin cámaras: {} y {}. Duración {} s, bucle {wrapped}, movimiento {changed}.",d.feeds[0].warning,d.feeds[1].warning,v.duration);
        assert!(v.duration>1. && wrapped&&changed);
        d.select(3);d.begin(0,d.p.quick);run(&mut d,1120);
        assert_eq!(d.p.program,3);
        assert!(sample(&d.output).iter().any(|v|*v>20));
        let mut src=d.p.sources[3].clone();src.look.brightness=-0.45;
        let before=sample(&d.output);
        d.update_source(3,src).unwrap();run(&mut d,750);
        eprintln!("Color con filtro OBS {before:?} → {:?}",sample(&d.output));
        assert_ne!(before,sample(&d.output));
        let doc=crate::collection::encode(&d.p,"Práctica",Path::new("target"),Settings::default()).unwrap();
        assert_eq!(doc["sources"][3]["filters"][0]["versioned_id"],"color_filter_v2");
    }
    #[test] #[ignore]
    fn audio_controls(){
        // A deterministic stereo WAV exercises the real OBS media source,
        // the input volmeter, source gain, mute and post-mix callback.
        let path=std::env::current_dir().unwrap().join("target/check-audio.wav");
        let mut wave=vec![];
        let seconds=10;
        let size:u32=seconds*48000*4;
        wave.extend_from_slice(b"RIFF");wave.extend_from_slice(&(size+36).to_le_bytes());
        wave.extend_from_slice(b"WAVEfmt ");wave.extend_from_slice(&16u32.to_le_bytes());
        for v in [1u16,2]{wave.extend_from_slice(&v.to_le_bytes());}
        for v in [48000u32,192000]{wave.extend_from_slice(&v.to_le_bytes());}
        for v in [4u16,16]{wave.extend_from_slice(&v.to_le_bytes());}
        wave.extend_from_slice(b"data");wave.extend_from_slice(&size.to_le_bytes());
        for i in 0..seconds*48000{
            let sample=((i as f32*std::f32::consts::TAU/96.).sin()*12000.) as i16;
            wave.extend_from_slice(&sample.to_le_bytes());wave.extend_from_slice(&sample.to_le_bytes());
        }
        std::fs::write(&path,wave).unwrap();
        let mut p=Project::blank();p.sources.push(Source::new("Señal",Kind::File(path.to_string_lossy().into_owned())));
        p.program=1;
        let mut d=Desk::new(p).unwrap();d.engine=Some(Engine::with_settings(Settings::default()).unwrap());
        run(&mut d,1450);
        let initial=d.meters[0];eprintln!("Medidor entrada {:?}, máster {:?}",d.feeds[1].meters,d.meters);
        assert!(d.feeds[1].meters[0]>0.1 && initial>0.1);
        d.p.sources[1].gain=0.25;run(&mut d,720);
        let quiet=d.meters[0];eprintln!("Volumen al 25 % {quiet}");
        assert!(quiet<initial*0.5 && quiet>0.025);
        d.p.sources[1].muted=true;run(&mut d,900);
        assert_eq!(d.feeds[1].meters,[0.;2]);assert!(d.meters[0]<0.01);
        d.p.sources[1].muted=false;d.p.sources[1].gain=1.;run(&mut d,650);
        assert!(d.meters[0]>0.1);
        d.p.muted=true;run(&mut d,1100);
        assert!(d.meters[0]<0.01);
        drop(d);let _=std::fs::remove_file(path);
    }
    #[test] #[ignore]
    fn native_desk(){
        let mut p=Project::blank();
        p.sources[0]=Source::new("Rojo",Kind::Matte([220,32,12]));
        p.sources.push(Source::new("Azul",Kind::Matte([10,30,215])));
        for (n,col) in [[40,230,15],[230,220,30],[130,50,225],[52,210,230]].into_iter().enumerate(){
            p.sources.push(Source::new(&format!("Capa {n}"),Kind::Matte(col)));
        }
        p.preview=1;
        let mut d=Desk::new(p).unwrap();
        d.engine=Some(Engine::with_settings(Settings{width:1280,height:720,..Settings::default()}).unwrap());
        run(&mut d,1250);
        let pv=sample(d.engine.as_ref().unwrap().preview.as_ref().expect("sin vista"));
        eprintln!("OBS inicio {:?}, previa {:?}, aviso {} entradas {:?}",sample(&d.output),pv,d.notice,d.feeds.iter().map(|f|(&f.warning,f.frame.len())).collect::<Vec<_>>());
        assert!(sample(&d.output)[0]>150&&pv[2]>150);
        d.cut();
        for _ in 0..8{
            run(&mut d,125);
            if sample(&d.output)[2]>150{break;}
        }
        assert!(sample(&d.output)[2]>150,"corte {:?}",sample(&d.output));
        d.manual(0.5);run(&mut d,800);
        let half=sample(&d.output);
        eprintln!("Barra manual al 50 %: {half:?}");
        assert!(half[0]>60&&half[2]>60);
        d.manual(0.);run(&mut d,700);assert!(sample(&d.output)[2]>150);
        d.manual(0.75);run(&mut d,300);d.manual(1.);run(&mut d,700);assert!(sample(&d.output)[0]>150);
        for effect in [0,2,3,1]{
            let target=d.p.preview;
            d.begin(effect,350);run(&mut d,850);
            let end=sample(&d.output);
            eprintln!("Transición {effect} → {target} {end:?}");
            assert_eq!(target,d.p.program);
            assert!(end[if target==1{2}else{0}]>150);
        }
        for i in 0..4{d.overlay(2+i,i);}
        run(&mut d,700);
        for (slot,(x,y)) in [(1050,110),(150,110),(1050,610),(150,610)].into_iter().enumerate(){
            let k=(y/2*640+x/2)*3;
            let rgb=&d.output[k..k+3];
            let Kind::Matte(col)=d.p.sources[2+slot].kind else{unreachable!()};
            eprintln!("Capa {} {rgb:?}",slot+1);
            assert!(col.iter().zip(rgb).all(|(a,b)|a.abs_diff(*b)<28));
        }
        d.toggle_black();run(&mut d,1250);
        assert!(sample(&d.output).iter().all(|v|*v<12),"negro {:?}",sample(&d.output));
        d.toggle_black();run(&mut d,1250);assert!(sample(&d.output)[0]>150);
        assert_eq!(d.p.overlays,[Some(2),Some(3),Some(4),Some(5)]);
        eprintln!("A negro y vuelta correctos. {} cuadros de control.",d.ticks);
    }
}

// One OBS multiview keeps every tile on the same video clock. The channel
// windows only unpack rectangles for display, never for the program output.
fn tile(image:&Frame,x:usize,y:usize,w:usize,h:usize)->Frame{
    let mut pixels=Vec::with_capacity(w*h*3);
    for line in y..y+h{
        let offset=(line*1280+x)*3;
        pixels.extend_from_slice(&image[offset..offset+w*3]);
    }
    Arc::new(pixels)
}
impl Graph{
    unsafe fn multiview(&mut self,a:&Api,preview:P,feeds:&[Feed])->Result<Option<Frame>,String>{
        if self.board.is_null(){
            self.board=(a.obs_scene_create_private)(c"PAMPA · Monitores".as_ptr());
            if self.board.is_null(){return Err("No se pudieron crear los monitores.".into());}
        }
        let mut ids=vec![preview,self.fade];
        for f in feeds.iter().filter(|f|f.visible).take(8){
            ids.push(self.inputs.get(&f.id).map(|c|(a.obs_scene_get_source)(c.scene)).unwrap_or_else(||(a.obs_scene_get_source)(self.black)));
        }
        if self.grid!=ids{
            for item in self.tiles.drain(..){(a.obs_sceneitem_remove)(item);}
            for (i,&s) in ids.iter().enumerate(){
                let item=(a.obs_scene_add)(self.board,s);
                if item.is_null(){continue;}
                if i<2{fit(a,item,640.,360.,640.*i as f32,0.);}
                else{let k=i-2;fit(a,item,320.,180.,(k%4) as f32*320.,360.+(k/4) as f32*180.);}
                self.tiles.push(item);
            }
            self.grid=ids;
        }
        if self.preview.is_none(){
            self.preview=Some(View::open(a,"Monitores PAMPA",(a.obs_scene_get_source)(self.board),(1280,720))?);
        }
        Ok(self.preview.as_ref().unwrap().rx.take())
    }
}

#[cfg(test)]
pub(super) fn test_scan(e:&Engine)->Vec<Device>{
    let mut scan=Scan{pending:None,next:Instant::now(),list:None};
    scan.poll(&e.core.api);
    scan.pending.take().unwrap().join().unwrap()
}
