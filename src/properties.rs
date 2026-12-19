//! Present the properties exposed by OBS, including third-party sources and filters.
use super::*;
use crate::desk::{Source,Kind};
use eframe::egui::{self as eg,Ui};
use serde_json::Value;

#[derive(Clone)]
struct Field {
    key:String,title:String,kind:i32,range:(f64,f64),options:Vec<(String,Value)>,password:bool,default:Value,
}
impl Field {
    fn show(&self,ui:&mut Ui,values:&mut Value){self.show_options(ui,values,&self.options);}
    fn show_options(&self,ui:&mut Ui,values:&mut Value,options:&[(String,Value)]){
        let mut value=values.get(&self.key).cloned().unwrap_or_else(||self.default.clone());
        let before=value.clone();
        match self.kind{
            1=>{let mut b=value.as_bool().unwrap_or(false); if ui.checkbox(&mut b,&self.title).changed(){value=json!(b);}}
            2|3=>{
                let mut n=value.as_f64().unwrap_or_default();
                if ui.add(eg::DragValue::new(&mut n).speed(if self.kind==2{1.}else{0.01}).range(self.range.0..=self.range.1).prefix(format!("{}   ",self.title))).changed(){
                    value=if self.kind==2{json!(n.round() as i64)}else{json!(n)};
                }
            }
            4|5=>{
                let mut s=value.as_str().unwrap_or_default().to_string();
                ui.label(&self.title);
                if ui.add(eg::TextEdit::singleline(&mut s).password(self.password).desired_width(340.)).changed(){value=json!(s);}
                if self.kind==5&&ui.button("Elegir archivo…").clicked()&&let Some(path)=rfd::FileDialog::new().pick_file(){value=json!(path.to_string_lossy());}
            }
            6=>{
                let current=options.iter().find(|(_,v)|v==&value).map_or("Elegir…",|(name,_)|name.as_str());
                ui.label(&self.title);
                eg::ComboBox::from_id_salt(&self.key).width(310.).selected_text(current).show_ui(ui,|ui|{
                    for (label,item) in options{ui.selectable_value(&mut value,item.clone(),label);}
                });
            }
            7|13=>{
                let mut bytes=(value.as_u64().unwrap_or(0xffffffff) as u32).to_le_bytes();
                ui.horizontal(|ui|{ui.label(&self.title);if ui.color_edit_button_srgba_unmultiplied(&mut bytes).changed(){
                    if self.kind==7{bytes[3]=255;}value=json!(u32::from_le_bytes(bytes));
                }});
            }
            _=>{}
        }
        if value!=before{values[&self.key]=value;}
    }
}

type Options=Vec<(String,Value)>;
unsafe fn choices(a:&Api,p:P)->Options{
    if p.is_null(){return vec![]}
    let format=(a.obs_property_list_format)(p);
    let mut out=vec![];
    for i in 0..(a.obs_property_list_item_count)(p){
        if (a.obs_property_list_item_disabled)(p,i){continue}
        let label=text((a.obs_property_list_item_name)(p,i));
        let value=match format{
            1=>json!((a.obs_property_list_item_int)(p,i)),
            2=>json!((a.obs_property_list_item_float)(p,i)),
            3=>json!(text((a.obs_property_list_item_string)(p,i))),
            _=>continue
        };
        out.push((label,value));
    }
    out
}

#[derive(Default)]
struct Modes{
    rates:Options,
    formats:HashMap<i64,Options>,
}
type Capabilities=HashMap<String,Modes>;

