#![cfg_attr(all(windows,not(test)), windows_subsystem="windows")]
#[cfg(test)]mod filter_tests;
mod devices; mod practice; mod collection; mod modules; mod art; mod desk; mod media; mod obs; mod studio;
use eframe::egui::{self as eg,*,Color32 as C};
use std::{sync::Arc,path::PathBuf,time::{Duration,Instant}};
use desk::*;

const PRODUCT:&str="PAMPA Streaming Software";
const EXPANSION:&str="Producción Audiovisual Multicámara de Plataforma Abierta";
const NOTICE:&str="PAMPA Streaming Software usa libobs, el motor de código abierto de OBS Studio, para la captura, la mezcla, la grabación y la transmisión. PAMPA es un proyecto independiente y no está afiliado al OBS Project ni avalado por él. OBS y OBS Studio son marcas registradas de Wizards of OBS LLC.";

const BASE:C=C::from_rgb(20,23,29);
const PANEL:C=C::from_rgb(31,35,43);
const CONTROL:C=C::from_rgb(44,49,59);
const LINE:C=C::from_rgb(59,65,75);
const SOFT:C=C::from_rgb(161,172,187);
const INK:C=C::from_rgb(237,242,249);
const TEAL:C=C::from_rgb(68,209,202);
const PREVIEW:C=C::from_rgb(104,199,248);
const PROGRAM:C=C::from_rgb(153,61,123);
const RED:C=C::from_rgb(244,82,91);
const EFFECTS:[&str;4]=["Fundido","Zoom","Barrido","Deslizar"];
fn r(x:f32,y:f32,w:f32,h:f32)->Rect{Rect::from_min_size(pos2(x,y),vec2(w.max(1.),h.max(1.)))}
fn c(r:Rect)->Pos2{r.center()}
fn fill(ui:&Ui,rect:Rect,radius:u8,color:C){ui.painter().rect_filled(rect,radius,color);}
fn border(ui:&Ui,rect:Rect,rad:u8,clr:C){ui.painter().rect_stroke(rect,rad,Stroke::new(1.,clr),StrokeKind::Inside);}
fn line(ui:&Ui,a:Pos2,b:Pos2,w:f32,clr:C){ui.painter().line_segment([a,b],Stroke::new(w,clr));}
fn font(size:f32,bold:bool)->FontId{if bold{FontId::new(size,FontFamily::Name("strong".into()))}else{FontId::proportional(size)}}
fn txt(ui:&Ui,rect:Rect,align:Align2,s:&str,size:f32,bold:bool,clr:C){
    let p=match align {Align2::LEFT_CENTER=>rect.left_center(),Align2::RIGHT_CENTER=>rect.right_center(),_=>rect.center()};
    ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())).text(p,align,s,font(size,bold),clr);
}
fn mid(ui:&Ui,rect:Rect,s:&str,size:f32,bold:bool,clr:C){txt(ui,rect,Align2::CENTER_CENTER,s,size,bold,clr);}
fn left(ui:&Ui,rect:Rect,s:&str,size:f32,bold:bool,clr:C){txt(ui,rect,Align2::LEFT_CENTER,s,size,bold,clr);}
fn right(ui:&Ui,rect:Rect,s:&str,size:f32,bold:bool,clr:C){txt(ui,rect,Align2::RIGHT_CENTER,s,size,bold,clr);}
fn hit(ui:&Ui,b:Rect,name:&str,drag:bool)->Response{
    let id=ui.make_persistent_id((name,b.min.x.round() as i32,b.min.y.round() as i32));
    ui.interact(b,id,if drag{Sense::click_and_drag()}else{Sense::click()}).on_hover_cursor(if drag{CursorIcon::Grab}else{CursorIcon::PointingHand})
}
fn icon(ui:&Ui,p:Pos2,key:&str,col:C){
    let pt=|x:f32,y:f32|p+vec2(x,y);
    let l=|x,y,a,b|line(ui,pt(x,y),pt(a,b),1.55,col);
    let rect=|x,y,w,h|border(ui,r(p.x+x,p.y+y,w,h),2,col);
    let dot=|x,y,r|{ui.painter().circle_filled(pt(x,y),r,col);};
    let poly=|v:Vec<Pos2>|{ui.painter().add(Shape::convex_polygon(v,col,Stroke::NONE));};
    let ring=|radius|{ui.painter().circle_stroke(p,radius,Stroke::new(1.55,col));};
    match key{
        "add"=>{l(-6.,0.,6.,0.);l(0.,-6.,0.,6.);}
        "new"=>{rect(-5.5,-7.,11.,14.);l(-3.,0.,3.,0.);l(0.,-3.,0.,3.);}
        "open"=>{l(-7.,5.,-7.,-5.);l(-7.,-5.,-2.,-5.);l(-2.,-5.,0.,-3.);l(0.,-3.,6.,-3.);l(6.,-3.,6.,-1.);l(-7.,5.,-4.,-1.);l(-4.,-1.,8.,-1.);l(8.,-1.,5.,5.);l(5.,5.,-7.,5.);}
        "save"=>{rect(-6.,-6.,13.,13.);rect(-3.,1.,7.,6.);l(-3.,-6.,-3.,-2.);l(-3.,-2.,3.,-2.);l(3.,-2.,3.,-6.);}
        "full"=>{for x in [-1.,1.] {for y in [-1.,1.] {l(x*2.,y*6.,x*7.,y*6.);l(x*7.,y*6.,x*7.,y*1.);}}}
        "settings"=>{ring(3.);ring(6.);for j in 0..8{let a=j as f32*0.7853982;l(5.*a.cos(),5.*a.sin(),8.*a.cos(),8.*a.sin());}}
        "play"=>poly(vec![pt(-4.,-6.),pt(6.,0.),pt(-4.,6.)]),
        "pause"=>{l(-2.5,-5.,-2.5,5.);l(2.5,-5.,2.5,5.);}
        "back"=>{l(-5.,-5.,-5.,5.);poly(vec![pt(5.,-5.),pt(-3.,0.),pt(5.,5.)]);}
        "loop"=>{l(-6.,-3.,6.,-3.);l(6.,-3.,3.,-6.);l(6.,-3.,6.,1.);l(6.,4.,-6.,4.);l(-6.,4.,-3.,7.);l(-6.,4.,-6.,0.);}
        "mute"|"audio"=>{poly(vec![pt(-7.,-2.5),pt(-4.,-2.5),pt(0.,-6.),pt(0.,6.),pt(-4.,2.5),pt(-7.,2.5)]);
            if key=="mute"{l(3.,-3.,8.,3.);l(8.,-3.,3.,3.);}else{l(3.,-3.,4.,0.);l(4.,0.,3.,3.);l(6.,-5.,8.,0.);l(8.,0.,6.,5.);}}
        "rec"=>dot(0.,0.,5.5),
        "stop"=>fill(ui,Rect::from_center_size(p,vec2(10.,10.)),1,col),
        "stream"=>{dot(0.,0.,2.);for a in [-1.,1.] {for w in [4.5,8.] {l(a*w*0.66,-w*0.72,a*w,-1.);l(a*w,-1.,a*w,1.);l(a*w,1.,a*w*0.66,w*0.72);}}}
        "photo"=>{rect(-8.,-4.,16.,10.);ring(3.);l(-4.,-5.,-3.,-7.);l(-3.,-7.,3.,-7.);l(3.,-7.,4.,-5.);}
        "mixer"=>{for (i,x) in [-5.,0.,5.].into_iter().enumerate(){l(x,-6.,x,6.);dot(x,[-2.5,3.,-1.][i],2.1);}}
        "down"=>{l(-3.5,-1.5,0.,2.);l(0.,2.,3.5,-1.5);}
        "grid"=>{for x in [-6.,1.] {for y in [-6.,1.] {rect(x,y,5.,5.);}}}
        "cut"=>{l(-7.,-4.,6.,-4.);l(6.,-4.,3.,-7.);l(6.,-4.,3.,-1.);l(7.,4.,-6.,4.);l(-6.,4.,-3.,1.);l(-6.,4.,-3.,7.);}
        "quick"=>{poly(vec![pt(-7.,-5.),pt(0.,0.),pt(-7.,5.)]);poly(vec![pt(0.,-5.),pt(7.,0.),pt(0.,5.)]);}
        "fade"=>{for j in 0..5{let x=j as f32*3.-6.;line(ui,pt(x,-5.),pt(x,5.),2.,col.gamma_multiply(0.23+j as f32*0.19));}}
        "wipe"=>{rect(-7.,-5.,14.,11.);poly(vec![pt(-6.,-4.),pt(6.,-4.),pt(-6.,5.)]);}
        "slide"=>{rect(-7.,-5.,9.,11.);l(-2.,0.,8.,0.);l(8.,0.,5.,-3.);l(8.,0.,5.,3.);}
        "zoom"=>{rect(-7.,-5.,14.,11.);rect(-3.,-2.,6.,5.);}
        "black"=>{ring(6.);poly(vec![pt(0.,-6.),pt(4.,-4.),pt(6.,0.),pt(4.,4.),pt(0.,6.)]);}
        "more"=>for i in [-4.,0.,4.]{dot(i,0.,1.3);},
        _=>()
    }
}
fn btn(ui:&Ui,b:Rect,ic:&str,label:&str,bg:C,fg:C)->Response{
    let a=hit(ui,b,if ic.is_empty(){label}else{ic},false);
    let color=if a.is_pointer_button_down_on(){bg.gamma_multiply(0.76)}else if a.hovered(){bg.lerp_to_gamma(C::WHITE,0.10)}else{bg};
    fill(ui,b,4,color);
    if !ic.is_empty(){icon(ui,if label.is_empty(){c(b)}else{b.left_center()+vec2(18.,0.)},ic,if ic=="rec"{RED}else{fg});}
    if !label.is_empty(){if ic.is_empty(){mid(ui,b,label,12.5,true,fg);}else{left(ui,b.with_min_x(b.left()+33.),label,13.,true,fg);}}
    a
}
fn fmt(sec:f64)->String{let n=sec as u64;format!("{:02}:{:02}:{:02}",n/3600,n/60%60,n%60)}
fn clock()->String{
    let n=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
    #[cfg(windows)]{#[link(name="kernel32")]unsafe extern "system"{fn GetLocalTime(p:*mut u16);}let mut t=[0u16;8];unsafe{GetLocalTime(t.as_mut_ptr());}if t[0]>0{return format!("{:02}:{:02}:{:02}",t[4],t[5],t[6]);}}
    fmt((n%86400) as f64)
}
struct Cached{frame:art::Frame,texture:TextureHandle}
fn refresh(ctx:&Context,old:&mut Option<Cached>,frame:&art::Frame){
    if old.as_ref().is_some_and(|x|Arc::ptr_eq(&x.frame,frame)){return}
    let size=match frame.len(){172800=>[320,180],691200=>[640,360],_=>[art::W,art::H]};
    let image=ColorImage::from_rgb(size,frame);
    if let Some(v)=old {v.texture.set(image,TextureOptions::LINEAR);v.frame=frame.clone();}
    else {*old=Some(Cached{frame:frame.clone(),texture:ctx.load_texture("video",image,TextureOptions::LINEAR)});}
}
fn picture(ui:&Ui,rect:Rect,id:TextureId){
    let w=rect.width().min(rect.height()*16./9.);let b=Rect::from_center_size(rect.center(),vec2(w,w*9./16.));
    fill(ui,rect,0,C::BLACK);ui.painter().image(id,b,Rect::from_min_max(Pos2::ZERO,pos2(1.,1.)),C::WHITE);
}
#[derive(Clone,Copy,PartialEq)]
enum Dialog{None,About,Save,Practice,Add,Edit(usize),Settings,Effect(usize),Stream,New,StopRec,Load,Engine,Scenes,Capture}
enum Task{Cancelled,Message(&'static str),Return(bool),Added(Vec<PathBuf>),Open(PathBuf),Record(PathBuf)}
struct App{
    collection_file:Option<PathBuf>, save_name:String, collections:Vec<PathBuf>, desktop_running:bool,
    settings:studio::Settings, settings_tab:usize, plugin_filter:String,
    engine_error:String,scene_name:String,targets:Vec<(String,String)>,capture_window:bool,
    pending:Option<std::sync::mpsc::Receiver<Task>>,
    d:Desk,images:Vec<Option<Cached>>,pgm:Option<Cached>,pvw:Option<Cached>,popup:Dialog,edit:Source,
    filter:usize,mixer:bool,page:usize,mix_page:usize,fullscreen:bool,full_out:bool,
    device_panel:obs::DevicePanel,device_dialog:Option<Dialog>,stream:String,secret:String,project:String,
    msg:String,until:Instant,shot:Option<PathBuf>,draws:u32,started:Instant
}
impl App{
    fn new(cc:&eframe::CreationContext<'_>,shot:Option<PathBuf>)->Self{
        let ctx=&cc.egui_ctx;
        let mut fonts=FontDefinitions::default();
        for (file,name) in [("segoeui.ttf","regular"),("seguisb.ttf","bold")] {
            if let Ok(data)=std::fs::read(format!("C:/Windows/Fonts/{file}")){
                fonts.font_data.insert(name.into(),Arc::new(FontData::from_owned(data)));
            }
        }
        if fonts.font_data.contains_key("regular"){fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0,"regular".into());}
        let mut strong=fonts.families[&FontFamily::Proportional].clone();
        if fonts.font_data.contains_key("bold"){strong.insert(0,"bold".into());}
        fonts.families.insert(FontFamily::Name("strong".into()),strong);
        ctx.set_fonts(fonts);
        ctx.set_theme(eg::Theme::Dark);
        let mut visuals=Visuals::dark();
        visuals.window_fill=PANEL;
        visuals.window_stroke=Stroke::new(1.,LINE);
        visuals.panel_fill=PANEL;
        visuals.extreme_bg_color=BASE;
        visuals.widgets.inactive.bg_fill=CONTROL;
        visuals.widgets.inactive.weak_bg_fill=CONTROL;
        visuals.widgets.inactive.fg_stroke.color=INK;
        visuals.selection.bg_fill=C::from_rgb(28,91,93);
        visuals.selection.stroke.color=INK;
        ctx.set_visuals(visuals);
        let mut d=Desk::new(Project::demo()).unwrap();
        let mut engine_error=String::new();
        if !cfg!(test){
            match obs::Engine::open(){Ok(e)=>d.engine=Some(e),Err(e)=>engine_error=e}
        }
        let settings=d.options();
        let mut app=Self{collection_file:None,save_name:String::new(),collections:vec![],desktop_running:false,settings,settings_tab:0,plugin_filter:String::new(),pending:None,popup:if engine_error.is_empty(){Dialog::None}else{Dialog::Engine},d,engine_error,scene_name:String::new(),targets:vec![],capture_window:false,images:vec![],pgm:None,pvw:None,edit:Source::new("Color",Kind::Matte([23,93,135])),filter:0,mixer:true,page:0,mix_page:0,fullscreen:false,full_out:false,device_panel:Default::default(),device_dialog:None,stream:String::new(),secret:String::new(),project:"Estudio 01".into(),msg:String::new(),until:Instant::now(),shot,draws:0,started:Instant::now()};
        if !cfg!(test) && app.shot.is_none() && let Some(file)=collection::active() &&
            file.file_name().is_some_and(|f|f.to_string_lossy().starts_with("PAMPA - ")){
            app.load_collection(file);
        }
        if app.shot.is_some() && std::env::args_os().any(|v|v=="--show-practice") &&
            let Ok(path)=practice::setup(&[],settings) && let Ok((p,title))=collection::read(&path){
            app.replace(p,title);
            if let Some(e)=&mut app.d.engine{e.offline_practice();}
        }
        if !app.engine_error.is_empty(){app.popup=Dialog::Engine;}
        if app.shot.is_some()&&std::env::args_os().any(|v|v=="--show-about"){app.popup=Dialog::About;}
        if app.shot.is_some() && app.d.engine.is_some() {
            for arg in std::env::args_os(){
                if arg=="--practice-guide"{app.popup=Dialog::Practice;}
                if arg=="--show-picker"{app.popup=Dialog::Add;}
                if arg=="--show-camera"&&let Some(i)=app.d.p.sources.iter().position(|s|matches!(s.kind,Kind::Device(_,true))){app.edit_source(i);}
                if arg=="--show-settings"||arg=="--show-plugins"{
                    app.popup=Dialog::Settings;
                    app.settings_tab=usize::from(arg=="--show-plugins");
                }
            }
        }
        app
    }
    fn say(&mut self,s:impl Into<String>){self.msg=s.into();self.until=Instant::now()+Duration::from_secs(5);}
    fn update_images(&mut self,ctx:&Context){
        self.images.resize_with(self.d.feeds.len(),||None);
        for (cache,f) in self.images.iter_mut().zip(&self.d.feeds){refresh(ctx,cache,&f.frame);}
        refresh(ctx,&mut self.pgm,&self.d.output);
        if let Some(frame)=self.d.engine.as_ref().and_then(|e|e.preview.as_ref()){refresh(ctx,&mut self.pvw,frame);}else{self.pvw=None;}
    }
    fn img(&self,i:usize)->TextureId{self.images[i].as_ref().unwrap().texture.id()}
    fn program(&self)->TextureId{self.pgm.as_ref().unwrap().texture.id()}
    fn top(&mut self,ui:&Ui,w:f32){
        fill(ui,r(0.,0.,w,51.),0,PANEL);
        for (i,h) in [12.,24.,17.,9.].into_iter().enumerate(){fill(ui,r(18.+i as f32*5.5,25.-h/2.,3.4,h),2,TEAL);}
        left(ui,r(42.,0.,64.,50.),"PAMPA",16.,true,INK);
        if hit(ui,r(10.,7.,94.,36.),"about",false).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Acerca de PAMPA").clicked(){self.popup=Dialog::About;}
        line(ui,pos2(107.,13.),pos2(107.,37.),1.,LINE);
        for (i,(ic,s)) in [("new","Nuevo"),("open","Abrir"),("save","Guardar")].into_iter().enumerate(){
            if btn(ui,r(117.+86.*i as f32,8.,86.,34.),ic,s,PANEL,INK).clicked(){match i{0=>self.popup=Dialog::New,1=>{self.collections=collection::list();self.popup=Dialog::Load},_=>self.save()}}
        }
        line(ui,pos2(389.,13.),pos2(389.,37.),1.,LINE);
        if btn(ui,r(399.,8.,94.,34.),"grid","Escenas",PANEL,INK).clicked(){self.popup=Dialog::Scenes;}
        let engine=self.d.engine.is_some();
        let badge=self.d.engine.as_ref().map_or_else(||"OBS sin iniciar".into(),|e|format!("OBS {}",e.version()));
        if btn(ui,r(497.,10.,105.,30.),"",&badge,if engine{C::from_rgb(22,67,68)}else{CONTROL},if engine{TEAL}else{SOFT}).on_hover_text("Motor, cámara virtual y OBS completo").clicked(){self.popup=Dialog::Engine;}
        if w>1265.{
            if btn(ui,r(614.,10.,104.,30.),"","Práctica",CONTROL,INK).on_hover_text("Abrir práctica de webcam y Smart Connect").clicked(){
                self.popup=Dialog::Practice;
            }
            mid(ui,r(726.,0.,w-1150.,50.),&self.project,13.,true,SOFT);
        }else if w>1170.{mid(ui,r(614.,0.,w-1045.,50.),&self.project,14.,true,SOFT);}
        let fmt=self.d.options();
        right(ui,r(w-424.,0.,174.,50.),&format!("{} × {}  /  {}p",fmt.width,fmt.height,fmt.fps),12.5,false,SOFT);
        line(ui,pos2(w-235.,14.),pos2(w-235.,36.),1.,LINE);
        if btn(ui,r(w-225.,8.,91.,34.),"settings","Ajustes",PANEL,INK).clicked(){self.settings=self.d.options();self.settings_tab=0;self.popup=Dialog::Settings;}
        if btn(ui,r(w-130.,8.,116.,34.),"full","Pantalla",if self.full_out{PROGRAM}else{CONTROL},INK).on_hover_text("Salida a pantalla completa  ·  F11").clicked(){self.fullscreen=true;}
    }


    fn monitor(&mut self,ui:&Ui,b:Rect,live:bool){
        let d=&self.d;let i=if live{d.p.program}else{d.p.preview};let accent=if live{PROGRAM}else{PREVIEW};
        let head=r(b.left(),b.top(),b.width(),31.);
        fill(ui,b,5,PANEL);fill(ui,head,4,accent);fill(ui,r(b.left(),head.bottom()-4.,b.width(),4.),0,accent);
        let label=if live{"PROGRAMA"}else{"PREVIA"};
        let ink=if live{C::WHITE}else{C::from_rgb(11,33,51)};
        let x=b.left()+12.;let y=b.top();
        if live {ui.painter().circle_filled(pos2(x+4.,y+15.5),3.5,ink);}
        left(ui,r(x+if live{15.}else{0.},y,102.,31.),label,12.5,true,ink);
        let dx=if live{100.}else{65.};
        line(ui,pos2(x+dx,y+8.),pos2(x+dx,y+23.),1.,ink.gamma_multiply(0.55));
        left(ui,r(x+dx+12.,y,b.width()-dx-120.,31.),&format!("{}   {}",i+1,d.p.sources[i].name),13.,true,ink);
        let z=hit(ui,r(b.right()-41.,y,40.,31.),if live{"full_live"}else{"pre_opts"},false);
        icon(ui,z.rect.center(),if live{"full"}else{"settings"},ink);
        let area=r(b.left(),y+31.,b.width(),b.height()-66.);
        picture(ui,area,if live{self.program()}else{self.pvw.as_ref().map_or_else(||self.img(i),|cache|cache.texture.id())});
        if d.feeds[i].failed && !(live&&d.black){
            mid(ui,area,&d.feeds[i].warning,15.,true,C::from_rgb(249,197,120));
        }
        let a=hit(ui,area,if live{"program"}else{"prev"},false);
        if z.clicked()||a.double_clicked(){if live{self.fullscreen=true;}else{self.edit_source(i);}}
        let yy=b.bottom()-34.;
        let player=&mut self.d.feeds[i].player;
        if let Some(v)=player && !v.live{
            if btn(ui,r(b.left()+3.,yy+2.,28.,29.),"back","",PANEL,SOFT).clicked(){v.seek(0.);}
            if btn(ui,r(b.left()+32.,yy+2.,28.,29.),if v.play{"pause"}else{"play"},"",PANEL,INK).clicked(){v.run(!v.play);}
            let looped=&mut self.d.p.sources[i].repeat;
            if btn(ui,r(b.left()+62.,yy+2.,27.,29.),"loop","",PANEL,if *looped{TEAL}else{SOFT}).on_hover_text("Repetir").clicked(){*looped=!*looped;}
            let track=r(b.left()+99.,yy+7.,b.width()-258.,19.);
            let a=hit(ui,track,"seek",true);let f=(v.pos/v.duration.max(0.01)).clamp(0.,1.) as f32;
            fill(ui,track.shrink2(vec2(0.,8.)),2,LINE);
            fill(ui,r(track.left(),track.center().y-1.5,track.width()*f,3.),1,TEAL);
            if a.clicked()||a.drag_stopped(){if let Some(p)=a.interact_pointer_pos(){v.seek(((p.x-track.left())/track.width()) as f64*v.duration);}}
            right(ui,r(b.right()-154.,yy,144.,33.),&format!("{}  /  {}",fmt(v.pos),fmt(v.duration)),12.,false,INK);
        }else{
            let title=if self.d.p.sources[i].kind.title(){"Título editable"}else{self.d.p.sources[i].kind.label()};
            if live{
                left(ui,r(x,yy,65.,33.),"Capas",12.,true,SOFT);
                for k in 0..4 {
                    let on=self.d.p.overlays[k];let key=(k+1).to_string();
                    if btn(ui,r(x+51.+k as f32*29.,yy+5.,24.,23.),"",&key,if on.is_some(){TEAL}else{CONTROL},if on.is_some(){BASE}else{SOFT}).on_hover_text(if let Some(s)=on{format!("Quitar {}",self.d.p.sources[s].name)}else{"Superponer entrada de previa".into()}).clicked(){self.d.overlay(on.unwrap_or(self.d.p.preview),k);}
                }
                right(ui,r(b.right()-151.,yy,139.,33.),&fmt(self.started.elapsed().as_secs_f64()),13.,true,INK);
                meter(ui,r(b.right()-232.,yy+10.,134.,13.),self.d.meters,false);
            }else{
                left(ui,r(x,yy,114.,33.),title,12.,true,SOFT);
                let fmt=self.d.options();right(ui,r(b.right()-218.,yy,205.,33.),&format!("{} × {}",fmt.width,fmt.height),12.,false,SOFT);
            }
        }
    }
    fn transitions(&mut self,ui:&Ui,b:Rect){
        let x=b.left();let w=b.width();let gap=5.;let h=((b.height()-6.*gap-55.)/7.).min(48.);let mut y=b.top();
        for (ic,label,quick) in [("quick","Pase rápido",true),("cut","Corte",false)]{
            if btn(ui,r(x,y,w,h),ic,label,if quick{CONTROL}else{C::from_rgb(61,70,83)},INK).on_hover_text(if quick{"Enter · Reproducir y fundir"}else{"Espacio · Intercambiar las dos señales"}).clicked(){if quick{self.d.begin(0,self.d.p.quick);}else{self.d.cut();}}
            y+=h+gap;
        }
        for i in 0..4{
            let eff=self.d.p.effects[i];let ms=self.d.p.duration[i];let ic=["fade","zoom","wipe","slide"][eff as usize];
            let a=btn(ui,r(x,y,w-25.,h),ic,"",CONTROL,INK);
            fill(ui,a.rect,4,if a.hovered(){LINE}else{CONTROL});
            icon(ui,pos2(x+17.,y+h*0.5),ic,SOFT);
            let label=self.d.engine.as_ref().map_or(EFFECTS[eff as usize],|e|e.effect_name(eff));
            if h>=34.{
                left(ui,r(x+33.,y+h/2.-17.,w-57.,19.),label,12.5,true,INK);
                left(ui,r(x+33.,y+h/2.,w-57.,17.),&format!("{ms} ms"),11.,false,SOFT);
            }else{left(ui,r(x+32.,y,w-53.,h),label,12.,true,INK);}
            if a.clicked(){self.d.begin(eff,ms);}
            if btn(ui,r(x+w-24.,y,24.,h),"down","",CONTROL,SOFT).on_hover_text("Elegir efecto y duración").clicked(){self.popup=Dialog::Effect(i);}
            y+=h+gap;
        }
        let hand=r(x,y,w,b.bottom()-h-y-5.);
        fill(ui,hand,4,PANEL);
        let track=hand.shrink2(vec2(16.,5.));
        let t=self.d.trans.as_ref().map_or(0.,|t|t.fraction);
        let a=hit(ui,hand,"tbar",true).on_hover_text("Arrastrá hasta el otro extremo para completar el pase");
        let cy=c(hand).y;
        for i in 0..11 {let xx=track.left()+track.width()*(i as f32/10.);let tall=if i%5==0{11.}else{7.};line(ui,pos2(xx,cy-tall),pos2(xx,cy+tall),1.,LINE);}
        fill(ui,r(track.left(),cy-2.,track.width(),4.),1,BASE);
        fill(ui,r(track.left(),cy-2.,track.width()*t,4.),1,TEAL);
        let xx=track.left()+track.width()*t;
        fill(ui,r(xx-7.,cy-15.,14.,30.),3,INK);
        for i in -1..=1{line(ui,pos2(xx-4.,cy+i as f32*4.),pos2(xx+4.,cy+i as f32*4.),1.,SOFT);}
        if (a.dragged()||a.clicked())&&let Some(p)=a.interact_pointer_pos(){self.d.manual(((p.x-track.left())/track.width()).clamp(0.,0.99999));}
        if (a.drag_stopped()||a.clicked())&&let Some(p)=a.interact_pointer_pos(){let v=(p.x-track.left())/track.width();if v>0.985{self.d.manual(1.)}else if v<0.02{self.d.manual(0.)}}
        if btn(ui,r(x,b.bottom()-h,w,h),"black",if self.d.black{"Volver"}else{"A negro"},if self.d.black{RED}else{CONTROL},INK).on_hover_text("Fundir imagen y sonido a negro en 800 ms  ·  B").clicked(){self.d.toggle_black();}
    }
    fn edit_source(&mut self,i:usize){self.edit=self.d.p.sources[i].clone();self.popup=Dialog::Edit(i);}
    fn card(&mut self,ui:&Ui,b:Rect,i:usize){
        let p=&self.d.p;let live=i==p.program;let prev=i==p.preview;
        let color=if live{PROGRAM}else if prev{PREVIEW}else{CONTROL};
        let fg=if !live&&prev{BASE}else{INK};
        fill(ui,b,5,PANEL);
        let x=b.left();let y=b.top();let w=b.width();
        fill(ui,r(x,y,w,29.),4,color);fill(ui,r(x,y+25.,w,4.),0,color);
        fill(ui,r(x+5.,y+4.,22.,21.),3,C::from_black_alpha(55));
        mid(ui,r(x+5.,y+4.,22.,21.),&(i+1).to_string(),12.,true,C::WHITE);
        left(ui,r(x+34.,y,w-63.,29.),&p.sources[i].name,12.5,true,fg);
        let edit=btn(ui,r(b.right()-26.,y+3.,23.,23.),"more","",color,fg).on_hover_text("Editar o quitar entrada");
        let art=r(x+1.,y+29.,w-2.,b.height()-29.-63.);
        picture(ui,art,self.img(i));
        if self.d.feeds[i].failed{
            let msg=&self.d.feeds[i].warning;
            fill(ui,art,0,BASE);
            mid(ui,art.translate(vec2(0.,-10.)),msg,12.5,true,C::from_rgb(255,190,113));
            let sub=if matches!(p.sources[i].kind,Kind::Device(..)){"Reconexión automática"}else{"Revisá los ajustes de la entrada"};
            mid(ui,art.translate(vec2(0.,11.)),sub,11.,false,SOFT);
        } else if p.sources[i].kind.title(){
            let q=art.width().min(art.height()*16./9.);let win=Rect::from_center_size(c(art),vec2(q,q*9./16.));let painter=ui.painter().with_clip_rect(art);
            for a in 0..(art.width()/10.).ceil() as usize{for j in 0..(art.height()/10.).ceil() as usize{painter.rect_filled(r(art.left()+a as f32*10.,art.top()+j as f32*10.,10.,10.),0,if (a+j)%2==0{C::from_rgb(45,51,61)}else{C::from_rgb(38,44,54)});}}
            let dest=r(win.left()+9.,win.center().y-16.,q-18.,(q-18.)*0.255);
            let width=if let Kind::Title(ref a,ref s,..)=p.sources[i].kind{((a.chars().count() as f32*22.).max(s.chars().count() as f32*13.)+120.).clamp(400.,1120.)}else{400.};
            painter.image(self.img(i),dest,Rect::from_min_max(pos2(66./1280.,532./720.),pos2((66.+width)/1280.,658./720.)),C::WHITE);
        }
        let a=hit(ui,r(x,y,w,art.bottom()-y).with_max_y(y+29.).with_max_x(b.right()-28.),"head",false);
        let q=hit(ui,art,"tile",false);
        if q.hovered(){border(ui,art,0,TEAL);}
        if edit.clicked()||a.double_clicked()||q.double_clicked()||q.secondary_clicked(){self.edit_source(i);}
        else if q.clicked()||a.clicked(){self.d.select(i);}
        let yy=art.bottom()+5.;
        let tw=((w-18.)/5.).min(46.);
        if btn(ui,r(x+5.,yy,tw+5.,24.),"","GO",CONTROL,INK).on_hover_text("Enviar al programa con un pase rápido").clicked(){self.d.select(i);self.d.begin(0,self.d.p.quick);}
        for k in 0..4 {
            let on=self.d.p.overlays[k]==Some(i);
            if btn(ui,r(x+12.+tw*(k+1) as f32,yy,tw-3.,24.),"",&(k+1).to_string(),if on{TEAL}else{CONTROL},if on{BASE}else{SOFT}).on_hover_text(format!("Alternar capa {}",k+1)).clicked(){self.d.overlay(i,k);}
        }
        let a=yy+27.;let source=&mut self.d.p.sources[i];
        let player=&mut self.d.feeds[i].player;
        if let Some(v)=player && !v.live {
            if btn(ui,r(x+5.,a,27.,24.),if v.play{"pause"}else{"play"},"",PANEL,INK).clicked(){v.run(!v.play);}
            left(ui,r(x+34.,a,70.,24.),&fmt(v.pos),11.5,false,SOFT);
        }else{
            left(ui,r(x+9.,a,75.,24.),if self.d.feeds[i].failed{"Sin señal"}else{source.kind.label()},11.5,false,SOFT);
        }
        if self.d.feeds[i].audio{
            if w>187.{meter(ui,r(b.right()-89.,a+8.,49.,9.),self.d.feeds[i].meters,false);}
            if btn(ui,r(b.right()-32.,a,26.,24.),if source.muted{"mute"}else{"audio"},"",PANEL,if source.muted{RED}else{TEAL}).on_hover_text("Silenciar o activar").clicked(){source.muted=!source.muted;}
        }else if btn(ui,r(b.right()-32.,a,26.,24.),"settings","",PANEL,SOFT).clicked(){self.edit_source(i);}
        border(ui,b,5,if live||prev{color}else{LINE});
    }


    fn channel(&mut self,ui:&Ui,b:Rect,index:Option<usize>){
        let is_master=index.is_none();let x=b.left();let y=b.top();let w=b.width();
        let (name,m,muted,gain)=if let Some(i)=index{let s=&self.d.p.sources[i];(s.name.clone(),self.d.feeds[i].meters,s.muted,s.gain)}else{("Máster".to_string(),self.d.meters,self.d.p.muted,self.d.p.master)};
        fill(ui,b,4,if is_master{C::from_rgb(38,45,55)}else{PANEL});
        let short=match name.as_str(){"Micrófono notebook"=>"Micrófono","Webcam notebook"=>"Webcam","Smart Connect"=>"Teléfono","Video en bucle"=>"Video",s=>s};
        let max=((w-12.)/6.7) as usize;
        let label=if short.chars().count()>max{format!("{}…",short.chars().take(max.saturating_sub(1)).collect::<String>())}else{short.to_owned()};
        mid(ui,r(x+5.,y+3.,w-10.,23.),&label,12.,true,if is_master{TEAL}else{INK});
        if let Some(i)=index {
            if hit(ui,r(x,y,w,28.),"channel_opts",false).on_hover_text(format!("{name} · Ajustes de la fuente")).clicked(){self.edit_source(i);}
            if self.d.feeds[i].failed{mid(ui,r(x,y+20.,w,16.),"Sin señal",11.,true,RED);}
        }
        let track=r(x+w*0.40-13.,y+36.,26.,b.height()-106.);
        let v=track.bottom()-track.height()*gain/1.25;
        let a=hit(ui,track.expand(9.),"gain",true).on_hover_text("Arrastrar para ajustar el volumen. Doble clic para volver a 0 dB.");
        let xx=c(track).x;
        for j in 0..11 {
            let yy=track.top()+track.height()*j as f32/10.;
            line(ui,pos2(xx-16.,yy),pos2(xx-10.,yy),1.,if j==2{TEAL}else{LINE});
        }
        fill(ui,r(xx-2.,track.top(),4.,track.height()),2,BASE);
        fill(ui,r(xx-1.,v,2.,track.bottom()-v),1,if muted{SOFT}else{TEAL});
        fill(ui,r(xx-10.,v-7.,20.,16.),3,BASE);
        fill(ui,r(xx-10.,v-8.,20.,15.),3,if a.hovered(){C::WHITE}else{INK});
        line(ui,pos2(xx-9.,v-1.),pos2(xx+9.,v-1.),2.,C::from_rgb(79,89,101));
        meter(ui,r(x+w*0.64,y+33.,13.,track.height()+5.),m,true);
        let db=if gain>0.{format!("{:+.1} dB",20.*gain.log10())}else{"−∞ dB".into()};
        mid(ui,r(x,b.bottom()-59.,w,22.),&db,11.5,false,SOFT);
        let mut value=gain;
        if a.double_clicked(){value=1.;}else if (a.dragged()||a.clicked())&&let Some(p)=a.interact_pointer_pos(){value=((track.bottom()-p.y)/track.height()*1.25).clamp(0.,1.25);}
        let z=b.bottom()-31.;let half=(w-16.)*0.5;
        let toggle=btn(ui,r(x+6.,z,half,25.),if muted{"mute"}else{"audio"},"",if muted{RED}else{CONTROL},INK).on_hover_text("Silenciar").clicked();
        if let Some(i)=index{
            let s=&mut self.d.p.sources[i];s.gain=value;s.muted^=toggle;
            if btn(ui,r(x+10.+half,z,half,25.),"","A",if s.follow{C::from_rgb(26,77,77)}else{CONTROL},if s.follow{TEAL}else{SOFT}).on_hover_text("Automático · seguir la imagen del programa").clicked(){s.follow=!s.follow;}
        }else{
            self.d.p.master=value;self.d.p.muted^=toggle;
            if btn(ui,r(x+10.+half,z,half,25.),"","M",if self.d.monitor{TEAL}else{CONTROL},if self.d.monitor{BASE}else{SOFT}).on_hover_text("Escuchar el máster en el equipo").clicked(){self.listen();}
        }
    }
    fn listen(&mut self){if let Some(e)=&mut self.d.engine && e.monitor(!self.d.monitor){self.d.monitor=!self.d.monitor;}else{self.say("OBS no pudo activar la escucha en este equipo.");}}
    fn inputs(&mut self,ui:&Ui,b:Rect){
        let mw=if self.mixer{(b.width()*0.255).clamp(254.,392.)}else{0.};
        let gap=10.;let x=b.left();let y=b.top();let w=b.width()-mw-if self.mixer{gap}else{0.};
        let head=r(x,y,w,37.);
        fill(ui,head,4,PANEL);
        icon(ui,pos2(x+18.,y+18.),"grid",SOFT);
        left(ui,r(x+35.,y,110.,37.),&format!("Entradas  ·  {}",self.d.p.sources.iter().filter(|s|!s.kind.mic()).count()),13.,true,INK);
        let mut tx=x+139.;
        for (i,(name,tw)) in [("Todas",62.),("Medios",71.),("Gráficos",78.)].into_iter().enumerate(){
            let on=self.filter==i;
            if btn(ui,r(tx,y+4.,tw,29.),"",name,if on{CONTROL}else{PANEL},if on{INK}else{SOFT}).clicked(){self.filter=i;self.page=0;}
            if on{fill(ui,r(tx+6.,y+35.,tw-12.,2.),0,TEAL);}
            tx+=tw+2.;
        }
        let filtered:Vec<usize>=self.d.p.sources.iter().enumerate().filter(|(_,s)|{
            if s.kind.mic(){return false;}
            let graphic=matches!(s.kind,Kind::Matte(_)|Kind::Title(..)|Kind::Bars);
            self.filter==0||(self.filter==2)==graphic
        }).map(|(i,_)|i).collect();
        let count=((w+10.)/205.).floor().clamp(3.,6.) as usize;
        let cols=count.min(filtered.len().max(4));let pages=filtered.len().div_ceil(cols).max(1);self.page=self.page.min(pages-1);
        let off=if self.mixer{0.}else{114.};
        if !self.mixer&&btn(ui,r(head.right()-111.,y+4.,106.,29.),"mixer","Mezclador",CONTROL,INK).clicked(){self.mixer=true;}
        if pages>1{
            if btn(ui,r(head.right()-103.-off,y+5.,26.,26.),"","‹",CONTROL,INK).clicked(){self.page=self.page.saturating_sub(1);}
            mid(ui,r(head.right()-78.-off,y+4.,44.,29.),&format!("{}/{}",self.page+1,pages),12.,false,SOFT);
            if btn(ui,r(head.right()-33.-off,y+5.,26.,26.),"","›",CONTROL,INK).clicked(){self.page=(self.page+1).min(pages-1);}
        }else if head.width()>620.{
            right(ui,r(head.right()-245.-off,y,233.,37.),"Clic para enviar a previa",12.,false,SOFT);
        }
        let cw=(w-8.*(cols-1) as f32)/cols as f32;
        let ch=b.height()-45.;
        for f in &mut self.d.feeds{f.visible=false;}
        for (k,&i) in filtered.iter().skip(self.page*cols).take(cols).enumerate(){self.d.feeds[i].visible=true;self.card(ui,r(x+(cw+8.)*k as f32,y+45.,cw,ch),i);}
        if filtered.is_empty(){mid(ui,r(x,y+45.,w,ch),"Sin entradas en esta categoría",15.,false,SOFT);}
        if mw>0.{
            let xx=b.right()-mw;
            fill(ui,r(xx,y,mw,37.),4,PANEL);icon(ui,pos2(xx+18.,y+18.),"mixer",TEAL);
            left(ui,r(xx+35.,y,mw-125.,37.),"Mezclador",13.,true,INK);
            let mut ids:Vec<usize>=self.d.feeds.iter().enumerate().filter(|(i,f)|f.audio||matches!(self.d.p.sources[*i].kind,Kind::Landscape(_))).map(|(i,_)|i).collect();
            ids.sort_by_key(|i|!self.d.p.sources[*i].kind.mic());
            let n=if mw>335.{3}else{2};let mp=ids.len().div_ceil(n).max(1);self.mix_page=self.mix_page.min(mp-1);
            if mp>1&&btn(ui,r(b.right()-120.,y+5.,47.,26.),"",&format!("{}/{} ›",self.mix_page+1,mp),CONTROL,INK).clicked(){self.mix_page=(self.mix_page+1)%mp;}
            if btn(ui,r(b.right()-68.,y+5.,29.,27.),if self.d.monitor{"audio"}else{"mute"},"",PANEL,if self.d.monitor{TEAL}else{SOFT}).on_hover_text("Escucha local del máster").clicked(){self.listen();}
            if btn(ui,r(b.right()-33.,y+5.,28.,27.),"down","",PANEL,SOFT).on_hover_text("Ocultar mezclador").clicked(){self.mixer=false;}
            let shown=ids.iter().skip(n*self.mix_page).take(n).copied().collect::<Vec<_>>();
            let sw=(mw-shown.len() as f32*5.)/(shown.len()+1) as f32;
            for (j,i) in shown.iter().copied().map(Some).chain([None]).enumerate(){self.channel(ui,r(xx+(sw+5.)*j as f32,y+45.,sw,ch),i);}
        }
    }
    fn footer(&mut self,ui:&Ui,b:Rect){
        fill(ui,b,0,PANEL);line(ui,b.left_top(),b.right_top(),1.,LINE);
        let y=b.top()+9.;
        if btn(ui,r(14.,y,150.,36.),"add","Añadir entrada",TEAL,BASE).clicked(){self.popup=Dialog::Add;}
        let native=self.d.engine.as_ref().and_then(|e|e.rec.as_ref());
        let rec=native.is_some();
        let label=if let Some(n)=native{fmt(n.elapsed())}else{"Grabar".to_owned()};
        if btn(ui,r(176.,y,111.,36.),if rec{"stop"}else{"rec"},&label,if rec{RED}else{CONTROL},INK).clicked(){if rec{self.popup=Dialog::StopRec}else{self.record();}}
        let net=self.d.engine.as_ref().is_some_and(|e|e.stream.is_some());
        if btn(ui,r(295.,y,123.,36.),if net{"stop"}else{"stream"},if net{"Detener"}else{"Transmitir"},if net{PROGRAM}else{CONTROL},INK).clicked(){
            if let Some(e)=&mut self.d.engine && e.stream.is_some(){e.stop(1);self.say("Transmisión detenida.");}
            else if self.d.engine.is_some(){self.popup=Dialog::Stream;}else{self.popup=Dialog::Engine;}
        }
        if btn(ui,r(426.,y,111.,36.),"photo","Captura",CONTROL,INK).on_hover_text("Guardar imagen del programa").clicked(){self.still();}
        if btn(ui,r(545.,y,112.,36.),"full",if self.full_out{"Cerrar salida"}else{"Salida"},if self.full_out{PROGRAM}else{CONTROL},INK).on_hover_text("Mostrar la señal en otra ventana").clicked(){self.full_out=!self.full_out;}
        let w=b.right();
        if let Some(engine)=&mut self.d.engine{
            let v=engine.virtual_cam.is_some();
            if btn(ui,r(665.,y,132.,36.),"stream",if v{"Virtual activa"}else{"Cám. virtual"},if v{PROGRAM}else{CONTROL},INK).on_hover_text("Enviar el programa a la cámara virtual de OBS").clicked(){
                if v{engine.stop(2);}else if let Err(e)=engine.start(obs::Mode::Virtual){self.d.notice=e;}
            }
            if engine.rec.is_some(){
                let pause=engine.paused();
                if btn(ui,r(804.,y,39.,36.),if pause{"play"}else{"pause"},"",if pause{PREVIEW}else{CONTROL},INK).on_hover_text(if pause{"Reanudar grabación"}else{"Pausar grabación"}).clicked()&&!engine.pause(){self.d.notice="No se pudo cambiar la pausa de la grabación.".into();}
            }
        }
        let dropped=self.d.engine.as_ref().map_or(0,|e|e.dropped());
        if w>1170.&&self.d.engine.is_some(){
            ui.painter().circle_filled(pos2(w-311.,y+18.),3.4,if dropped>0{PREVIEW}else{TEAL});
            let fps=self.d.engine.as_ref().map_or(0.,|e|e.fps());let khz=self.d.options().rate as f32/1000.;
            left(ui,r(w-300.,y,180.,36.),&if dropped==0{format!("{fps:.0} fps    /    {khz} kHz")}else{format!("{dropped} cuadros perdidos")},12.5,false,SOFT);
        }
        line(ui,pos2(w-141.,y+5.),pos2(w-141.,y+31.),1.,LINE);
        right(ui,r(w-136.,y,115.,36.),&clock(),19.,true,INK);
    }

    fn task(&mut self,work:impl FnOnce()->Task+Send+'static) {
        if self.pending.is_some(){self.say("Terminá de elegir el archivo en la otra ventana.");return;}
        let (tx,rx)=std::sync::mpsc::channel();
        self.pending=Some(rx);
        std::thread::spawn(move||{let _=tx.send(work());});
    }
    fn poll(&mut self){
        let Some(rx)=self.pending.as_ref() else{return};
        let action=match rx.try_recv(){Ok(action)=>action,Err(std::sync::mpsc::TryRecvError::Empty)=>return,Err(_)=>Task::Cancelled};
        self.pending=None;
        match action{
            Task::Cancelled=>(),
            Task::Message(s)=>self.say(s),
            Task::Return(ok)=>{
                self.desktop_running=false;
                self.connect_engine(studio::Settings::read());
                if ok {
                    if let Some(path)=collection::active(){self.load_collection(path);}
                }else{self.say("No se pudo abrir OBS completo. Se recuperó la mesa.");}
            }
            Task::Added(paths)=>{for p in paths{self.import(p);}}
            Task::Open(file)=>self.load_collection(file),
            Task::Record(path)=>{if let Some(engine)=&mut self.d.engine{
                match engine.start(obs::Mode::File(&path)){Ok(())=>self.say("Grabando el programa con OBS."),Err(err)=>self.say(err)}
            }else{self.popup=Dialog::Engine;}}
        }
    }
    fn save(&mut self){
        self.save_name=self.project.clone();
        self.popup=Dialog::Save;
    }
    fn persist(&mut self,copy:bool)->bool{
        let title=self.save_name.trim().to_owned();
        if title.is_empty(){self.say("Escribí un nombre para la colección.");return false;}
        let file=if copy{None}else{self.collection_file.clone()}.unwrap_or_else(||collection::new_path(&title));
        let format=self.d.options();
        match collection::save(&mut self.d.p,&title,&file,format){
            Ok(())=>{self.project=title;self.collection_file=Some(file);self.say("Colección guardada en el perfil de PAMPA.");self.popup=Dialog::None;true}
            Err(e)=>{self.say(e);false}
        }
    }
    fn load_collection(&mut self,path:PathBuf){
        if self.d.busy(){self.say("Detené las salidas antes de abrir una colección.");return;}
        let (p,name)=match collection::read(&path){Ok(v)=>v,Err(error)=>{self.say(error);return}};
        let inside=path.parent()==Some(collection::directory().as_path()) && path.extension().is_some_and(|e|e=="json");
        let external=p.sources.iter().any(|s|matches!(&s.kind,Kind::External(id) if id=="image_source"||id=="ffmpeg_source"));
        if self.replace(p,name.clone()){
            if inside{
                self.collection_file=Some(path.clone());
                if let Err(error)=collection::select(&path,&name){self.say(error);}
            }
            if external{self.say("Algunas fuentes necesitan OBS completo o tienen medios ausentes. Se mantienen sus datos.");}
            self.popup=Dialog::None;
        }
    }
    fn open_practice(&mut self){
        if self.d.busy(){self.say("Detené las salidas antes de abrir la práctica.");return;}
        match practice::setup(self.device_panel.devices(),self.d.options()){
            Ok(path)=>self.load_collection(path),Err(e)=>self.say(e),
        }
    }
    fn open_desktop(&mut self){
        if self.d.busy()||self.pending.is_some(){self.say("Detené las salidas y cerrá los diálogos antes de abrir OBS.");return;}
        self.save_name=self.project.clone();
        if !self.persist(false){return}
        self.d.engine.take();
        self.desktop_running=true;
        self.task(||Task::Return(studio::launch().is_ok()));
    }
    fn replace(&mut self,p:Project,title:String)->bool{
        if self.d.busy(){self.say("Detené las salidas activas antes de cambiar de proyecto.");return false}
        match Desk::new(p){Ok(mut d)=>{
            d.engine=self.d.engine.take();
            if let Some(engine)=&mut d.engine{engine.reset_live();engine.monitor(false);}
            for (s,f) in d.p.sources.iter().zip(d.feeds.iter_mut()){
                if matches!(s.kind,Kind::Display(..)){f.suspended=true;f.offline("Captura desactivada");d.notice="Abrí los ajustes de cada captura para volver a compartirla.".into();}
            }
            self.collection_file=None;self.d=d;self.project=title;self.filter=0;self.page=0;self.started=Instant::now();true},Err(e)=>{self.say(e);false}}
    }
    fn open(&mut self){
        self.task(||{
            let Some(path)=rfd::FileDialog::new().add_filter("Colección de escenas o proyecto de PAMPA",&["json","pampa"]).pick_file() else{return Task::Cancelled};
            Task::Open(path)
        })
    }
    fn record(&mut self){
        if self.d.engine.is_none(){self.popup=Dialog::Engine;return}
        self.task(||{
            let Some(mut p)=rfd::FileDialog::new().add_filter("Video MP4",&["mp4"]).set_file_name(format!("Programa-{}.mp4",clock().replace(':',"-"))).save_file()else{return Task::Cancelled};
            p.set_extension("mp4");
            if p.exists(){return Task::Message("Elegí otro nombre para no reemplazar el archivo existente.")}
            Task::Record(p)
        })
    }
    fn still(&mut self){
        let frame=self.d.output.clone();
        self.task(move||{
            let Some(mut path)=rfd::FileDialog::new().add_filter("Imagen PNG",&["png"]).set_file_name("Programa.png").save_file()else{return Task::Cancelled};
            path.set_extension("png");
            let (width,height)=if frame.len()==640*360*3{(640,360)}else{(1280,720)};
            Task::Message(if image::save_buffer(&path,&frame,width,height,image::ColorType::Rgb8).is_ok(){"Captura guardada."}else{"No se pudo guardar la captura."})
        })
    }
    fn add(&mut self,s:Source){match self.d.add(s){Ok(())=>{self.filter=0;self.page=usize::MAX;self.mix_page=usize::MAX;self.popup=Dialog::None;},Err(e)=>self.say(e)}}
    fn import(&mut self,path:PathBuf){
        if !path.is_file(){self.say("No se encontró el archivo.");return}
        let name=path.file_stem().unwrap_or_default().to_string_lossy().chars().take(90).collect::<String>();
        self.add(Source::new(&name,Kind::File(path.to_string_lossy().into_owned())));
    }


    fn connect_engine(&mut self,settings:studio::Settings)->bool {
        if self.d.busy(){self.say("Detené las salidas antes de cambiar el formato.");return false}
        let old=self.d.engine.take();
        let previous=old.as_ref().map(|e|(e.settings(),e.bitrate,e.quality));
        drop(old);
        let mut result=obs::Engine::with_settings(settings);
        let mut applied=true;
        if let Err(error)=&result && let Some((last,..))=previous{
            self.say(format!("No se pudieron aplicar los ajustes. {error}"));
            result=obs::Engine::with_settings(last);
            applied=false;
        }
        match result{
            Ok(mut e)=>{
                if let Some((_,b,q))=previous{e.bitrate=b;e.quality=q;}
                if self.d.monitor {self.d.monitor=e.monitor(true);}
                for feed in &mut self.d.feeds{
                    if let Some(v)=&mut feed.player{v.error=false;v.changed=true;if !v.live{v.seek_to=Some(v.pos);}}
                }
                self.settings=e.settings();self.engine_error.clear();self.d.engine=Some(e);
                applied
            }
            Err(error)=>{self.engine_error=error;self.popup=Dialog::Engine;false}
        }
    }
    fn plugin_row(ui:&mut Ui,plugin:Option<&obs::Plugin>){
        let (row,hover)=ui.allocate_exact_size(vec2(452.,22.),Sense::hover());
        let col=|x,width|r(row.left()+x,row.top(),width,row.height());
        if let Some(m)=plugin{
            let color=match m.status{"Cargado"=>TEAL,"OBS completo"=>PREVIEW,_=>C::from_rgb(244,195,123)};
            left(ui,col(3.,179.),&m.name,13.,true,INK);
            left(ui,col(193.,60.),m.origin,12.,false,SOFT);
            ui.painter().circle_filled(pos2(row.left()+267.,row.center().y),3.,color);
            left(ui,col(277.,175.),m.status,12.,false,color);
            hover.on_hover_text(&m.name);
        }else{
            for (x,label) in [(3.,"Complemento"),(193.,"Origen"),(264.,"Estado")]{
                left(ui,col(x,130.),label,12.,true,SOFT);
            }
        }
    }
    fn preferences(&mut self,ui:&mut Ui){
        ui.horizontal(|ui|{
            for (index,label) in ["Imagen y sonido","Complementos","Mesa"].iter().enumerate(){
                ui.selectable_value(&mut self.settings_tab,index,*label);
            }
            if ui.button("Acerca de PAMPA").clicked(){self.popup=Dialog::About;}
        });
        ui.separator();
        if let Some(e)=&self.d.engine {
            ui.label(RichText::new(format!("OBS {}   ·   {} de {} complementos cargados",e.version(),e.plugins().len(),e.modules().len())).strong().color(TEAL));
        }
        match self.settings_tab {
            0=>{
                ui.label("Resolución de salida");
                ui.horizontal(|ui|{
                    for (w,h) in studio::Settings::SIZES{
                        if ui.selectable_label(self.settings.width==w,format!("{w} × {h}")).clicked(){
                            self.settings.width=w;self.settings.height=h;
                        }
                    }
                });
                ui.label("Cuadros por segundo");
                ui.horizontal(|ui|{for n in studio::Settings::SPEEDS{ui.selectable_value(&mut self.settings.fps,n,n.to_string());}});
                ui.label("Audio estéreo");
                ui.horizontal(|ui|{
                    for n in studio::Settings::RATES{ui.selectable_value(&mut self.settings.rate,n,if n==48000{"48 kHz"}else{"44,1 kHz"});}
                });
                ui.separator();
                ui.label(RichText::new("La imagen y el sonido se pausarán unos segundos al aplicar los cambios.").size(12.).color(SOFT));
                if self.d.busy(){ui.colored_label(PREVIEW,"Detené las salidas para cambiar estos ajustes.");}
                if ui.add_enabled(!self.d.busy() && self.d.engine.is_some(),Button::new(RichText::new("Guardar y aplicar").strong().color(BASE)).fill(TEAL).min_size(vec2(ui.available_width(),32.))).clicked(){
                    if self.settings==self.d.options() || self.connect_engine(self.settings){
                        match self.settings.store(){
                            Ok(())=>self.say("Ajustes guardados en el perfil de PAMPA."),
                            Err(_)=>self.say("Se aplicó el formato, pero no se pudo guardar el perfil.")
                        }
                    }
                }
            }
            1=>{
                ui.add(TextEdit::singleline(&mut self.plugin_filter).hint_text("Buscar complemento").desired_width(462.));
                let query=self.plugin_filter.trim().to_lowercase();
                if let Some(engine)=&self.d.engine{
                    Self::plugin_row(ui,None);
                    ui.separator();
                    ScrollArea::vertical().id_salt("plugin-list").max_height(295.).show(ui,|ui|{
                        let mut any=false;
                        for m in engine.modules().iter().filter(|p|p.name.to_lowercase().contains(&query)){
                            any=true;
                            Self::plugin_row(ui,Some(m));
                        }
                        if !any {ui.label("No hay complementos con ese nombre.");}
                    });
                }
                ui.label(RichText::new("Los paneles de «OBS completo» se usan en la ventana de OBS Studio.").size(12.).color(SOFT));
            }
            _=>{
                ui.add(Slider::new(&mut self.d.p.quick,50..=3000).step_by(50.).suffix(" ms").text("Pase rápido"));
                ui.checkbox(&mut self.mixer,"Mostrar mezclador de audio");
                let mut listen=self.d.monitor;
                if ui.checkbox(&mut listen,"Escuchar la salida en este equipo").changed(){self.listen();}
                ui.separator();
                ui.label("1–9    Elegir previa       Espacio    Corte");
                ui.label("Enter    Pase rápido       B    A negro (800 ms)");
                ui.label("F11    Pantalla completa");
                ui.label("Doble clic en una entrada para editarla. Los botones 1–4 activan capas.");
            }
        }
        if ui.button("Cerrar").clicked(){self.popup=Dialog::None;}
    }

    fn request_devices(&mut self){
        let draft=matches!(self.popup,Dialog::Edit(_)).then_some(&self.edit);
        if let Some(engine)=self.d.engine.as_mut(){self.device_panel.request(engine,draft);}
    }
    fn prepare_devices(&mut self,ctx:&Context){
        let active=match self.popup{
            Dialog::Add|Dialog::Practice=>Some(self.popup),
            Dialog::Edit(_) if matches!(self.edit.kind,Kind::Device(..))=>Some(self.popup),
            _=>None,
        };
        if self.device_dialog!=active{
            self.device_dialog=active;
            self.device_panel=Default::default();
            if active.is_some(){self.request_devices();}
        }
        self.device_panel.poll();
        if self.device_panel.loading(){ctx.request_repaint_after(Duration::from_millis(15));}
    }
    fn device_status(&mut self,ui:&mut Ui){
        if self.d.engine.is_none(){ui.label("Conectá el motor para buscar dispositivos.");return}
        ui.horizontal(|ui|{
            if ui.add_enabled(!self.device_panel.loading(),Button::new("Actualizar")).clicked(){self.request_devices();}
            if self.device_panel.loading(){ui.spinner();ui.label("Buscando…");}
            else if self.device_panel.failed{ui.colored_label(RED,"Falló la búsqueda. Tocá Actualizar.");}
            else if self.device_panel.devices().is_empty(){ui.label("No se encontraron dispositivos.");}
        });
    }
    fn dialogs(&mut self,ctx:&Context){
        self.prepare_devices(ctx);
        let state=self.popup;
        let title=match state{
            Dialog::About=>"Acerca de PAMPA",Dialog::Practice=>"Práctica de PAMPA con dos cámaras",Dialog::None=>return,Dialog::Save=>"Guardar colección de OBS",Dialog::New=>"Nueva colección",Dialog::Load=>"Abrir colección de OBS",Dialog::Add=>"Añadir entrada",
            Dialog::Engine=>"Motor y salidas",Dialog::Scenes=>"Escenas de producción",Dialog::Capture=>"Capturar pantalla o ventana",
            Dialog::Edit(_)=>"Ajustes de entrada",Dialog::Settings=>"Ajustes de la mesa",Dialog::Effect(_)=>"Configurar transición",Dialog::Stream=>"Transmitir por RTMP",Dialog::StopRec=>"Finalizar grabación"
        };
        let mut open=true;
        let editor=matches!(state,Dialog::Edit(_));
        let window=eg::Window::new(title).id(Id::unique(if editor{"input-dialog"}else{"dialog"}));
        let window=if editor{window.default_height((ctx.viewport_rect().height()-90.).clamp(400.,680.))}else{window};
        window.anchor(Align2::CENTER_CENTER,Vec2::ZERO).collapsible(false).resizable(false).open(&mut open).show(ctx,|ui|{
            ui.set_width(if state==Dialog::Settings{472.}else{394.});ui.spacing_mut().item_spacing=vec2(8.,9.);ui.spacing_mut().interact_size.y=29.;
            let button=|ui:&mut Ui,text:&str|ui.add_sized([390.,32.],Button::new(RichText::new(text).color(BASE).strong()).fill(TEAL)).clicked();
            match state{
                Dialog::About=>{
                    ui.set_width(444.);
                    ui.add_space(4.);
                    ui.horizontal(|ui|{
                        let (rect,_)=ui.allocate_exact_size(vec2(29.,29.),Sense::hover());
                        for (i,h) in [14.,28.,20.,10.].into_iter().enumerate(){
                            fill(ui,r(rect.left()+i as f32*7.,rect.center().y-h/2.,4.,h),2,TEAL);
                        }
                        ui.label(RichText::new(PRODUCT).strong().size(21.).color(INK));
                    });
                    ui.label(RichText::new(EXPANSION).color(TEAL).size(14.));
                    ui.separator();
                    ui.label(RichText::new(NOTICE).size(15.).color(INK));
                    ui.label("PAMPA, OBS Studio y libobs se distribuyen bajo la Licencia Pública General de GNU, versión 2 o posterior (GPL-2.0-or-later).");
                    ui.separator();
                    ui.horizontal(|ui|{
                        ui.small(format!("Versión {}",env!("CARGO_PKG_VERSION")));
                        ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                            if ui.button("Cerrar").clicked(){self.popup=Dialog::None;}
                        });
                    });
                }
                Dialog::Save=>{
                    ui.label("Nombre de la colección");
                    ui.add(TextEdit::singleline(&mut self.save_name).desired_width(380.).char_limit(70));
                    ui.small("Se guardará en el perfil privado de PAMPA para abrirla también en OBS completo.");
                    if button(ui,"Guardar colección"){self.persist(false);}
                    if self.collection_file.is_some() && ui.button("Guardar como copia nueva").clicked(){self.persist(true);}
                    if ui.button("Guardar y exportar proyecto .pampa…").clicked()&&self.persist(false)
                        &&let Some(file)=self.collection_file.clone(){
                        self.task(move||{
                            let Some(target)=rfd::FileDialog::new().add_filter("Proyecto de PAMPA",&["pampa"]).set_file_name("Proyecto.pampa").save_file() else{return Task::Cancelled};
                            if !target.extension().is_some_and(|v|v.eq_ignore_ascii_case("pampa")){return Task::Message("Usá la extensión .pampa para el proyecto.");}
                            match std::fs::read(file).and_then(|data|studio::replace_file(&target,&data)){
                                Ok(())=>Task::Message("Proyecto exportado. Los medios siguen en sus carpetas."),
                                Err(_)=>Task::Message("No se pudo exportar el proyecto."),
                            }
                        });
                    }
                }
                Dialog::Capture=>{
                    ui.horizontal(|ui|{
                        for (window,name) in [(false,"Pantallas"),(true,"Ventanas")]{
                            if ui.selectable_label(self.capture_window==window,name).clicked(){self.capture_window=window;self.targets=self.d.engine.as_ref().unwrap().choices(window);}
                        }
                        if ui.button("Actualizar").clicked(){self.targets=self.d.engine.as_ref().unwrap().choices(self.capture_window);}
                    });
                    ui.label("Elegí qué mostrar en la previa. La captura empieza al elegir una fuente.");
                    if self.targets.is_empty(){ui.label("No se encontraron fuentes disponibles.");}
                    ScrollArea::vertical().max_height(330.).show(ui,|ui|{
                        for (label,key) in self.targets.clone(){
                            if ui.add_sized([385.,32.],Button::new(&label).truncate()).on_hover_text(&label).clicked(){
                                self.add(Source::new(&label,Kind::Display(key,self.capture_window)));
                            }
                        }
                    });
                }
                Dialog::Scenes=>{
                    ui.label("Guardá la entrada y las capas de Programa para recuperarlas juntas.");
                    ui.add(TextEdit::singleline(&mut self.scene_name).desired_width(380.).char_limit(48).hint_text("Nombre de la escena"));
                    if button(ui,"Guardar escena actual"){
                        let name=self.scene_name.trim().to_string();
                        self.d.remember(if name.is_empty(){format!("Escena {}",self.d.p.scenes.len()+1)}else{name});
                        self.scene_name.clear();
                    }
                    ui.separator();
                    ScrollArea::vertical().max_height(330.).show(ui,|ui|{
                        let mut del=None;
                        for (i,sc) in self.d.p.scenes.clone().into_iter().enumerate(){
                            ui.horizontal(|ui|{
                                ui.add_sized([197.,28.],Label::new(sc.title).truncate());
                                if ui.button("Al programa").clicked(){self.d.recall(i);self.popup=Dialog::None;}
                                if ui.button("Quitar").clicked(){del=Some(i);}
                            });
                        }
                        if let Some(i)=del{self.d.p.scenes.remove(i);}
                    });
                    ui.label("Guardá la colección para abrir estas escenas también en OBS.");
                    if ui.button("Guardar colección…").clicked(){self.save();}
                }
                Dialog::Engine=>{
                    if let Some(engine)=&mut self.d.engine{
                        ui.label(RichText::new(format!("OBS {}   ·   {:.1} fps",engine.version(),engine.fps())).color(TEAL).strong());
                        let v=engine.settings();
                        ui.label(format!("{} × {}  ·  H.264 + AAC  ·  {} kHz estéreo",v.width,v.height,v.rate as f32/1000.));
                        if ui.button(format!("Ver complementos  ·  {} cargados",engine.plugins().len())).clicked(){
                            self.settings=engine.settings();self.settings_tab=1;self.popup=Dialog::Settings;
                        }
                        ui.separator();
                        ui.add_enabled_ui(engine.rec.is_none(),|ui|{
                            ui.add(Slider::new(&mut engine.quality,14..=30).text("Calidad de grabación (CRF)"));
                            ui.small("Un valor menor guarda más detalle y ocupa más espacio.");
                        });
                        ui.add_enabled_ui(engine.stream.is_none(),|ui|{ui.add(Slider::new(&mut engine.bitrate,800..=12000).step_by(100.).suffix(" kb/s").text("Transmisión"));});
                    }else{
                        ui.label(RichText::new("OBS no está disponible").color(PREVIEW));
                        ui.label(&self.engine_error);
                        ui.hyperlink_to("Descargar OBS Studio para Windows ↗","https://obsproject.com/download");
                        if ui.button("Volver a intentar").clicked(){self.connect_engine(studio::Settings::read());}
                    }
                    if self.d.engine.is_some(){
                        ui.separator();
                        ui.label("PAMPA guardará la colección y liberará las cámaras. Al cerrar OBS se recuperarán las escenas del perfil privado.");
                        if button(ui,"Abrir en OBS completo"){self.open_desktop();}
                    }
                }
                Dialog::Practice=>{
                    ui.label(RichText::new("1   Webcam de la notebook     ·     2   Smart Connect").strong().color(PREVIEW));
                    ui.label("Activá la opción de cámara web en Smart Connect. El video en bucle y la imagen seguirán disponibles aunque falte una cámara.");
                    ui.separator();
                    ui.label("En los ajustes de cámara, usá Actualizar para repetir la búsqueda y Aceptar para aplicar. Cancelar conserva la señal actual.");
                    ui.label(RichText::new("Prueba de 30 minutos").strong().color(TEAL));
                    for line in [
                        "1. Elegí cada entrada en Previa. Probá GO, Corte, los pases, la barra manual y A negro con su vuelta.",
                        "2. Activá y quitá las cuatro capas. Hablá, mové el volumen del micrófono y probá silencio.",
                        "3. Desconectá y reconectá el teléfono con el video en Programa. Comprobá el aviso y la recuperación automática.",
                        "4. Guardá la colección y abrila en OBS completo. Al cerrarlo, revisá que vuelvan la imagen y el audio."
                    ]{ui.label(line);}
                    ui.separator();
                    ui.label("Guardá antes los cambios de tu mesa actual.");
                    if self.device_panel.loading(){ui.horizontal(|ui|{ui.spinner();ui.label("Buscando…");});}
                    else if button(ui,"Abrir práctica"){self.open_practice();}
                    if ui.button("Guardar colección actual…").clicked(){self.save();}
                }
                Dialog::New|Dialog::Load=>{
                    ui.label("Se reemplazará la mesa actual. Guardá primero los cambios que quieras mantener.");
                    if ui.button("Guardar colección actual…").clicked(){self.save();}
                    if button(ui,"Práctica · webcam y Smart Connect"){self.popup=Dialog::Practice;}
                    if state==Dialog::New{
                        if button(ui,"Empezar con una señal negra"){self.replace(Project::blank(),"Sin título".into());self.popup=Dialog::None;}
                        if ui.button("Restaurar escenas de ejemplo").clicked(){self.replace(Project::demo(),"Estudio 01".into());self.popup=Dialog::None;}
                    }else{
                        ui.separator();
                        ui.label("Colecciones del perfil PAMPA");
                        let files=self.collections.clone();
                        if files.is_empty(){ui.small("Aún no guardaste colecciones.");}
                        ScrollArea::vertical().max_height(235.).show(ui,|ui|{
                            for file in files{
                                if file.file_name().is_some_and(|n|n=="PAMPA - Practica dos camaras.json"){continue}
                                let stem=file.file_stem().unwrap_or_default().to_string_lossy();
                                if ui.add_sized([384.,30.],Button::new(stem.trim_start_matches("PAMPA - "))).clicked(){
                                    self.load_collection(file);
                                    break;
                                }
                            }
                        });
                        if button(ui,"Importar una colección o proyecto…"){self.open();self.popup=Dialog::None;}
                    }
                }
                Dialog::Add=>{
                    if button(ui,"Elegir videos, imágenes o audio…"){self.popup=Dialog::None;self.task(||{let Some(paths)=rfd::FileDialog::new().add_filter("Medios",&["mp4","avi","mov","m4v","mkv","webm","png","jpg","jpeg","bmp","gif","webp","wav","mp3","m4a","flac","ogg"]).pick_files()else{return Task::Cancelled};Task::Added(paths)});}
                    ui.label("También podés arrastrar archivos a la mesa.");
                    if self.d.engine.is_some()&&ui.button("Capturar pantalla o ventana con OBS…").clicked(){
                        self.capture_window=false;self.targets=self.d.engine.as_ref().unwrap().choices(false);self.popup=Dialog::Capture;
                    }
                    ui.separator();
                    ui.horizontal(|ui|{
                        if ui.button("Título o zócalo").clicked(){self.edit=Source::new("Título",Kind::Title("Nombre".into(),"Descripción".into(),[92,221,218]));self.popup=Dialog::Edit(usize::MAX);}
                        if ui.button("Color sólido").clicked(){self.edit=Source::new("Color",Kind::Matte([26,102,161]));self.popup=Dialog::Edit(usize::MAX);}
                        if ui.button("Barras de color").clicked(){self.add(Source::new("Barras de color",Kind::Bars));}
                    });
                    ui.separator();
                    if self.d.engine.is_some(){
                        let mut selection=None;
                        ui.collapsing("Navegador, NDI y otras fuentes de OBS",|ui|{
                            ScrollArea::vertical().max_height(190.).id_salt("plugin-sources").show(ui,|ui|{
                                for (name,id) in self.device_panel.inputs().iter().cloned(){
                                    if matches!(id.as_str(),"image_source"|"color_source_v3"|"ffmpeg_source"|"dshow_input"|"monitor_capture"|"window_capture"|"wasapi_input_capture"){continue}
                                    if ui.button(&name).clicked(){selection=Some((name,id));}
                                }
                                ui.small("NDI aparece cuando su complemento está instalado.");
                            });
                        });
                        if let Some((name,id))=selection{
                            let mut source=Source::new(&name,Kind::External(id.clone()));
                            source.original=serde_json::json!({"id":id,"versioned_id":id,"settings":{}});
                            self.edit=source;self.popup=Dialog::Edit(usize::MAX);
                        }
                    }
                    ui.label("Cámaras y micrófonos");
                    self.device_status(ui);
                    ScrollArea::vertical().max_height(150.).id_salt("add-devices").show(ui,|ui|{
                        for (name,key,video) in self.device_panel.devices(){
                            if ui.button(format!("{}  ·  {name}",if *video{"Cámara"}else{"Audio"})).clicked(){
                                self.edit=Source::device(name,key,*video);
                                self.popup=Dialog::Edit(usize::MAX);
                            }
                        }
                    });
                }
                Dialog::Edit(i)=>{
                    let new=i==usize::MAX;
                    let is_device=matches!(self.edit.kind,Kind::Device(..));
                    ScrollArea::vertical().id_salt("input-editor").max_height((ctx.viewport_rect().height()-180.).clamp(225.,555.)).show(ui,|ui|{
                    ui.label("Nombre de entrada");ui.add(TextEdit::singleline(&mut self.edit.name).char_limit(64).desired_width(380.));
                    if is_device{self.device_status(ui);}
                    let mut switched=false;
                    match &mut self.edit.kind{
                        Kind::Title(a,b,c)=>{ui.label("Texto principal");ui.add(TextEdit::singleline(a).desired_width(380.).char_limit(75));ui.label("Segunda línea");ui.add(TextEdit::singleline(b).desired_width(380.).char_limit(100));ui.horizontal(|ui|{ui.label("Acento");ui.color_edit_button_srgb(c);});}
                        Kind::Matte(c)=>{ui.horizontal(|ui|{ui.label("Color");ui.color_edit_button_srgb(c);});}
                        Kind::File(path)=>{ui.label(path.as_str());ui.checkbox(&mut self.edit.repeat,"Repetir al terminar");}
                        Kind::Display(..)=>{
                            if !new && ui.button("Reactivar captura").clicked(){
                                self.d.feeds[i].suspended=false;self.d.feeds[i].retry=0;self.popup=Dialog::None;
                            }
                        }
                        Kind::Landscape(_)=>{ui.label("Ilustración de muestra.");}
                        Kind::Device(current,video)=>{
                            let role=self.edit.original["private_settings"]["pampa"]["device_role"].as_str().unwrap_or("");
                            if !role.is_empty(){ui.label("Selección automática activa. Elegir un dispositivo fija esa entrada.");}
                            if *video && !current.is_empty() && !self.device_panel.loading() && !self.device_panel.failed && !self.device_panel.has_resolutions(){
                                ui.label(RichText::new("La cámara no informó resoluciones ni formatos. Se conservan sus ajustes.").color(SOFT));
                            }
                            for (label,key,cam) in self.device_panel.devices(){
                                if cam==video && ui.selectable_label(key==current,label).clicked() && key!=current{
                                    current.clone_from(key);
                                    self.edit.original["private_settings"]["pampa"]["device_role"]=serde_json::Value::Null;
                                    switched=true;
                                }
                            }
                        }
                        _=>()
                    }
                    if switched{self.request_devices();}
                    if matches!(self.edit.kind,Kind::File(_)|Kind::Device(..)|Kind::External(..)){
                        ui.checkbox(&mut self.edit.follow,"Activar audio al pasar a programa");ui.checkbox(&mut self.edit.muted,"Silenciar esta fuente");
                        ui.add(Slider::new(&mut self.edit.gain,0.0..=1.25).text("Volumen"));
                    }
                    if is_device{
                        self.device_panel.controls(ui,&mut self.edit,new);
                    }else if let Some(engine)=&self.d.engine{
                        engine.controls(ui,&mut self.edit,self.d.feeds.get(i).map(|f|f.id));
                    }
                    if self.d.engine.is_some()&&!self.edit.kind.title(){
                        ui.collapsing("Filtros de OBS y posición de la capa",|ui|{
                            let l=&mut self.edit.look;
                            ui.add(Slider::new(&mut l.brightness,-0.5..=0.5).text("Brillo"));
                            ui.add(Slider::new(&mut l.contrast,-1.0..=1.0).text("Contraste"));
                            ui.add(Slider::new(&mut l.saturation,-1.0..=1.0).text("Saturación"));
                            ui.checkbox(&mut l.key,"Quitar fondo verde");
                            if l.key{ui.add(Slider::new(&mut l.similarity,1..=1000).text("Similitud"));}
                            ui.checkbox(&mut l.pip,"Usar como imagen en imagen en las capas");
                            if l.pip{
                                ui.add(Slider::new(&mut l.scale,0.1..=1.).text("Tamaño"));
                                let mut custom=l.x>=0.;
                                if ui.checkbox(&mut custom,"Posición manual").changed(){l.x=if custom{0.5}else{-1.};l.y=l.x;}
                                if custom{ui.add(Slider::new(&mut l.x,0.0..=1.0).text("Horizontal"));ui.add(Slider::new(&mut l.y,0.0..=1.0).text("Vertical"));}
                            }
                            if ui.button("Restablecer filtros").clicked(){*l=Default::default();}
                            ui.label("Los cambios se ven en Programa al aplicar.");
                        });
                    }
                    });
                    ui.separator();
                    let mut accept=false;
                    let ready=!is_device||(!self.device_panel.loading()&&!self.device_panel.failed&&self.d.engine.is_some());
                    ui.horizontal(|ui|{
                        if !new&&self.d.feeds.len()>1 && ui.button(RichText::new("Quitar entrada").color(RED)).clicked(){
                            self.d.remove(i);self.popup=Dialog::None;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                            let title=if is_device{"Aceptar"}else if new{"Añadir a la mesa"}else{"Aplicar"};
                            let confirm=Button::new(RichText::new(title).color(BASE).strong()).fill(TEAL).min_size(vec2(112.,32.));
                            accept=ui.add_enabled(ready,confirm).clicked();
                            if ui.button("Cancelar").clicked(){self.popup=Dialog::None;}
                        });
                    });
                    if accept{
                        if is_device&&!new{self.device_panel.normalize(&mut self.edit,&self.d.p.sources[i]);}
                        if self.edit.name.trim().is_empty(){self.edit.name=self.edit.kind.label().into();}
                        if new{self.add(self.edit.clone());}else{match self.d.update_source(i,self.edit.clone()){Ok(())=>self.popup=Dialog::None,Err(e)=>self.say(e)}}
                    }
                }
                Dialog::Effect(i)=>{
                    let e=&mut self.d.p.effects[i];ui.horizontal(|ui|{for (j,name) in EFFECTS.iter().enumerate(){let label=self.d.engine.as_ref().map_or(*name,|obs|obs.effect_name(j as u8));ui.selectable_value(e,j as u8,label);}});
                    ui.add(Slider::new(&mut self.d.p.duration[i],50..=5000).step_by(50.).suffix(" ms").text("Duración"));
                    if i==0{ui.label("Este efecto también se usa con la barra manual.");}
                    if button(ui,"Listo"){self.popup=Dialog::None;}
                }
                Dialog::Settings=>{ self.preferences(ui); }
                Dialog::Stream=>{
                    ui.label("Dirección del servidor");ui.add(TextEdit::singleline(&mut self.stream).hint_text("rtmps://servidor/aplicación").desired_width(382.));
                    ui.label("Clave de transmisión");ui.add(TextEdit::singleline(&mut self.secret).password(true).desired_width(382.));
                    ui.label("Se enviará el programa con audio a este destino. La clave no se guarda en el proyecto.");
                    if button(ui,"Iniciar transmisión"){
                        let url=if self.secret.is_empty(){self.stream.trim().to_owned()}else{format!("{}/{}",self.stream.trim().trim_end_matches('/'),self.secret.trim())};
                        if !(url.starts_with("rtmp://")||url.starts_with("rtmps://"))||url.len()<10{self.say("Ingresá una dirección RTMP o RTMPS válida.");}else{
                            if let Some(engine)=&mut self.d.engine{
                                let (server,key)=if self.secret.trim().is_empty(){url.rsplit_once('/').unwrap_or((&url,""))}else{(self.stream.trim().trim_end_matches('/'),self.secret.trim())};
                                if key.is_empty()||!server.contains("://"){self.say("Ingresá el servidor y la clave de transmisión.");}
                                else{match engine.start(obs::Mode::Stream(server,key)){Ok(())=>{self.popup=Dialog::None;self.secret.clear();self.stream.clear();},Err(e)=>self.say(e)}}
                            }else{self.popup=Dialog::Engine;}
                        }
                    }
                }
                Dialog::StopRec=>{
                    ui.label("¿Querés detener la grabación y terminar de guardar el video?");
                    if button(ui,"Detener y guardar"){
                        let ok=if let Some(engine)=&mut self.d.engine{engine.stop(0)}else{false};
                        self.say(if ok{"Grabación guardada."}else{"No se pudo finalizar el archivo."});self.popup=Dialog::None;
                    }
                }
                _=>()
            }
        });
        if !open||ctx.input(|i|i.key_pressed(Key::Escape)){self.popup=Dialog::None;}
        if self.popup!=state && self.device_dialog.take().is_some(){self.device_panel=Default::default();}
    }
    fn keys(&mut self,ctx:&Context){
        if self.popup!=Dialog::None||ctx.text_edit_focused(){return}
        if ctx.input(|i|i.key_pressed(Key::F11)){self.fullscreen=!self.fullscreen;}
        if ctx.input(|i|i.key_pressed(Key::Escape)){self.fullscreen=false;}
        if ctx.input(|i|i.key_pressed(Key::Space)){self.d.cut();}
        if ctx.input(|i|i.key_pressed(Key::Enter)){self.d.begin(0,self.d.p.quick);}
        if ctx.input(|i|i.key_pressed(Key::B)){self.d.toggle_black();}
        if ctx.input(|i|i.modifiers.command&&i.key_pressed(Key::S)){self.save();}
        for (j,key) in [Key::Num1,Key::Num2,Key::Num3,Key::Num4,Key::Num5,Key::Num6,Key::Num7,Key::Num8,Key::Num9].iter().enumerate(){
            if ctx.input(|i|i.key_pressed(*key)){self.d.select(j);}
        }
        for file in ctx.input(|i|i.raw.dropped_files.clone()){self.import(file.path().to_path_buf());}
    }
}
fn meter(ui:&Ui,area:Rect,m:[f32;2],vertical:bool){
    let steps=if vertical{(area.height()/4.).floor() as usize}else{(area.width()/4.).floor() as usize};
    let n=steps.max(4);let gap=1.;
    for (j,v) in m.iter().enumerate(){
        let db=20.*v.max(0.00001).log10();let level=((db+60.)/60.).clamp(0.,1.);
        for k in 0..n{
            let t=k as f32/n as f32;
            let col=if t>0.9{RED}else if t>0.76{C::from_rgb(242,189,70)}else{C::from_rgb(69,212,133)};
            let q=if vertical{
                let h=area.height()/n as f32;let w=(area.width()-2.)*0.5;
                r(area.left()+(w+2.)*j as f32,area.bottom()-h*(k+1) as f32,w,h-gap)
            }else{
                let w=area.width()/n as f32;let h=(area.height()-1.)*0.5;
                r(area.left()+k as f32*w,area.top()+(h+1.)*j as f32,w-gap,h)
            };fill(ui,q,0,if t<level{col}else{col.gamma_multiply(0.17)});
        }
    }
}
impl eframe::App for App{
    fn logic(&mut self,ctx:&Context,_:&mut eframe::Frame){if !self.desktop_running{self.d.pump();}ctx.request_repaint_after(Duration::from_millis(15));}
    fn ui(&mut self,ui:&mut Ui,_:&mut eframe::Frame){
        let ctx=ui.ctx().clone();
        let was_full=self.fullscreen;
        self.poll();
        if self.desktop_running{
            fill(ui,ui.max_rect(),0,BASE);
            mid(ui,ui.max_rect(),"OBS completo está abierto · Cerralo para volver a PAMPA",19.,true,TEAL);
            return;
        }
        self.keys(&ctx);self.update_images(&ctx);
        let screen=ui.max_rect();let w=screen.width();let h=screen.height();
        fill(ui,screen,0,BASE);
        if self.fullscreen{
            picture(ui,screen,self.program());
            if hit(ui,screen,"exit",false).double_clicked(){self.fullscreen=false;}
        }else{
            if self.popup!=Dialog::None{ui.disable();}
            self.top(ui,w);
            let center=if w<1100.{125.}else{146.};
            let mw=(w-center-52.)*0.5;
            let height=(mw*9./16.+66.).min(h-363.).max(294.);
            let y=63.;
            self.monitor(ui,r(14.,y,mw,height),false);
            self.transitions(ui,r(26.+mw,y,center,height));
            self.monitor(ui,r(w-mw-14.,y,mw,height),true);
            self.inputs(ui,r(14.,y+height+13.,w-28.,h-y-height-79.));
            self.footer(ui,r(0.,h-54.,w,54.));
        }
        if was_full!=self.fullscreen{ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.fullscreen));}
        if self.full_out{
            let id=self.program();let mut close=false;
            ctx.show_viewport_immediate(ViewportId::from_hash_of("clean-output"),ViewportBuilder::default().with_title("PAMPA · Programa").with_inner_size([960.,540.]),|out,_|{
                picture(out,out.max_rect(),id);close=out.input(|i|i.viewport().close_requested()||i.key_pressed(Key::Escape));
                if out.input(|i|i.key_pressed(Key::F11)){out.ctx().send_viewport_cmd(ViewportCommand::Fullscreen(!out.input(|i|i.viewport().fullscreen.unwrap_or(false))));}
            });if close{self.full_out=false;}
        }
        self.dialogs(&ctx);
        if !self.d.notice.is_empty(){let s=std::mem::take(&mut self.d.notice);self.say(s);}
        if Instant::now()<self.until{
            let p=ctx.layer_painter(LayerId::new(Order::Tooltip,Id::unique("notification")));
            let label=p.layout(self.msg.clone(),font(14.,true),INK,535.);
            let b=Rect::from_center_size(pos2(w/2.,h-93.),label.size()+vec2(36.,24.));
            p.rect_filled(b,6,C::from_rgb(39,64,72));p.rect_stroke(b,6,Stroke::new(1.,TEAL),StrokeKind::Inside);
            p.galley(b.min+vec2(18.,12.),label,INK);
        }
        self.draws+=1;
        if self.shot.is_some(){ctx.request_repaint();}
        if self.draws>=120&&let Some(file)=self.shot.take(){
            let end=ctx.clone();ctx.request_screenshot(move|img|{
                let rgba=img.pixels.iter().flat_map(|p|p.to_array()).collect::<Vec<_>>();
                if let Some(folder)=file.parent(){let _=std::fs::create_dir_all(folder);}
                if let Err(e)=image::save_buffer(&file,&rgba,img.width() as u32,img.height() as u32,image::ColorType::Rgba8){eprintln!("{e}");}
                end.send_viewport_cmd(ViewportCommand::Close);end.request_repaint();
            });
        }
    }
}
fn main()->eframe::Result{
    if std::env::args_os().any(|v|v=="--prepare-practice"){
        let format=studio::Settings::read();
        let devices=obs::Engine::with_settings(format).map(|e|e.devices()).unwrap_or_default();
        if let Err(err)=practice::setup(&devices,format){eprintln!("{err}");std::process::exit(1);}
        return Ok(());
    }
    let shot=std::env::args_os().skip_while(|p|p!="--screenshot").nth(1).map(PathBuf::from);
    let mut vp=ViewportBuilder::default().with_inner_size([1360.,808.]).with_min_inner_size([970.,675.]).with_title(PRODUCT);
    if shot.is_some(){
        vp=vp.with_active(false);
        #[cfg(windows)]{vp=vp.with_window_level(WindowLevel::AlwaysOnBottom);}
    }
    let options=eframe::NativeOptions{viewport:vp,
        #[cfg(target_os="macos")]
        event_loop_builder:if shot.is_some(){Some(Box::new(|builder|{use winit::platform::macos::EventLoopBuilderExtMacOS;builder.with_activate_ignoring_other_apps(false);} ))}else{None},
        ..Default::default()};
    eframe::run_native(PRODUCT,options,Box::new(move|cc|Ok(Box::new(App::new(cc,shot))))) 
}
#[cfg(test)]
mod ui_tests {
    use super::*;
    use eframe::App as _;
    #[test]
    fn published_shortcuts_drive_the_desk() {
        let sheet: serde_json::Value = serde_json::from_str(include_str!("../mechanics.json")).unwrap();
        let ctx = Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = App::new(&cc, None);
        let press = |app: &mut App, action: &str| {
            let rows = sheet["values"].as_array().unwrap();
            let row = rows.iter().find(|row| row["name"] == action).unwrap();
            let key = match row["value"].as_str().unwrap() {
                "Espacio" => Key::Space,
                "Enter" => Key::Enter,
                "B" => Key::B,
                "F11" => Key::F11,
                unknown => panic!("Tecla sin identificar para {action}: {unknown}"),
            };
            for pressed in [true, false] {
                let event = Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: Modifiers::NONE };
                let raw = RawInput { events: vec![event], ..Default::default() };
                let mut output = ctx.run_ui(raw, |ui| app.keys(ui.ctx()));
                output.textures_delta.clear();
            }
        };
        let prev = app.d.p.preview;
        press(&mut app, "Tecla de corte");
        assert_eq!(app.d.p.program, prev);
        press(&mut app, "Tecla de pase rápido");
        assert!(app.d.trans.is_some());
        press(&mut app, "Tecla para ir a negro o volver");
        assert!(app.d.black);
        press(&mut app, "Tecla para ir a negro o volver");
        assert!(!app.d.black);
        press(&mut app, "Tecla de pantalla completa");
        assert!(app.fullscreen);
    }
    // Measure only egui dialog work, using the real driver list without starting a second capture.
    #[test] #[ignore]
    fn camera_dialog_timing(){
        let ctx=Context::default();
        let cc=eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app=App::new(&cc,None);
        let engine=obs::Engine::with_settings(studio::Settings::default()).unwrap();
        let devices=engine.devices();
        let (name,key,_)=devices.iter().find(|(label,_,v)|*v&&label.contains("USB2.0 VGA UVC"))
            .or_else(||devices.iter().find(|(_,_,v)|*v)).cloned().expect("Se necesita una cámara para esta medición");
        eprintln!("Cámara de la prueba {name}");
        app.d.engine=Some(engine);
        let mut source=Source::new(&name,Kind::Device(key.clone(),true));
        source.original=serde_json::json!({"id":"dshow_input","versioned_id":"dshow_input","settings":{"video_device_id":key,"last_video_device_id":key}});
        let i=app.d.feeds.len();
        app.d.add(source).unwrap();
        app.edit_source(i);
        let draw=|app:&mut App|{
            let input=eg::RawInput{screen_rect:Some(r(0.,0.,1360.,808.)),..Default::default()};
            let start=Instant::now();
            let mut out=ctx.run_ui(input,|_|app.dialogs(&ctx));out.textures_delta.clear();
            start.elapsed().as_secs_f64()*1000.
        };
        let first=draw(&mut app);
        let start=Instant::now();
        while app.device_panel.loading(){
            assert!(start.elapsed()<Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(4));
            draw(&mut app);
        }
        assert!(!app.device_panel.failed);
        assert!(app.device_panel.devices().iter().any(|d|d.1==key));
        for key in ["res_type","resolution","video_format","frame_interval"]{
            assert!(app.device_panel.has_field(key),"Falta la propiedad {key}");
        }
        let (sizes,formats)=app.device_panel.supported_modes();
        eprintln!("Cámaras enumeradas por OBS {}, con Windows {}",app.device_panel.native_devices(),app.device_panel.devices().len());
        eprintln!("Caché de cámara con {sizes} resoluciones y {formats} combinaciones de formato");
        if sizes>0{assert!(formats>0);}
        eprintln!("Carga inicial en segundo plano {:.1} ms",start.elapsed().as_secs_f64()*1000.);
        for _ in 0..6{draw(&mut app);}
        let mut times:Vec<_>=(0..100).map(|_|draw(&mut app)).collect();
        assert!(app.popup==Dialog::Edit(i));
        assert_eq!(app.device_panel.requests,1);
        assert_eq!(app.edit.original,app.d.p.sources[i].original);
        app.d.update_source(i,app.edit.clone()).unwrap();
        assert_eq!(app.d.feeds[i].revision,0);
        app.edit.original["settings"]["res_type"]=serde_json::json!(1);
        draw(&mut app);
        assert!(app.d.p.sources[i].original["settings"]["res_type"].is_null());
        assert_eq!(app.device_panel.requests,1);
        app.edit.original["settings"]["res_type"]=serde_json::json!(0);
        app.edit.original["settings"]["resolution"]=serde_json::json!("640x480");
        app.device_panel.normalize(&mut app.edit,&app.d.p.sources[i]);
        assert_eq!(app.edit.original,app.d.p.sources[i].original);
        app.request_devices();
        assert_eq!(app.device_panel.requests,2);
        app.popup=Dialog::None;
        draw(&mut app);
        assert!(!app.device_panel.loading());
        std::fs::write("target/dialogo.csv",times.iter().enumerate().map(|(i,t)|format!("{},{:.6}\n",i+1,t)).collect::<String>()).unwrap();
        times.sort_by(f64::total_cmp);
        eprintln!("Diálogo ms, 100 cuadros, primero {first:.3}, promedio {:.3}, mediana {:.3}, p95 {:.3}, máximo {:.3}",times.iter().sum::<f64>()/100.,(times[49]+times[50])/2.,times[94],times[99]);
    }
    #[test]
    fn branding_and_license(){
        for doc in [include_str!("../README.md"),include_str!("../CREDITS.md")]{
            assert!(doc.contains(NOTICE));
            assert!(doc.contains("GPL-2.0-or-later"));
        }
        assert_eq!(env!("CARGO_PKG_NAME"),"pampa");
        assert_eq!(PRODUCT,"PAMPA Streaming Software");
    }
    #[test]
    fn buttons_and_dialogs(){
        let ctx=Context::default();let cc=eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app=App::new(&cc,None);let mut frame=eframe::Frame::_new_kittest();
        let mut draw=|app:&mut App,events:Vec<Event>|{
            let raw=eg::RawInput{screen_rect:Some(r(0.,0.,1360.,808.)),events,..Default::default()};
            let mut out=ctx.run_ui(raw,|ui|app.ui(ui,&mut frame));out.textures_delta.clear();
        };
        draw(&mut app,vec![]);
        let mut click=|app:&mut App,x,y|{
            let pos=pos2(x,y);draw(app,vec![Event::PointerMoved(pos)]);
            for pressed in [true,false]{draw(app,vec![Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);}
        };
        click(&mut app,610.,604.);assert_eq!(app.d.p.preview,2);
        click(&mut app,674.,133.);assert_eq!(app.d.p.program,2);assert_eq!(app.d.p.preview,0);
        click(&mut app,829.,696.);assert!(app.d.p.overlays[0].is_none());
        click(&mut app,680.,434.);assert!(app.d.black);
        click(&mut app,738.,181.);assert!(app.popup==Dialog::Effect(0));
        app.popup=Dialog::None;click(&mut app,90.,775.);assert!(app.popup==Dialog::Add);
        app.popup=Dialog::None;click(&mut app,660.,22.);assert!(app.popup==Dialog::Practice);
        app.popup=Dialog::None;click(&mut app,61.,22.);assert!(app.popup==Dialog::About);
        draw(&mut app,vec![]);
    }
}
