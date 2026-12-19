//! Minimal dynamic libobs frontend. No installed OBS profile is loaded or modified.
#![allow(unsafe_op_in_unsafe_fn)]
use std::{ffi::{c_char,c_void,CStr,CString},path::{Path,PathBuf},ptr::null_mut as nil,sync::{Arc,Mutex},time::{Duration,Instant},thread};
use crate::studio::Settings;
#[path="live.rs"] mod live;
#[path="properties.rs"] mod properties;
pub use properties::DevicePanel;
#[path="runtime.rs"] mod runtime;
pub use runtime::Studio;
type MeterFn=unsafe extern "C" fn(P,*const f32,*const f32,*const f32);
// The Windows video device enumerator used by OBS requires COM on each
// calling thread, including the background reconnect scanner.
#[cfg(windows)]
#[link(name="ole32")]
unsafe extern "system" {fn CoInitializeEx(reserved:P,flags:u32)->i32;fn CoUninitialize();}
struct DeviceThread(bool);
impl DeviceThread{
    fn enter()->Self{
        #[cfg(windows)] unsafe{return Self(CoInitializeEx(nil(),2)>=0)}
        #[cfg(not(windows))] Self(false)
    }
}
impl Drop for DeviceThread{fn drop(&mut self){#[cfg(windows)] if self.0{unsafe{CoUninitialize()}}}}
type MixFn=unsafe extern "C" fn(P,usize,*const AudioData);
use crate::art::{Frame,W,H};
#[cfg(test)]use crate::art;

#[cfg(test)]use crate::media::FRAME_TIME;

#[repr(C)]
struct AudioData { planes:[*const f32;8],frames:u32,ts:u64 }

type Peaks=Mutex<[f32;2]>;
unsafe extern "C" fn capture_peak(data:P,_:P,audio:*const AudioData,muted:bool){
    if data.is_null()||audio.is_null()||muted{return}
    let audio=&*audio;
    if let Ok(mut peaks)=(*(data as *const Peaks)).try_lock(){
        for (ch,level) in peaks.iter_mut().enumerate(){
            let ptr=audio.planes[ch];
            if ptr.is_null(){continue}
            for &sample in std::slice::from_raw_parts(ptr,audio.frames as usize){
                *level=level.max(sample.abs());
            }
        }
    }
}
use serde::{Deserialize,Serialize};
type P=*mut c_void;
type S=*const c_char;
type FrameFn=unsafe extern "C" fn(P,*const Raw);
fn string(t:&str)->CString { CString::new(t.replace('\0',"")).unwrap() }
unsafe fn text(s:S)->String { if s.is_null(){String::new()}else{CStr::from_ptr(s).to_string_lossy().into_owned()} }
fn path(p:&Path)->CString { string(&p.to_string_lossy().replace('\\',"/")) }
#[repr(C)]
struct Video {
    graphics:S, fps:u32,den:u32,bw:u32,bh:u32,width:u32,height:u32,format:i32,adapter:u32,
    gpu:bool,space:i32,range:i32,scale:i32,
}
#[repr(C)]
#[cfg(test)]
struct VideoFrame {
    planes:[P;8],stride:[u32;8],width:u32,height:u32,ts:u64,format:i32,matrix:[f32;16],
    full:bool,lum:u16,min:[f32;3],max:[f32;3],flip:bool,flags:u8,trc:u8,refs:i32,prev:bool,
    spare:[u64;16],
}
#[repr(C)]
#[cfg(test)]
struct AudioFrame { planes:[P;8],frames:u32,speakers:i32,format:i32,rate:u32,ts:u64 }
#[repr(C)]
struct Raw { planes:[P;8],stride:[u32;8],ts:u64 }
#[repr(C)]
struct Scale { format:i32,width:u32,height:u32,range:i32,space:i32 }
#[repr(C)]
struct Input {
    id:S,kind:i32,flags:u32,name:extern "C" fn(P)->S,create:extern "C" fn(P,P)->P,
    destroy:extern "C" fn(P),zero:[usize;120]
}
// OBS needs an active raw output on the auxiliary view before it will draw
// frames. A connection to the video queue alone doesn't activate that view.
#[repr(C)]
struct ViewOutput {
    id:S,flags:u32,name:extern "C" fn(P)->S,create:unsafe extern "C" fn(P,P)->P,
    destroy:unsafe extern "C" fn(P),start:unsafe extern "C" fn(P)->bool,
    stop:unsafe extern "C" fn(P,u64),video:FrameFn,unused:[usize;32],
}
struct ViewTap {
    output:P,receiver:Arc<Receiver>,
    begin:unsafe extern "C" fn(P,u32)->bool,
    end:unsafe extern "C" fn(P),
}
thread_local! {
    // obs_output_create calls the registered constructor on the calling thread.
    static NEW_TAP:std::cell::RefCell<Option<ViewTap>>=const {std::cell::RefCell::new(None)};
}
unsafe extern "C" fn tap_create(_:P,output:P)->P{
    NEW_TAP.with(|pending|{
        let Some(mut tap)=pending.take() else{return nil()};
        tap.output=output;
        Box::into_raw(Box::new(tap)).cast()
    })
}
unsafe extern "C" fn tap_free(p:P){if !p.is_null(){drop(Box::from_raw(p.cast::<ViewTap>()));}}
unsafe extern "C" fn tap_start(p:P)->bool{
    let tap=&*p.cast::<ViewTap>();
    (tap.begin)(tap.output,0)
}
unsafe extern "C" fn tap_stop(p:P,_:u64){
    let tap=&*p.cast::<ViewTap>();
    (tap.end)(tap.output);
}
unsafe extern "C" fn tap_video(p:P,frame:*const Raw){
    let tap=&*p.cast::<ViewTap>();
    receive(tap.receiver.ptr(),frame);
}
extern "C" fn name(_:P)->S { c"PAMPA".as_ptr() }
extern "C" fn create(_:P,source:P)->P {source}
extern "C" fn destroy(_:P){}
macro_rules! api {
    ($($(#[$attr:meta])* $fn:ident($($arg:ty),*) $(-> $r:ty)?;)+)=>{
        #[derive(Clone)]
        struct Api {
            $($(#[$attr])* $fn: unsafe extern "C" fn($($arg),*) $(-> $r)?,)+
            _dll:Arc<libloading::Library>,
        }
        impl Api {
            unsafe fn open(binary:&Path)->Result<Self,String>{
                #[cfg(windows)]
                let lib:libloading::Library=libloading::os::windows::Library::load_with_flags(binary,0x1100)
                    .map_err(|e|format!("No se pudo cargar OBS. {e}"))?.into();
                #[cfg(not(windows))]
                let lib=libloading::Library::new(binary).map_err(|e|e.to_string())?;
                let get_version=lib.get::<unsafe extern "C" fn()->S>(b"obs_get_version_string\0")
                    .map_err(|_|"No se pudo identificar esta versión de OBS Studio.")?;
                check_version(&text(get_version()))?;
                Ok(Self{
                    $($(#[$attr])* $fn:*lib.get(concat!(stringify!($fn),"\0").as_bytes()).map_err(|_|concat!("Falta ",stringify!($fn)," en esta versión de libobs."))?,)+
                    _dll:Arc::new(lib)
                })
            }
        }
    }
}
api!{
    obs_source_inc_showing(P);obs_source_dec_showing(P);
    obs_enum_input_types(usize,*mut S)->bool;obs_enum_filter_types(usize,*mut S)->bool;obs_enum_transition_types(usize,*mut S)->bool;
    obs_transition_start(P,i32,u32,P)->bool;obs_transition_set(P,P);obs_transition_set_size(P,u32,u32);
    obs_transition_get_time(P)->f32;obs_transition_set_manual_time(P,f32);obs_transition_set_manual_torque(P,f32,f32);
    obs_sceneitem_set_order(P,i32);obs_sceneitem_set_alignment(P,u32);
    obs_source_set_muted(P,bool);obs_source_set_enabled(P,bool);obs_source_update(P,P);
    obs_source_get_output_flags(P)->u32;obs_get_source_output_flags(S)->u32;
    obs_volmeter_create(i32)->P;obs_volmeter_destroy(P);obs_volmeter_attach_source(P,P)->bool;
    obs_volmeter_add_callback(P,MeterFn,P);obs_volmeter_remove_callback(P,MeterFn,P);
    obs_add_raw_audio_callback(usize,P,MixFn,P);obs_remove_raw_audio_callback(usize,MixFn,P);
    obs_get_source_defaults(S)->P;obs_data_get_json_with_defaults(P)->S;
    obs_source_properties(P)->P;obs_properties_first(P)->P;obs_property_next(*mut P)->bool;
    obs_property_name(P)->S;obs_property_description(P)->S;obs_property_get_type(P)->i32;
    obs_property_visible(P)->bool;obs_property_enabled(P)->bool;obs_property_group_content(P)->P;
    obs_property_modified(P,P)->bool;obs_data_set_string(P,S,S);obs_data_set_int(P,S,i64);
    obs_property_list_item_disabled(P,usize)->bool;obs_property_list_format(P)->i32;obs_property_list_item_int(P,usize)->i64;obs_property_list_item_float(P,usize)->f64;
    obs_property_int_min(P)->i32;obs_property_int_max(P)->i32;obs_property_float_min(P)->f64;obs_property_float_max(P)->f64;
    obs_property_text_type(P)->i32;obs_properties_apply_settings(P,P);
    obs_wait_for_destroy_queue()->bool; obs_get_version_string()->S; obs_startup(S,S,P)->bool; obs_shutdown(); obs_add_data_path(S);
    obs_get_video_info(*mut Video)->bool;obs_get_audio_info(*mut [u32;2])->bool;
    obs_reset_video(*mut Video)->i32; obs_reset_audio(*const [u32;2])->bool;
    obs_open_module(*mut P,S,S)->i32; obs_init_module(P)->bool; obs_post_load_modules();
    obs_get_video()->P; obs_get_audio()->P; #[cfg(test)] os_gettime_ns()->u64;
    obs_register_source_s(*const Input,usize);
    obs_source_create_private(S,S,P)->P; obs_source_release(P); #[cfg(test)] obs_source_set_async_unbuffered(P,bool);
    #[cfg(test)] obs_source_output_video(P,*const VideoFrame); #[cfg(test)] obs_source_output_audio(P,*const AudioFrame);
    obs_set_output_source(u32,P);
    obs_source_media_play_pause(P,bool);obs_source_media_restart(P);
    obs_source_media_get_state(P)->i32;obs_source_media_get_duration(P)->i64;
    obs_source_media_get_time(P)->i64;obs_source_media_set_time(P,i64);
    obs_audio_monitoring_available()->bool;obs_source_set_monitoring_type(P,i32);
    obs_source_set_volume(P,f32);obs_sceneitem_remove(P);

    obs_scene_create_private(S)->P; obs_scene_get_source(P)->P; obs_scene_release(P);
    obs_scene_add(P,P)->P; obs_sceneitem_set_pos(P,*const [f32;2]);#[cfg(test)] obs_sceneitem_set_scale(P,*const [f32;2]);
    obs_sceneitem_set_bounds_type(P,i32);obs_sceneitem_set_bounds(P,*const [f32;2]);
    #[cfg(test)] obs_sceneitem_set_visible(P,bool)->bool;
    obs_source_filter_add(P,P);obs_source_filter_remove(P,P);
    #[cfg(test)] obs_data_get_array(P,S)->P; #[cfg(test)] obs_data_array_release(P);
    #[cfg(test)] obs_enum_scenes(unsafe extern "C" fn(P,P)->bool,P);
    #[cfg(test)] obs_enum_sources(unsafe extern "C" fn(P,P)->bool,P);
    #[cfg(test)] obs_source_remove(P);
    #[cfg(test)] obs_load_sources(P,unsafe extern "C" fn(P,P),P); #[cfg(test)] obs_save_source(P)->P; #[cfg(test)] obs_data_get_json(P)->S;
    obs_data_create_from_json(S)->P; obs_data_release(P);obs_get_output_flags(S)->u32;
    #[cfg(test)] obs_add_raw_video_callback(*const Scale,FrameFn,P);#[cfg(test)] obs_remove_raw_video_callback(FrameFn,P);
    obs_view_create()->P;obs_view_destroy(P);obs_view_set_source(P,u32,P);obs_view_add2(P,*mut Video)->P;obs_view_remove(P);
    obs_register_output_s(*const ViewOutput,usize);
    obs_output_begin_data_capture(P,u32)->bool;obs_output_end_data_capture(P);
    obs_output_set_media(P,P,P);obs_output_set_video_conversion(P,*const Scale);
    obs_get_source_properties(S)->P; obs_properties_get(P,S)->P;
    obs_property_list_item_count(P)->usize;obs_property_list_item_name(P,usize)->S;
    obs_property_list_item_string(P,usize)->S;obs_properties_destroy(P);
    obs_get_latest_input_type_id(S)->S;
    obs_output_create(S,S,P,P)->P;obs_output_start(P)->bool;obs_output_stop(P);obs_output_force_stop(P);
    obs_output_active(P)->bool;obs_output_release(P);obs_output_get_last_error(P)->S;
    obs_output_pause(P,bool)->bool;obs_output_paused(P)->bool;
    obs_output_get_total_frames(P)->i32;obs_output_get_frames_dropped(P)->i32;
    obs_output_set_video_encoder(P,P);obs_output_set_audio_encoder(P,P,usize);
    obs_video_encoder_create(S,S,P,P)->P;obs_audio_encoder_create(S,S,P,usize,P)->P;
    obs_encoder_set_video(P,P);obs_encoder_set_audio(P,P);obs_encoder_release(P);
    obs_output_set_service(P,P);obs_service_create(S,S,P,P)->P;obs_service_release(P);
    obs_source_get_width(P)->u32;obs_source_get_height(P)->u32;
    obs_source_get_display_name(S)->S;obs_get_active_fps()->f64;
}
struct Data<'a>(&'a Api,P);
impl Drop for Data<'_>{fn drop(&mut self){unsafe{(self.0.obs_data_release)(self.1)}}}
impl Api{
    fn options(&self,id:&str,property:&CStr)->Vec<(String,String)>{unsafe{
        let a=self;
        let props=(a.obs_get_source_properties)(string(id).as_ptr());if props.is_null(){return vec![]}
        let list=(a.obs_properties_get)(props,property.as_ptr());
        let mut out=vec![];
        if !list.is_null(){for k in 0..(a.obs_property_list_item_count)(list){
            let value=text((a.obs_property_list_item_string)(list,k));let label=text((a.obs_property_list_item_name)(list,k));
            if !value.is_empty()&&!label.is_empty(){out.push((label,value));}
        }}
        (a.obs_properties_destroy)(props);out
    }}
    fn data(&self,v:serde_json::Value)->Data<'_>{unsafe{Data(self,(self.obs_data_create_from_json)(string(&v.to_string()).as_ptr()))}}
    unsafe fn load(&self,module:&crate::modules::Module)->Result<(),&'static str>{
        if module.needs_desktop(){return Err("OBS completo")}
        let mut m=nil();
        let code=(self.obs_open_module)(&mut m,path(&module.binary).as_ptr(),path(&module.data).as_ptr());
        if code!=0||m.is_null(){return Err("No se pudo abrir")}
        if !(self.obs_init_module)(m){return Err("No disponible en este equipo")}
        Ok(())
    }
    unsafe fn source(&self,id:&str,display:&str,v:serde_json::Value)->Result<P,String>{
        let id=string(id);let data=self.data(v);
        if (self.obs_source_get_display_name)(id.as_ptr()).is_null(){return Err(format!("Fuente no disponible · {display}"))}
        let p=(self.obs_source_create_private)(id.as_ptr(),string(display).as_ptr(),data.1);
        if p.is_null(){return Err(format!("No se pudo crear {display}"))}
        Ok(p)
    }
    unsafe fn latest(&self,id:&str)->String{
        let found=text((self.obs_get_latest_input_type_id)(string(id).as_ptr()));
        if found.is_empty(){id.into()}else{found}
    }
}
use serde_json::json;
struct Receiver { width:usize,height:usize,pixels: Mutex<Option<Frame>>,remaining:std::sync::atomic::AtomicU32 }
impl Receiver{
    #[cfg(test)]fn new()->Box<Self>{Self::sized(W,H)}
    fn sized(width:usize,height:usize)->Box<Self>{Box::new(Self{width,height,pixels:Mutex::new(None),remaining:u32::MAX.into()})}
    fn ptr(&self)->P{self as *const _ as P}
    fn take(&self)->Option<Frame>{self.pixels.lock().ok()?.take()}
}
const RGB:Scale=Scale{format:8,width:W as u32,height:H as u32,range:2,space:3};
// Pack the unmodified OBS monitor pixels into egui's RGB buffer in one pass.
#[cfg(target_arch="x86_64")]
#[target_feature(enable="ssse3")]
unsafe fn pack(src:*const u8,dest:*mut u8,count:usize){
    use std::arch::x86_64::*;
    let shuffle=_mm_setr_epi8(2,1,0,6,5,4,10,9,8,14,13,12,-1,-1,-1,-1);
    for i in (0..count).step_by(16){
        let mut p=src.add(i*4);
        let mut take=||{let v=_mm_shuffle_epi8(_mm_loadu_si128(p.cast()),shuffle);p=p.add(16);v};
        let (a,b,c,d)=(take(),take(),take(),take());
        let dst=dest.add(i*3);
        _mm_storeu_si128(dst.cast(),_mm_or_si128(a,_mm_slli_si128::<12>(b)));
        _mm_storeu_si128(dst.add(16).cast(),_mm_or_si128(_mm_srli_si128::<4>(b),_mm_slli_si128::<8>(c)));
        _mm_storeu_si128(dst.add(32).cast(),_mm_or_si128(_mm_srli_si128::<8>(c),_mm_slli_si128::<4>(d)));
    }
}
unsafe extern "C" fn receive(data:P,frame:*const Raw){
    if data.is_null()||frame.is_null(){return}
    let out=&*(data as *const Receiver);
    use std::sync::atomic::Ordering::Relaxed;
    let remaining=out.remaining.load(Relaxed);
    if remaining==0{return}
    if remaining!=u32::MAX {let _=out.remaining.compare_exchange(remaining,remaining-1,Relaxed,Relaxed);}
    let f=&*frame;let stride=f.stride[0] as usize;
    let (w,h)=(out.width,out.height);
    if stride<w*4||f.planes[0].is_null(){return}
    let mut v=vec![0u8;w*h*3];
    for y in 0..h{
        let ptr=(f.planes[0] as *const u8).add(y*stride);
        #[cfg(target_arch="x86_64")]
        if w%16==0&&std::is_x86_feature_detected!("ssse3"){pack(ptr,v.as_mut_ptr().add(y*w*3),w);continue;}
        let row=std::slice::from_raw_parts(ptr,w*4);
        for (bgr,rgb) in row.chunks_exact(4).zip(v[y*w*3..(y+1)*w*3].chunks_exact_mut(3)){
            rgb[0]=bgr[2];rgb[1]=bgr[1];rgb[2]=bgr[0];
        }
    }
    if let Ok(mut p)=out.pixels.lock(){*p=Some(Arc::new(v));}
}

// Keep the installed runtime's dependency directory in scope only while loading its modules.
#[cfg(windows)]
#[link(name="kernel32")]
unsafe extern "system" { fn SetDllDirectoryW(path:*const u16)->i32; fn GetDllDirectoryW(len:u32,path:*mut u16)->u32; }
struct LoadPath(Vec<u16>);
impl LoadPath{
    fn enter(bin:&Path)->Self{
        let mut old=vec![0u16;32768];
        #[cfg(windows)]unsafe{
            use std::os::windows::ffi::OsStrExt;
            let n=GetDllDirectoryW(old.len() as u32,old.as_mut_ptr()) as usize;old.truncate(n.min(32767)+1);
            let path:Vec<u16>=bin.as_os_str().encode_wide().chain([0]).collect();
            SetDllDirectoryW(path.as_ptr());
        }
        Self(old)
    }
}
impl Drop for LoadPath{fn drop(&mut self){#[cfg(windows)]unsafe{
    SetDllDirectoryW(if self.0.len()>1{self.0.as_ptr()}else{std::ptr::null()});
}}}
fn check_version(version:&str)->Result<(),String>{
    let major=version.split('.').next().and_then(|n|n.parse::<u32>().ok()).unwrap_or(0);
    if major<31 {return Err(format!("Tenés OBS {version}. Actualizá a OBS Studio 31 o posterior para usar PAMPA."))}
    Ok(())
}
#[derive(Clone)]
pub struct Plugin {pub name:String,pub origin:&'static str,pub status:&'static str}
struct Core{api:Api,root:PathBuf,version:String,plugins:Vec<String>,modules:Vec<Plugin>,settings:Settings}
impl Core {
    unsafe fn init(settings:Settings)->Result<Self,String>{
        let root=std::env::var_os("PAMPA_OBS_DIR").map(PathBuf::from).unwrap_or_else(||PathBuf::from(r"C:\Program Files\obs-studio"));
        let bin=root.join("bin/64bit");
        let binary=bin.join("obs.dll");
        if !binary.is_file(){return Err("No encontramos OBS Studio de 64 bits. Instalá la versión 31 o posterior y volvé a abrir PAMPA.".into());}
        let _load_path=LoadPath::enter(&bin);
        let api=Api::open(&binary)?;
        let version=text((api.obs_get_version_string)());
        let plugin_dir=crate::studio::portable_root().join("config/obs-studio/plugin_config");
        std::fs::create_dir_all(&plugin_dir).map_err(|_|"No se pudo crear la carpeta privada de PAMPA.")?;
        let plugin_path=path(&plugin_dir);
        if !(api.obs_startup)(c"es-ES".as_ptr(),plugin_path.as_ptr(),nil()){return Err("No se pudo iniciar libobs".into())}
        let mut core=Self{api,root,version,plugins:vec![],modules:vec![],settings};
        let a=&core.api;
        (a.obs_add_data_path)(path(&core.root.join("data/libobs/")).as_ptr());
        let gfx=path(&bin.join("libobs-d3d11.dll"));
        let mut video=Video{graphics:gfx.as_ptr(),fps:settings.fps,den:1,bw:settings.width,bh:settings.height,
            width:settings.width,height:settings.height,format:2,adapter:0,gpu:true,space:2,range:1,scale:2};
        let rc=(a.obs_reset_video)(&mut video);
        if rc!=0{return Err(format!("OBS no pudo iniciar el video · {rc}"))}
        if !(a.obs_reset_audio)(&[settings.rate,2]){return Err("OBS no pudo iniciar el audio".into())}
        let mut actual:Video=std::mem::zeroed();
        let mut audio=[0u32;2];
        if !(a.obs_get_video_info)(&mut actual)||!(a.obs_get_audio_info)(&mut audio)
            || (actual.width,actual.height,actual.fps,actual.den)!=(settings.width,settings.height,settings.fps,1)
            ||audio!=[settings.rate,2]{return Err("OBS no pudo aplicar los ajustes de imagen o sonido.".into());}
        for module in crate::modules::installed(&core.root){
            let status=match a.load(&module){
                Ok(())=>{core.plugins.push(module.name.clone());"Cargado"},
                Err(reason)=>reason,
            };
            core.modules.push(Plugin{name:module.name,origin:module.origin,status});
        }
        (a.obs_post_load_modules)();
        live::register_watch(a);
        let source=Input{id:c"pampa_frame".as_ptr(),kind:0,flags:7,name,create,destroy,zero:[0;120]};
        (a.obs_register_source_s)(&source,std::mem::offset_of!(Input,zero));
        let tap=ViewOutput{id:c"pampa_preview".as_ptr(),flags:1,name,create:tap_create,
            destroy:tap_free,start:tap_start,stop:tap_stop,video:tap_video,unused:[0;32]};
        (a.obs_register_output_s)(&tap,std::mem::offset_of!(ViewOutput,unused)+2*std::mem::size_of::<usize>());
        Ok(core)
    }
}
impl Drop for Core{fn drop(&mut self){unsafe{(self.api.obs_wait_for_destroy_queue)();(self.api.obs_shutdown)()}}}

#[derive(Clone,Serialize,Deserialize,PartialEq,Debug)]
#[serde(default)]
pub struct Look {
    pub brightness:f64,pub contrast:f64,pub saturation:f64,pub key:bool,pub similarity:i32,
    pub pip:bool,pub x:f32,pub y:f32,pub scale:f32,
}
impl Default for Look{
    fn default()->Self{Self{brightness:0.,contrast:0.,saturation:0.,key:false,similarity:400,pip:true,x:-1.,y:-1.,scale:0.3}}
}
#[cfg(test)]
struct Layer{
    source:P,item:P,filters:Vec<P>,last:Option<Frame>,style:Option<Look>,mode:u8,visible:bool
}
#[cfg(test)]
impl Layer{
    unsafe fn new(api:&Api,scene:P,n:usize)->Result<Self,String>{
        let source=api.source("pampa_frame",&format!("PAMPA fuente {n}"),json!({}))?;
        (api.obs_source_set_async_unbuffered)(source,true);
        let item=(api.obs_scene_add)(scene,source);
        if item.is_null(){(api.obs_source_release)(source);return Err("OBS no pudo crear la capa.".into())}
        if n!=0{(api.obs_sceneitem_set_visible)(item,false);}
        Ok(Self{source,item,filters:vec![],last:None,style:None,mode:0,visible:n==0})
    }
    unsafe fn update(&mut self,a:&Api,image:&Frame,look:&Look,mode:u8,slot:usize,ts:u64,ratio:f32){
        if !self.visible {(a.obs_sceneitem_set_visible)(self.item,true);self.visible=true;}
        if self.style.as_ref()!=Some(look)||self.mode!=mode{
            for f in self.filters.drain(..){(a.obs_source_filter_remove)(self.source,f);(a.obs_source_release)(f);}
            let mut attach=|id:&str,title:&str,v|if let Ok(f)=a.source(id,title,v){
                (a.obs_source_filter_add)(self.source,f);self.filters.push(f);
            };
            if look.key{attach("chroma_key_filter_v2","Croma",json!({"key_color_type":"green","similarity":look.similarity.clamp(1,1000),"smoothness":80,"spill":100}));}
            if look.contrast!=0.||look.brightness!=0.||look.saturation!=0.{
                attach("color_filter_v2","Color",json!({"contrast":look.contrast.clamp(-1.,1.),"brightness":look.brightness.clamp(-1.,1.),"saturation":look.saturation.clamp(-1.,2.)}));
            }
            let size=if mode==1&&look.pip{look.scale.clamp(0.1,1.)}else{1.};
            let mut pos=[0.,0.];
            if mode==2{pos[1]=-(slot as f32)*140.;}
            if mode==1&&look.pip{
                let dx=W as f32*(1.-size);let dy=H as f32*(1.-size);
                pos[0]=if look.x<0.{if slot%2==0{(dx-30.).max(0.)}else{30f32.min(dx)}}else{look.x.clamp(0.,1.)*dx};
                pos[1]=if look.y<0.{if slot<2{30f32.min(dy)}else{(dy-30.).max(0.)}}else{look.y.clamp(0.,1.)*dy};
            }
            (a.obs_sceneitem_set_pos)(self.item,&[pos[0]*ratio,pos[1]*ratio]);(a.obs_sceneitem_set_scale)(self.item,&[size*ratio,size*ratio]);
            self.style=Some(look.clone());self.mode=mode;self.last=None;
        }
        if self.last.as_ref().is_some_and(|v|Arc::ptr_eq(v,image)){return}
        let mut rgba=vec![0u8;W*H*4];
        for (rgb,dst) in image.chunks_exact(3).zip(rgba.chunks_exact_mut(4)){
            dst[..3].copy_from_slice(rgb);dst[3]=if mode==2&&rgb==[0,0,0]{0}else{255};
        }
        let mut f:VideoFrame=std::mem::zeroed();
        f.planes[0]=rgba.as_mut_ptr().cast();f.stride[0]=W as u32*4;f.width=W as u32;f.height=H as u32;
        f.ts=ts;f.format=6;f.full=true;
        (a.obs_source_output_video)(self.source,&f);self.last=Some(image.clone());
    }
    unsafe fn hide(&mut self,a:&Api){
        if self.visible{(a.obs_sceneitem_set_visible)(self.item,false);self.visible=false;self.last=None;}
    }
}
pub enum Mode<'a>{File(&'a Path),Stream(&'a str,&'a str),Virtual}
pub struct Output{p:P,pub since:Instant,paused_total:Duration,paused_at:Option<Instant>,pub file:Option<PathBuf>}
impl Output{
    pub fn elapsed(&self)->f64{self.paused_at.unwrap_or_else(Instant::now).duration_since(self.since).saturating_sub(self.paused_total).as_secs_f64()}
}
pub struct Engine{
    picker:Option<properties::Worker>,
    live:Option<live::Graph>, pub preview:Option<Frame>,
    core:Core,
    #[cfg(test)]scene:P,
    #[cfg(test)]layers:Vec<Layer>,
    #[cfg(test)]rx:Box<Receiver>,
    #[cfg(test)]callback:bool,
    pub rec:Option<Output>,pub stream:Option<Output>,pub virtual_cam:Option<Output>,
    pub bitrate:i32,pub quality:i32,pub rendered:Option<Frame>,
    #[cfg(test)]last_audio:u64,
    #[cfg(test)]last_refresh:u64,
}
impl Engine{
    pub fn with_settings(settings:Settings)->Result<Self,String>{unsafe{
        let core=Core::init(settings)?;
        Ok(Self{picker:None,live:None,preview:None,rec:None,stream:None,virtual_cam:None,
            bitrate:4500,quality:20,rendered:None,core,
            #[cfg(test)]scene:nil(),#[cfg(test)]layers:vec![],
            #[cfg(test)]rx:Receiver::new(),#[cfg(test)]callback:false,
            #[cfg(test)]last_audio:0,#[cfg(test)]last_refresh:0})
    }}
    #[cfg(test)]
    fn test_signal(&mut self)->Result<(),String>{unsafe{
        let a=&self.core.api;
        self.scene=(a.obs_scene_create_private)(c"Señal de prueba".as_ptr());
        if self.scene.is_null(){return Err("OBS no pudo preparar la prueba.".into());}
        for k in 0..5{self.layers.push(Layer::new(a,self.scene,k)?);}
        (a.obs_set_output_source)(0,(a.obs_scene_get_source)(self.scene));
        (a.obs_add_raw_video_callback)(&RGB,receive,self.rx.ptr());self.callback=true;Ok(())
    }}
    pub fn version(&self)->&str{&self.core.version}
    pub fn settings(&self)->Settings{self.core.settings}
    pub fn modules(&self)->&[Plugin]{&self.core.modules}
    pub fn plugins(&self)->&[String]{&self.core.plugins}
    pub fn fps(&self)->f64{unsafe{(self.core.api.obs_get_active_fps)()}}
    pub fn paused(&self)->bool{self.rec.as_ref().is_some_and(|r|unsafe{(self.core.api.obs_output_paused)(r.p)})}
    pub fn pause(&mut self)->bool{unsafe{
        let pause=!self.paused();
        if let Some(r)=&mut self.rec && (self.core.api.obs_output_pause)(r.p,pause){
            if pause{r.paused_at=Some(Instant::now())}else if let Some(t)=r.paused_at.take(){r.paused_total+=t.elapsed();}
            return true
        }
        false
    }}
    pub fn dropped(&self)->usize{unsafe{[&self.rec,&self.stream].into_iter().flatten().map(|o|(self.core.api.obs_output_get_frames_dropped)(o.p).max(0) as usize).sum()}}
    pub fn busy(&self)->bool{self.rec.is_some()||self.stream.is_some()||self.virtual_cam.is_some()}
    pub fn devices(&self)->Vec<(String,String,bool)>{
        let _com=DeviceThread::enter();
        let mut found=Vec::new();
        for (id,property,video) in [("dshow_input",c"video_device_id",true),("wasapi_input_capture",c"device_id",false)]{
            let id=unsafe{self.core.api.latest(id)};
            found.extend(self.core.api.options(&id,property).into_iter().map(|(name,key)|(name,key,video)));
        }
        crate::devices::supplement(&mut found);
        found
    }
    pub fn monitor(&mut self,on:bool)->bool{unsafe{
        let a=&self.core.api;
        if on && !(a.obs_audio_monitoring_available)(){return false}
        // Monitoring follows the actual sources in the live graph.
        true
    }}
    #[cfg(test)]
    pub fn push(&mut self,base:&Frame,look:&Look,layers:[Option<(&Frame,&Look,bool)>;4],pcm:&[u8]){unsafe{
        let a=&self.core.api;
        let now=(a.os_gettime_ns)();
        // A newly activated asynchronous source may be ready several frames after
        // its first upload. Keep polling static inputs at low frequency as well.
        let changed=|l:&Layer,f:&Frame,s:&Look,m:u8|!l.visible||l.mode!=m||l.style.as_ref()!=Some(s)||l.last.as_ref().is_none_or(|prev|!Arc::ptr_eq(prev,f));
        if self.rendered.is_none()||changed(&self.layers[0],base,look,0)||layers.iter().enumerate().any(|(k,src)|{
            let l=&self.layers[k+1];
            match *src{Some((f,s,t))=>changed(l,f,s,if t{2}else{1}),None=>l.visible}
        }){
            self.rx.remaining.store(10,std::sync::atomic::Ordering::Relaxed);
            self.last_refresh=now;
        }else if now.saturating_sub(self.last_refresh)>=500_000_000{
            self.rx.remaining.store(1,std::sync::atomic::Ordering::Relaxed);
            self.last_refresh=now;
        }
        let ratio=self.core.settings.width as f32/W as f32;
        self.layers[0].update(a,base,look,0,0,now,ratio);
        for (i,v) in layers.into_iter().enumerate(){
            if let Some((f,l,title))=v{self.layers[i+1].update(a,f,l,if title{2}else{1},i,now,ratio);}
            else{self.layers[i+1].hide(a);}
        }
        if pcm.len()>=4{
            if self.last_audio==0||self.last_audio.abs_diff(now)>200_000_000{self.last_audio=now;}
            let mut audio=AudioFrame{planes:[nil();8],frames:(pcm.len()/4) as u32,speakers:2,format:2,rate:self.core.settings.rate,ts:self.last_audio};
            audio.planes[0]=pcm.as_ptr() as P;
            (a.obs_source_output_audio)(self.layers[0].source,&audio);
            self.last_audio+=audio.frames as u64*1_000_000_000/self.core.settings.rate as u64;
        }
        if let Some(frame)=self.rx.take()&&self.rendered.as_ref()!=Some(&frame){self.rendered=Some(frame);}
    }}
    pub fn start(&mut self,mode:Mode<'_>)->Result<(),String>{unsafe{
        let a=&self.core.api;
        let (id,name,output,settings)=match mode{
            Mode::File(p)=>{
                if p.exists(){return Err("Elegí un archivo nuevo para no sobrescribir el anterior.".into())}
                (c"mp4_output",c"PAMPA MP4",&mut self.rec,json!({"path":p.to_string_lossy(),"allow_overwrite":false}))
            }
            Mode::Stream(..)=>(c"rtmp_output",c"PAMPA RTMP",&mut self.stream,json!({})),
            Mode::Virtual=>(c"virtualcam_output",c"PAMPA Virtual",&mut self.virtual_cam,json!({})),
        };
        if output.is_some(){return Err("Esta salida ya está activa.".into())}
        if (a.obs_get_output_flags)(id.as_ptr())==0{return Err("El módulo de salida no está disponible en OBS.".into())}
        let params=a.data(settings);
        let p=(a.obs_output_create)(id.as_ptr(),name.as_ptr(),params.1,nil());
        if p.is_null(){return Err("OBS no pudo crear la salida.".into())}
        if !matches!(mode,Mode::Virtual){
            let mut enc=json!({"preset":"ultrafast","tune":"zerolatency","profile":"high","keyint_sec":2,"bitrate":self.bitrate,"rate_control":"CBR","x264opts":"threads=3"});
            if matches!(mode,Mode::File(_)){enc["rate_control"]=json!("CRF");enc["crf"]=json!(self.quality);}
            let vdata=a.data(enc);let adata=a.data(json!({"bitrate":160}));
            let v=(a.obs_video_encoder_create)(c"obs_x264".as_ptr(),name.as_ptr(),vdata.1,nil());
            let au=(a.obs_audio_encoder_create)(c"ffmpeg_aac".as_ptr(),name.as_ptr(),adata.1,0,nil());
            if v.is_null()||au.is_null(){
                if !v.is_null(){(a.obs_encoder_release)(v)}if !au.is_null(){(a.obs_encoder_release)(au)}
                (a.obs_output_release)(p);return Err("Falta el codificador x264 o AAC de OBS.".into())
            }
            (a.obs_encoder_set_video)(v,(a.obs_get_video)());(a.obs_encoder_set_audio)(au,(a.obs_get_audio)());
            (a.obs_output_set_video_encoder)(p,v);(a.obs_output_set_audio_encoder)(p,au,0);
            (a.obs_encoder_release)(v);(a.obs_encoder_release)(au);
            if let Mode::Stream(server,key)=mode{
                let conf=a.data(json!({"server":server,"key":key}));
                let svc=(a.obs_service_create)(c"rtmp_custom".as_ptr(),c"PAMPA destino".as_ptr(),conf.1,nil());
                if svc.is_null(){(a.obs_output_release)(p);return Err("OBS no pudo crear el destino RTMP.".into())}
                (a.obs_output_set_service)(p,svc);(a.obs_service_release)(svc);
            }
        }
        if !(a.obs_output_start)(p){
            let reason=if matches!(mode,Mode::Stream(..)){String::new()}else{text((a.obs_output_get_last_error)(p))};
            (a.obs_output_release)(p);return Err(format!("OBS no pudo iniciar la salida. {reason}"))
        }
        *output=Some(Output{p,since:Instant::now(),paused_total:Duration::ZERO,paused_at:None,file:if let Mode::File(p)=mode{Some(p.into())}else{None}});
        Ok(())
    }}
    pub fn error(&mut self)->Option<String>{unsafe{
        let a=&self.core.api;
        for (out,label) in [(&mut self.rec,"la grabación"),(&mut self.stream,"la transmisión"),(&mut self.virtual_cam,"la cámara virtual")]{
            if let Some(o)=out && o.since.elapsed()>Duration::from_secs(4)&&!(a.obs_output_active)(o.p){
                let v=out.take().unwrap();(a.obs_output_release)(v.p);
                return Some(format!("OBS detuvo {label}. Revisá el destino o el dispositivo."))
            }
        }None
    }}
    pub fn stop(&mut self,id:usize)->bool{unsafe{
        let Some(o)=(match id{0=>self.rec.take(),1=>self.stream.take(),_=>self.virtual_cam.take()})else{return false};
        let a=&self.core.api;
        if o.paused_at.is_some(){(a.obs_output_pause)(o.p,false);}
        (a.obs_output_stop)(o.p);
        let start=Instant::now();
        #[cfg(test)]let silence=vec![0u8;self.core.settings.audio_frames(0)*4];
        while (a.obs_output_active)(o.p)&&start.elapsed()<Duration::from_secs(5){
            #[cfg(test)]if !self.layers.is_empty()&&self.live.is_none(){
                let frames=self.core.settings.audio_frames(0);
                let mut audio=AudioFrame{planes:[nil();8],frames:frames as u32,speakers:2,format:2,rate:self.core.settings.rate,ts:self.last_audio};
                audio.planes[0]=silence.as_ptr() as P;
                (a.obs_source_output_audio)(self.layers[0].source,&audio);
                self.last_audio+=self.core.settings.interval().as_nanos() as u64;
            }
            thread::sleep(self.core.settings.interval());
        }
        let stopped=!(a.obs_output_active)(o.p);
        if !stopped{(a.obs_output_force_stop)(o.p);}
        let frames=(a.obs_output_get_total_frames)(o.p);
        let ok=text((a.obs_output_get_last_error)(o.p)).is_empty();
        (a.obs_output_release)(o.p);
        if let Some(file)=o.file {
            if !ok || frames==0{return false}
            for _ in 0..30 {
                if stopped && file.metadata().is_ok_and(|m|m.len()>1000){return true}
                thread::sleep(self.core.settings.interval());
            }
            return false;
        }
        stopped&&ok
    }}
}
impl Drop for Engine{
    fn drop(&mut self){unsafe{
        // Drain device jobs before destroying sources, shutting down libobs or unloading plugins.
        drop(self.picker.take());
        for id in 0..3{self.stop(id);}
        self.reset_live();
        let a=&self.core.api;
        #[cfg(test)] if self.callback{(a.obs_remove_raw_video_callback)(receive,self.rx.ptr());}
        (a.obs_set_output_source)(0,nil());
        #[cfg(test)] if !self.scene.is_null(){(a.obs_scene_release)(self.scene);}
        #[cfg(test)] for l in self.layers.drain(..){
            for f in l.filters{(a.obs_source_release)(f);}
            (a.obs_source_release)(l.source);
        }
    }}
}

#[cfg(test)]
mod checks{
    use super::*;
    #[test] #[ignore]
    fn native_pipeline(){
        let dir=std::env::current_dir().unwrap().join("target");
        let file=dir.join(format!("native-{}.mp4",std::process::id()));
        let mut obs=Engine::with_settings(Settings::default()).unwrap();
        obs.test_signal().unwrap();
        let b=art::solid([190,63,27]);let layer=art::solid([10,200,95]);let style=Look::default();
        let mut pcm=vec![0u8;crate::media::SAMPLES*2];
        for (i,s) in pcm.chunks_exact_mut(4).enumerate(){let sample=((i as f32*std::f32::consts::TAU/120.).sin()*12000.) as i16;
            s[..2].copy_from_slice(&sample.to_le_bytes());s[2..].copy_from_slice(&sample.to_le_bytes());}
        for k in 0..90{
            obs.push(&b,&style,[Some((&layer,&style,false)),None,None,None],&pcm);
            if k==12 {obs.start(Mode::File(&file)).unwrap();}
            if k==40 || k==52 {assert!(obs.pause());}
            thread::sleep(FRAME_TIME);
        }
        let ok=obs.stop(0);
        eprintln!("native result={ok} file={} fps={}",file.display(),obs.fps());
        let frame=obs.rendered.as_ref().expect("OBS sin imagen");
        let pixel=(75*W+980)*3;
        eprintln!("pixels {:?}, {:?}",&frame[..3],&frame[pixel..pixel+3]);
        assert!(frame[0]>150&&frame[pixel+1]>150);
        assert!(ok && file.metadata().unwrap().len()>1000);
        assert!((obs.fps()-30.).abs()<2.);
        let mut p=crate::desk::Project::blank();
        p.sources[0]=crate::desk::Source::new("Prueba",crate::desk::Kind::File(file.to_string_lossy().into_owned()));
        let mut desk=crate::desk::Desk::new(p).unwrap();desk.engine=Some(obs);
        let mut video=false;let mut sound=false;
        for _ in 0..120{
            desk.pump();
            let offset=desk.output.len()/2;
            let pixel=&desk.output[offset..offset+3];
            video|=pixel[0]>130&&pixel[1]<110&&pixel[2]<80;
            sound|=desk.feeds[0].meters[0]>0.02;
            if video&&sound{break}
            thread::sleep(FRAME_TIME);
        }
        let duration=desk.feeds[0].player.as_ref().unwrap().duration;
        assert!(video&&sound&&duration>1.,"video={video} audio={sound} duración={duration}");
        drop(desk);
        std::fs::remove_file(file).unwrap();
    }
}

#[cfg(test)]
mod probe{
    use super::*;
    #[test] fn minimum_obs_version(){assert!(check_version("30.2.1").is_err());assert!(check_version("31.0.0").is_ok());assert!(check_version("34.0.0").is_ok());}
    #[test] #[ignore]
    fn native_collection_roundtrip(){unsafe{
        struct Saved<'a>{api:&'a Api, rows:Vec<serde_json::Value>}
        unsafe extern "C" fn save_one(context:P,source:P){
            let state=&mut *context.cast::<Saved<'_>>();
            let a=state.api;
            let data=Data(a,(a.obs_save_source)(source));
            let bytes=text((a.obs_data_get_json)(data.1));
            if let Ok(row)=serde_json::from_str(&bytes){state.rows.push(row);}
        }
        let mut desk=crate::desk::Desk::new(crate::desk::Project::blank()).unwrap();
        desk.add(crate::desk::Source::new("Azul",crate::desk::Kind::Matte([35,62,219]))).unwrap();
        desk.p.sources[1].gain=0.75;
        desk.cut();desk.overlay(0,2);desk.remember("Apertura".into());
        let mut doc=crate::collection::encode(&desk.p,"Colección de prueba",Path::new("target"),Settings::default()).unwrap();
        let core=Core::init(Settings::default()).unwrap();
        let a=&core.api;
        let mut saved=Saved{api:a,rows:vec![]};
        let data=a.data(doc.clone());
        let sources=(a.obs_data_get_array)(data.1,c"sources".as_ptr());
        assert!(!sources.is_null());
        (a.obs_load_sources)(sources,save_one,(&mut saved as *mut Saved).cast());
        (a.obs_data_array_release)(sources);
        // The main OBS canvas retains public scenes. Detach them in the same
        // order as a collection close before releasing the test engine.
        unsafe extern "C" fn detach(context:P,source:P)->bool{
            let api=&*context.cast::<Api>();
            (api.obs_source_remove)(source);
            true
        }
        let context=std::ptr::from_ref(a).cast_mut().cast();
        (a.obs_enum_scenes)(detach,context);
        (a.obs_enum_sources)(detach,context);
        while (a.obs_wait_for_destroy_queue)() {}
        assert_eq!(saved.rows.len(),5);
        let native=saved.rows.iter().find(|s|s["name"]=="Apertura").unwrap();
        assert_eq!(native["settings"]["items"].as_array().unwrap().len(),2);
        doc["sources"]=json!(saved.rows);
        let file=Path::new("target/native-collection.json");
        crate::studio::replace_file(file,&serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
        let (loaded,name)=crate::collection::read(file).unwrap();
        assert_eq!(name,"Colección de prueba");
        assert_eq!(loaded.sources.len(),2);
        assert_eq!(loaded.scenes.len(),1);
        assert_eq!(loaded.program,1);
        assert_eq!(loaded.preview,0);
        assert_eq!(loaded.overlays,[None,None,Some(0),None]);
        assert_eq!(loaded.sources[1].gain,0.75);
        eprintln!("PAMPA → libobs {} → PAMPA: 2 fuentes, 3 escenas, programa y capa 3 verificados.",core.version);
    }}
    #[test] #[ignore]
    fn device_picker(){
        let e=Engine::with_settings(Settings::default()).unwrap();
        let labels=|list:Vec<(String,String,bool)>|list.into_iter().map(|(label,_,cam)|(label,cam)).collect::<Vec<_>>();
        eprintln!("Selector de dispositivos {:?}",labels(e.devices()));
        let mut graph=live::test_scan(&e);
        assert_eq!(e.devices(),graph);
        eprintln!("Detección en segundo plano {:?}",labels(std::mem::take(&mut graph)));
    }
    #[test] #[ignore]
    fn installed_core(){unsafe{
        let core=Core::init(Settings{width:1280,height:720,fps:25,rate:44100}).unwrap();
        eprintln!("Perfil real {:?}, conexiones {}",core.settings,core.modules.len());
        for row in &core.modules{eprintln!("{}  {}  {}",row.name,row.origin,row.status);}
        assert!(core.plugins.iter().any(|id|id=="image-source"));
        eprintln!("Motor {} · {:?}",core.version,core.plugins);
        let a=&core.api;
        let s=a.source("pampa_frame","Prueba",json!({})).unwrap();
        (a.obs_source_release)(s);
        for o in ["mp4_output","rtmp_output","replay_buffer","virtualcam_output"]{
            eprintln!("Salida {o} = {}",(a.obs_get_output_flags)(string(o).as_ptr()));
        }
        assert!(core.plugins.iter().any(|p|p=="obs-outputs"));
    }}
}