// Resolve dependent choices on the worker using only the detached property
// object already enumerated by DirectShow. No device or source is created.
unsafe fn capture_modes(a:&Api,props:P,data:P,defaults:&Value,modes:&mut Capabilities){
    let res=(a.obs_properties_get)(props,c"resolution".as_ptr());
    let rate=(a.obs_properties_get)(props,c"frame_interval".as_ptr());
    let fmt=(a.obs_properties_get)(props,c"video_format".as_ptr());
    if res.is_null()||rate.is_null()||fmt.is_null(){return}
    let preferred=defaults["frame_interval"].as_i64().unwrap_or(0);
    (a.obs_data_set_int)(data,c"video_format".as_ptr(),defaults["video_format"].as_i64().unwrap_or(0));
    for (_,resolution) in choices(a,res){
        let Some(size)=resolution.as_str() else{continue};
        (a.obs_data_set_string)(data,c"resolution".as_ptr(),string(size).as_ptr());
        (a.obs_data_set_int)(data,c"frame_interval".as_ptr(),preferred);
        (a.obs_property_modified)(res,data);
        let rates=choices(a,rate);
        let mut formats=HashMap::new();
        for interval in rates.iter().filter_map(|(_,n)|n.as_i64()).chain(std::iter::once(preferred)){
            if formats.contains_key(&interval){continue}
            (a.obs_data_set_int)(data,c"frame_interval".as_ptr(),interval);
            (a.obs_property_modified)(rate,data);
            formats.insert(interval,choices(a,fmt));
        }
        modes.insert(size.to_owned(),Modes{rates,formats});
    }
}
unsafe fn read_fields(a:&Api,props:P,defaults:&Value,out:&mut Vec<Field>,depth:usize){
    if props.is_null()||depth>6{return;}
    let mut prop=(a.obs_properties_first)(props);
    while !prop.is_null(){
        let p=prop;
        if !(a.obs_property_next)(&mut prop){prop=nil();}
        if !(a.obs_property_visible)(p)||!(a.obs_property_enabled)(p){continue}
        let kind=(a.obs_property_get_type)(p);
        if kind==12{read_fields(a,(a.obs_property_group_content)(p),defaults,out,depth+1);continue}
        if !matches!(kind,1..=7|13){continue}
        let key=text((a.obs_property_name)(p));let title=text((a.obs_property_description)(p));
        if key.is_empty()||title.is_empty(){continue}
        let range=match kind{
            2=>((a.obs_property_int_min)(p) as f64,(a.obs_property_int_max)(p) as f64),
            3=>((a.obs_property_float_min)(p),(a.obs_property_float_max)(p)),_=>(0.,1.)
        };
        let options=if kind==6{choices(a,p)}else{vec![]};
        let default=defaults[&key].clone();
        out.push(Field{key,title,kind,range,options,password:kind==4&&(a.obs_property_text_type)(p)==1,default});
    }
}
impl Api{
    pub fn types(&self,filters:bool)->Vec<(String,String)>{unsafe{
        let a=self;
        let enum_types=if filters{a.obs_enum_filter_types}else{a.obs_enum_input_types};
        let mut id=std::ptr::null();
        let mut result=vec![];
        let mut i=0;
        while enum_types(i,&mut id){
            i+=1;let key=text(id);
            if key.starts_with("pampa_")||key.is_empty(){continue}
            let flags=(a.obs_get_source_output_flags)(id);
            if flags & (1<<8)!=0 && flags & 3 == 0 {continue;}
            let label=text((a.obs_source_get_display_name)(id));
            if !label.is_empty(){
                if let Some(row)=result.iter_mut().find(|r:&&mut (String,String)|r.0==label){row.1=key;}
                else{result.push((label,key));}
            }
        }
        result.sort();result
    }}
    fn fields(&self,id:&str,src:P,values:&Value)->Vec<Field>{
        self.describe(id,src,values,None)
    }
    fn describe(&self,id:&str,src:P,values:&Value,modes:Option<&mut Capabilities>)->Vec<Field>{unsafe{
        let a=self;let key=string(id);
        let props=if src.is_null(){(a.obs_get_source_properties)(key.as_ptr())}else{(a.obs_source_properties)(src)};
        if props.is_null(){return vec![]}
        let data=Data(a,(a.obs_get_source_defaults)(key.as_ptr()));
        let defaults:Value=if data.1.is_null(){json!({})}else{serde_json::from_str(&text((a.obs_data_get_json_with_defaults)(data.1))).unwrap_or(json!({}))};
        let mut merged=defaults.clone();
        if let Some(map)=values.as_object(){for (k,v) in map{merged[k]=v.clone();}}
        let do_apply=a.data(merged);
        (a.obs_properties_apply_settings)(props,do_apply.1);
        let mut out=vec![];
        read_fields(a,props,&defaults,&mut out,0);
        if let Some(modes)=modes{capture_modes(a,props,do_apply.1,&defaults,modes);}
        (a.obs_properties_destroy)(props);out
    }}
}

// This worker owns every temporary OBS handle. The frontend receives data only.
use std::{collections::HashMap,sync::{mpsc,OnceLock}};
type Types=Vec<(String,String)>;
#[derive(Default)]
struct Snapshot{
    devices:Vec<crate::practice::Device>,
    modes:Capabilities,
    fields:Vec<Field>,
    filters:HashMap<String,Vec<Field>>,
}
fn type_id(raw:&Value)->&str{
    raw["versioned_id"].as_str().filter(|s|!s.is_empty()).or_else(||raw["id"].as_str()).unwrap_or("")
}
fn filter_key(f:&Value,index:usize)->String{
    f["uuid"].as_str().map(str::to_owned).unwrap_or_else(||format!("{}-{index}",type_id(f)))
}
impl Snapshot{
    fn collect(a:&Api,draft:Option<Source>)->Self{
        let mut copy=Self::default();
        if let Some(ref s)=draft{
            let id=type_id(&s.original);
            if !id.is_empty() && matches!(s.kind,Kind::File(..)|Kind::Display(..)|Kind::External(..)){
                copy.fields=a.fields(id,nil(),&s.original["settings"]);
            }
            for (i,f) in s.original["filters"].as_array().into_iter().flatten().enumerate(){
                let id=type_id(f);
                if !id.is_empty()&&f["private_settings"]["pampa_look"]!=true{
                    copy.filters.insert(filter_key(f,i),a.fields(id,nil(),&f["settings"]));
                }
            }
            if !matches!(s.kind,Kind::Device(..)){return copy}
        }
        for (cam,base,property) in [(true,"dshow_input","video_device_id"),(false,"wasapi_input_capture","device_id")]{
            let mut values=json!({});
            if let Some(ref s)=draft{
                let Kind::Device(key,video)=&s.kind else{continue};
                if *video!=cam{continue}
                if s.original["settings"].is_object(){values=s.original["settings"].clone();}
                values[property]=json!(key);
                // Query the complete custom controls on detached settings.
                // The actual mode stays untouched until the user accepts.
                if cam{values["res_type"]=json!(1);}
            }
            let id=unsafe{a.latest(base)};
            let fields=a.describe(&id,nil(),&values,(cam&&draft.is_some()).then_some(&mut copy.modes));
            if let Some(list)=fields.iter().find(|f|f.key==property){
                for (title,key) in &list.options{
                    if let Some(key)=key.as_str().filter(|v|!v.is_empty()) && !title.is_empty(){
                        copy.devices.push((title.clone(),key.to_owned(),cam));
                    }
                }
            }
            if draft.is_some(){copy.fields=fields;}
        }
        if draft.as_ref().is_none_or(|s|!s.kind.mic()){crate::devices::supplement(&mut copy.devices);}
        copy
    }
}

type FilterReply=Result<Vec<Field>,String>;
enum Job{
    Describe(Option<Source>,mpsc::Sender<Snapshot>),
    Filter(Value,mpsc::Sender<FilterReply>),
    Capture(bool,mpsc::Sender<Types>),
    Stop,
}
#[derive(Default)]
struct Catalog{
    inputs:Types,
    filters:Types,
}
#[derive(Clone)]
pub(super) struct Queries{
    tx:mpsc::Sender<Job>,
    catalog:Arc<OnceLock<Catalog>>,
}
impl Queries{
    pub(super) fn capture(&self,window:bool)->mpsc::Receiver<Types>{
        let (tx,rx)=mpsc::channel();
        let _=self.tx.send(Job::Capture(window,tx));rx
    }
}
pub(super) struct Worker{
    pub(super) client:Queries,
    handle:Option<thread::JoinHandle<()>>,
}
fn selected_filter(a:&Api,f:&Value)->FilterReply{unsafe{
    let id=type_id(f);
    let name=f["name"].as_str().unwrap_or("Filtro");
    let active=a.source(id,name,f["settings"].clone())?;
    // Only the filter the operator selected is instantiated. Its private
    // editing instance is never attached to the program or the camera.
    let fields=a.fields(id,active,&f["settings"]);
    (a.obs_source_release)(active);
    Ok(fields)
}}
impl Worker{
    pub(super) fn start(api:Api)->Self{
        let (tx,rx)=mpsc::channel::<Job>();
        let client=Queries{tx,catalog:Default::default()};
        let catalog=client.catalog.clone();
        let handle=thread::spawn(move||{
            let _com=DeviceThread::enter();
            // One enumeration per engine lifetime, using registered labels only.
            let _=catalog.set(Catalog{filters:api.types(true),inputs:api.types(false)});
            while let Ok(job)=rx.recv(){
                match job{
                    Job::Stop=>break,
                    Job::Describe(draft,reply)=>{let _=reply.send(Snapshot::collect(&api,draft));}
                    Job::Filter(data,reply)=>{let _=reply.send(selected_filter(&api,&data));}
                    Job::Capture(window,reply)=>{
                        let id=unsafe{api.latest(if window{"window_capture"}else{"monitor_capture"})};
                        let property=if window{c"window"}else{c"monitor_id"};
                        let _=reply.send(api.options(&id,property));
                    }
                }
            }
        });
        Self{client,handle:Some(handle)}
    }
}
impl Drop for Worker{
    fn drop(&mut self){
        let _=self.client.tx.send(Job::Stop);
        if let Some(handle)=self.handle.take(){let _=handle.join();}
    }
}

#[derive(Default)]
pub struct DevicePanel{
    copy:Snapshot,
    client:Option<Queries>,
    pending:Option<mpsc::Receiver<Snapshot>>,
    adding:HashMap<String,mpsc::Receiver<FilterReply>>,
    errors:HashMap<String,String>,
    pub failed:bool,
    #[cfg(test)]pub requests:usize,
}
impl DevicePanel{
    pub fn request(&mut self,engine:&Studio,source:Option<&Source>){
        #[cfg(test)] {self.requests+=1;}
        let (tx,rx)=mpsc::channel();
        self.copy=Snapshot::default();
        self.adding.clear();
        self.errors.clear();
        self.failed=false;
        self.pending=Some(rx);
        self.client=Some(engine.queries.clone());
        let _=engine.queries.tx.send(Job::Describe(source.cloned(),tx));
    }
    pub fn poll(&mut self){
        if let Some(rx)=&self.pending{
            match rx.try_recv(){
                Ok(copy)=>self.copy=copy,
                Err(mpsc::TryRecvError::Empty)=>return,
                Err(mpsc::TryRecvError::Disconnected)=>self.failed=true,
            }
            self.pending=None;
        }
        self.adding.retain(|id,rx|{
            let result=match rx.try_recv(){
                Ok(result)=>result,
                Err(mpsc::TryRecvError::Empty)=>return true,
                Err(mpsc::TryRecvError::Disconnected)=>Err("Se interrumpió la carga del filtro.".into()),
            };
            match result{
                Ok(fields)=>{self.copy.filters.insert(id.clone(),fields);}
                Err(error)=>{self.errors.insert(id.clone(),error);}
            }
            false
        });
    }
    pub fn loading(&self)->bool{self.pending.is_some()||self.client.as_ref().is_some_and(|q|q.catalog.get().is_none())}
    pub fn adding(&self)->bool{!self.adding.is_empty()}
    pub fn ready(&self)->bool{!self.loading()&&!self.adding()&&!self.failed&&self.errors.is_empty()}
    pub fn inputs(&self)->&[(String,String)]{
        self.client.as_ref().and_then(|q|q.catalog.get()).map_or(&[],|c|c.inputs.as_slice())
    }
    fn choose(&mut self,edit:&mut Source,title:&str,key:&str){
        let Some(client)=&self.client else{return};
        let base=key.rsplit_once("_v").filter(|(_,v)|v.parse::<u32>().is_ok()).map_or(key,|(b,_)|b);
        let uuid=uuid::Uuid::new_v4().to_string();
        let filter=json!({"name":title,"id":base,"versioned_id":key,"settings":{},"enabled":true,"uuid":uuid});
        let (tx,rx)=mpsc::channel();
        let _=client.tx.send(Job::Filter(filter.clone(),tx));
        self.adding.insert(uuid,rx);
        if !edit.original["filters"].is_array(){edit.original["filters"]=json!([]);}
        edit.original["filters"].as_array_mut().unwrap().push(filter);
    }
    fn remove(&mut self,filters:&mut Vec<Value>,i:usize){
        let key=filter_key(&filters[i],i);
        self.adding.remove(&key);
        self.copy.filters.remove(&key);
        self.errors.remove(&key);
        filters.remove(i);
    }
    pub fn has_resolutions(&self)->bool{!self.copy.modes.is_empty()}
    pub fn devices(&self)->&[crate::practice::Device]{&self.copy.devices}
    pub fn normalize(&self,draft:&mut Source,original:&Source){
        // A setting may have an implicit driver default. A round trip
        // through another value must not turn it into a capture update.
        if draft.kind!=original.kind{return}
        if let Some(map)=draft.original["settings"].as_object_mut(){
            let base=&original.original["settings"];
            if matches!(draft.kind,Kind::Device(_,true)) && base["res_type"].as_i64().unwrap_or(0)==0
                && map.get("res_type").and_then(Value::as_i64).unwrap_or(0)==0{
                for key in ["resolution","video_format","frame_interval"]{
                    if let Some(v)=base.get(key){map.insert(key.into(),v.clone());}else{map.remove(key);}
                }
            }
            for field in &self.copy.fields{
                if original.original["settings"].get(&field.key).is_none() && map.get(&field.key)==Some(&field.default){
                    map.remove(&field.key);
                }
            }
        }
    }
    #[cfg(test)]pub fn native_devices(&self)->usize{
        self.copy.fields.iter().find(|f|f.key=="video_device_id").map_or(0,|f|f.options.len())
    }
    #[cfg(test)]pub fn supported_modes(&self)->(usize,usize){
        (self.copy.modes.len(),self.copy.modes.values().map(|m|m.formats.values().map(Vec::len).sum::<usize>()).sum())
    }
    #[cfg(test)]pub fn has_field(&self,key:&str)->bool{self.copy.fields.iter().any(|f|f.key==key)}
    pub fn controls(&mut self,ui:&mut Ui,edit:&mut Source,new:bool){
        if self.failed{ui.label("No se pudieron cargar las propiedades.");return}
        if self.loading(){
            if !matches!(edit.kind,Kind::Device(..)){ui.horizontal(|ui|{ui.spinner();ui.label("Cargando…");});}
            return
        }
        let copy=&self.copy;
        if !copy.fields.is_empty(){
            let render=|ui:&mut Ui,edit:&mut Source|{
                let raw=&mut edit.original;
                eg::ScrollArea::vertical().id_salt("source-fields").max_height(202.).show(ui,|ui|{
                    for field in &copy.fields{
                        if matches!(edit.kind,Kind::Device(..)) && matches!(field.key.as_str(),"video_device_id"|"device_id"){continue}
                        if copy.modes.is_empty() && matches!(edit.kind,Kind::Device(_,true))
                            && matches!(field.key.as_str(),"res_type"|"resolution"|"frame_interval"|"video_format"){continue}
                        if matches!(edit.kind,Kind::Device(_,true)) && matches!(field.key.as_str(),"resolution"|"frame_interval"|"video_format") && raw["settings"]["res_type"].as_i64().unwrap_or(0)==0{continue}
                        if matches!(edit.kind,Kind::File(..)) && matches!(field.key.as_str(),"file"|"local_file"|"looping"){continue}
                        if matches!(edit.kind,Kind::Device(_,true)){
                            let settings=&mut raw["settings"];
                            let modes=settings["resolution"].as_str().and_then(|size|copy.modes.get(size));
                            let options=match (field.key.as_str(),modes){
                                ("frame_interval",Some(mode))=>&mode.rates,
                                ("video_format",Some(mode))=>{
                                    let interval=settings["frame_interval"].as_i64().or_else(||copy.fields.iter().find(|f|f.key=="frame_interval")?.default.as_i64());
                                    interval.and_then(|i|mode.formats.get(&i)).unwrap_or(&field.options)
                                }
                                _=>&field.options
                            };
                            let before=settings[&field.key].clone();
                            field.show_options(ui,settings,options);
                            if before!=settings[&field.key]{
                                match field.key.as_str(){
                                    "res_type" if settings["res_type"]==1 && settings["resolution"].as_str().is_none_or(str::is_empty)=>{
                                        if let Some((_,value))=copy.fields.iter().find(|f|f.key=="resolution").and_then(|f|f.options.first()){
                                            settings["resolution"]=value.clone();
                                        }
                                    }
                                    "resolution"|"frame_interval"=>{
                                        // libobs merges settings, so reset incompatible dependent
                                        // values explicitly, using the driver's defaults.
                                        for dependent in ["frame_interval","video_format"]{
                                            if field.key!=dependent && let Some(f)=copy.fields.iter().find(|f|f.key==dependent){
                                                settings[dependent]=f.default.clone();
                                            }
                                        }
                                    }
                                    _=>()
                                }
                            }
                        }else{field.show(ui,&mut raw["settings"]);}
                    }
                });
            };
            if new{render(ui,edit);}
            else{
                let header=eg::CollapsingHeader::new("Propiedades de la fuente en OBS");
                #[cfg(test)]let header=header.default_open(!crate::filter_tests::RUN.get());
                header.show(ui,|ui|render(ui,edit));
            }
        }
        let filters_header=eg::CollapsingHeader::new("Filtros de complementos");
        #[cfg(test)]let filters_header=filters_header.default_open(crate::filter_tests::RUN.get());
        filters_header.show(ui,|ui|{
            #[cfg(test)]crate::filter_tests::popup(ui);
            let mut choice=None;
            eg::ComboBox::from_id_salt("add-filter").width(338.).selected_text("Añadir filtro de OBS…").show_ui(ui,|ui|{
                let Some(catalog)=self.client.as_ref().and_then(|q|q.catalog.get()) else{return};
                #[cfg(test)]crate::filter_tests::list(catalog.filters.len());
                for (title,key) in &catalog.filters{
                    if ui.selectable_label(false,title).clicked(){choice=Some((title.clone(),key.clone()));}
                }
            });
            if let Some((title,key))=choice{self.choose(edit,&title,&key);}
            let Some(filters)=edit.original.get_mut("filters").and_then(Value::as_array_mut) else{return};
            let mut remove=None;
            eg::ScrollArea::vertical().id_salt("filter-fields").max_height(184.).show(ui,|ui|{
                for (i,f) in filters.iter_mut().enumerate(){
                    if f["private_settings"]["pampa_look"]==true{continue;}
                    let name=f["name"].as_str().unwrap_or("Filtro").to_owned();
                    let key=filter_key(f,i);
                    ui.push_id(&key,|ui|{
                        ui.horizontal(|ui|{
                            let mut active=f["enabled"].as_bool().unwrap_or(true);
                            if ui.checkbox(&mut active,&name).changed(){f["enabled"]=json!(active);}
                            if ui.small_button("Quitar").clicked(){remove=Some(i);}
                        });
                        if let Some(fields)=self.copy.filters.get(&key){
                            for field in fields{field.show(ui,&mut f["settings"]);}
                        }else if let Some(error)=self.errors.get(&key){
                            ui.colored_label(crate::RED,error);
                        }else if self.adding.contains_key(&key){
                            ui.horizontal(|ui|{ui.spinner();ui.label("Cargando…");}).response.scroll_to_me(None);
                        }else{ui.small("Este filtro no ofrece opciones editables.");}
                    });
                }
            });
            if let Some(i)=remove{self.remove(filters,i);}
        });
    }
}
#[cfg(test)]
impl Engine{
    pub fn types(&self,filters:bool)->Types{self.core.api.types(filters)}
}
