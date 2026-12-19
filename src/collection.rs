//! OBS scene collections. Native sources, scene items, IDs and order are the
//! authoritative data. Only controls specific to this desk use private_settings.
use crate::{art, desk::{Feed, Kind, Project, Scene, Source}, studio::{self, Settings}};
use serde_json::{Value as Json, json};
use std::{collections::HashSet, fs, path::{Path, PathBuf}};
use uuid::Uuid;

pub fn directory() -> PathBuf { studio::config().join("basic/scenes") }
pub fn list() -> Vec<PathBuf> {
    let mut files:Vec<_> = fs::read_dir(directory()).into_iter().flatten().flatten()
        .filter(|e| e.file_type().is_ok_and(|ty| ty.is_file()))
        .map(|e|e.path()).filter(|p|p.extension().is_some_and(|s|s.eq_ignore_ascii_case("json"))).collect();
    files.sort();
    files
}
pub fn active() -> Option<PathBuf> {
    let text=fs::read_to_string(studio::config().join("user.ini")).ok()?;
    let file=studio::read_ini(&text,"Basic","SceneCollectionFile")?;
    list().into_iter().find(|p|p.file_name().is_some_and(|v|v==file) || p.file_stem().is_some_and(|v|v==file))
}
pub fn new_path(name:&str)->PathBuf {
    let stem:String=name.chars().filter(|c| c.is_alphanumeric()||" -_".contains(*c)).take(60).collect();
    let stem=stem.trim();
    let stem=if stem.is_empty(){"Estudio"}else{stem};
    let mut file=directory().join(format!("PAMPA - {stem}.json"));
    let mut i=2;
    while file.exists(){ file=directory().join(format!("PAMPA - {stem} ({i}).json")); i+=1; }
    file
}
pub fn select(path:&Path,name:&str)->Result<(),String>{
    if path.parent()!=Some(directory().as_path()){return Err("Elegí una colección del perfil de PAMPA.".into())}
    let file=path.file_name().and_then(|s|s.to_str()).ok_or("Nombre de colección no válido.")?;
    studio::select_scene(file,name).map_err(|_|"No se pudo activar la colección de OBS.".into())
}
fn text<'a>(v:&'a Json,key:&str)->&'a str { v[key].as_str().unwrap_or_default() }
fn array(v:&Json)->&[Json]{v.as_array().map(|a|a.as_slice()).unwrap_or_default()}
fn object(value:&mut Json){
    if !value.is_object(){*value=json!({});}
}
fn name_for(names:&mut HashSet<String>,suggestion:&str)->String{
    let base=suggestion.trim();
    let base=if base.is_empty(){"Entrada"}else{base};
    let mut name=base.to_string();
    let mut i=2;
    while !names.insert(name.to_lowercase()){name=format!("{base} ({i})");i+=1;}
    name
}
fn node(original:&Json,name:&str,id:&str)->Json{
    let mut obj=original.clone();
    object(&mut obj);
    obj["name"]=json!(name);
    if text(&obj,"uuid").is_empty(){obj["uuid"]=json!(Uuid::new_v4().to_string());}
    if text(&obj,"id")!=id{
        obj["id"]=json!(id);
        obj["versioned_id"]=json!(if id=="color_source"{"color_source_v3"}else{id});
        obj["settings"]=json!({});
    }
    object(&mut obj["settings"]);
    object(&mut obj["private_settings"]);
    for (key,val) in [("enabled",json!(true)),("volume",json!(1.0)),("balance",json!(0.5)),("mixers",json!(if id=="scene"{0}else{255}))]{
        if obj.get(key).is_none(){obj[key]=val;}
    }
    obj
}
fn graphic(s:&Source,dir:&Path)->Result<String,String>{
    // Render the demo illustrations and titles once as normal OBS image sources.
    fs::create_dir_all(dir).map_err(|_|"No se pudo crear la carpeta de imágenes.")?;
    let private=&s.original["private_settings"]["pampa"];
    if private["graphic"]==json!(s.kind) {
        let old=Path::new(text(private,"file"));
        if old.parent()==Some(dir)&&old.is_file(){return Ok(old.to_string_lossy().into_owned());}
    }
    let frame=Feed::open(&s.kind)?.frame;
    let file=dir.join(format!("{}.png",Uuid::new_v4()));
    let result=if s.kind.title(){
        let mut rgba=Vec::with_capacity(art::W*art::H*4);
        for pixel in frame.chunks_exact(3){rgba.extend_from_slice(pixel);rgba.push(if pixel==[0,0,0]{0}else{255});}
        image::save_buffer(&file,&rgba,art::W as u32,art::H as u32,image::ColorType::Rgba8)
    }else{
        image::save_buffer(&file,&frame,art::W as u32,art::H as u32,image::ColorType::Rgb8)
    };
    result.map_err(|_|"No se pudo escribir la imagen de la escena.")?;
    Ok(file.to_string_lossy().replace('\\',"/"))
}
pub(crate) fn source(s:&Source,name:&str,dir:&Path,settings:Settings)->Result<Json,String>{
    let mut custom=s.original["private_settings"]["pampa"].clone();
    object(&mut custom);custom["follow"]=json!(s.follow);custom["look"]=json!(s.look);
    let (id,changes)=match &s.kind {
        Kind::Landscape(_)|Kind::Bars|Kind::Title(..)=>{
            let path=graphic(s,dir)?;
            custom["graphic"]=json!(s.kind);custom["file"]=json!(path);
            ("image_source",json!({"file":path}))
        }
        Kind::Matte(rgb)=>{
            let color=u32::from_le_bytes([rgb[0],rgb[1],rgb[2],255]);
            ("color_source",json!({"color":color,"width":settings.width,"height":settings.height}))
        }
        Kind::File(path)=>{
            let ext=Path::new(path).extension().unwrap_or_default().to_string_lossy().to_lowercase();
            if matches!(ext.as_str(),"jpg"|"jpeg"|"png"|"bmp") && text(&s.original,"id")!="ffmpeg_source"{
                ("image_source",json!({"file":path}))
            }else{("ffmpeg_source",json!({"is_local_file":true,"local_file":path,"looping":s.repeat}))}
        }
        Kind::Device(id,true)=>("dshow_input",json!({"video_device_id":id,"last_video_device_id":id})),
        Kind::Device(id,false)=>("wasapi_input_capture",json!({"device_id":id})),
        Kind::Display(id,true)=>("window_capture",json!({"window":id})),
        Kind::Display(id,false)=>("monitor_capture",json!({"monitor_id":id})),
        Kind::External(id)=>(id.as_str(),json!({})),
    };
    let mut obj=node(&s.original,name,id);
    for (key,value) in changes.as_object().unwrap(){obj["settings"][key]=value.clone();}
    obj["private_settings"]["pampa"]=custom;
    let mut filters=array(&obj["filters"]).iter().filter(|row|row["private_settings"]["pampa_look"]!=true).cloned().collect::<Vec<_>>();
    let mut managed=|id:&str,name:&str,props:Json|{
        let previous=array(&obj["filters"]).iter().find(|r|r["private_settings"]["pampa_look"]==true&&r["id"]==id);
        let uuid=previous.and_then(|r|r["uuid"].as_str()).map(str::to_owned).unwrap_or_else(||Uuid::new_v4().to_string());
        filters.push(json!({"name":name,"uuid":uuid,"id":id,"versioned_id":format!("{id}_v2"),"settings":props,"enabled":true,"private_settings":{"pampa_look":true}}));
    };
    let l=&s.look;
    if l.key{managed("chroma_key_filter","Croma PAMPA",json!({"key_color_type":"green","similarity":l.similarity,"smoothness":80,"spill":100}));}
    if (l.contrast,l.brightness,l.saturation)!=(0.,0.,0.){
        managed("color_filter","Color PAMPA",json!({"contrast":l.contrast,"brightness":l.brightness,"saturation":l.saturation}));
    }
    if !filters.is_empty() || obj.get("filters").is_some(){obj["filters"]=Json::Array(filters);}
    obj["volume"]=json!(s.gain);
    obj["muted"]=json!(s.muted);
    Ok(obj)
}
fn scene(original:&Json,name:&str,base:usize,overlays:[Option<usize>;4],p:&Project,sources:&[Json],v:Settings,card:bool)->Json{
    let mut out=node(original,name,"scene");
    let managed=original.is_null()||original["private_settings"]["pampa"]["managed"]==true;
    // Preserve OBS-created transforms, nested scenes, groups, hidden items and plugin filters.
    if !managed{return out}
    let mut items=vec![];
    for (slot,index) in std::iter::once((None,base)).chain(overlays.into_iter().enumerate().filter_map(|(n,i)|i.map(|i|(Some(n),i)))){
        let Some(input)=sources.get(index) else {continue};
        let s=&p.sources[index];
        let w=v.width as f32;
        let h=v.height as f32;
        let mut size=1.;
        let (mut x,mut y)=(0.,0.);
        if let Some(n)=slot {
            if s.kind.title(){y=-(n as f32)*140.*h/art::H as f32;}
            else if s.look.pip{
                size=s.look.scale.clamp(0.1,1.);
                let dx=w*(1.-size);let dy=h*(1.-size);
                let gap=30.*w/art::W as f32;
                x=if s.look.x>=0.{s.look.x*dx}else if n%2==0{dx-gap}else{gap};
                y=if s.look.y>=0.{s.look.y*dy}else if n<2{gap}else{dy-gap};
            }
        }
        let old=array(&original["settings"]["items"]).iter().find(|item|item["source_uuid"]==input["uuid"]);
        let mut item=old.cloned().unwrap_or_else(||json!({
            "id":items.len()+1,"visible":true,"locked":false,"align":5,"rot":0.0,
            "pos":{"x":x,"y":y},"scale":{"x":1.0,"y":1.0},"bounds_type":2,"bounds_align":0,
            "bounds":{"x":w*size,"y":h*size},"private_settings":{}
        }));
        item["name"]=input["name"].clone();item["source_uuid"]=input["uuid"].clone();
        object(&mut item["private_settings"]);
        item["private_settings"]["pampa_slot"]=json!(slot);
        items.push(item);
    }
    for (i,s) in p.sources.iter().enumerate(){
        if !s.follow && i!=base && !overlays.contains(&Some(i)) && !matches!(s.kind,Kind::Title(..)|Kind::Matte(..)|Kind::Landscape(_)|Kind::Bars){
            items.push(json!({"id":items.len()+1,"name":sources[i]["name"],"source_uuid":sources[i]["uuid"],"visible":true,
                "pos":{"x":v.width*2,"y":0},"scale":{"x":1.0,"y":1.0},"align":5,"private_settings":{"pampa_audio":true}}));
        }
    }
    out["settings"]["id_counter"]=json!(items.len());
    out["settings"]["items"]=json!(items);
    out["private_settings"]["pampa"]=json!({"managed":true,"card":card});
    out
}
pub fn encode(p:&Project,title:&str,assets:&Path,settings:Settings)->Result<Json,String>{
    if !p.validate(){return Err("La colección tiene entradas o medios no válidos.".into())}
    let mut doc=p.collection.clone();object(&mut doc);
    let mut names=HashSet::new();
    let mut sources=vec![];
    for s in &p.sources{
        let name=name_for(&mut names,&s.name);
        sources.push(source(s,&name,assets,settings)?);
    }
    let mut scenes=vec![];
    let mut cards=vec![0;p.sources.len()];
    for (i,s) in p.sources.iter().enumerate(){
        if s.kind.mic() && p.sources.iter().any(|s|!s.kind.mic()){continue;}
        cards[i]=scenes.len();
        let old=text(&s.card,"name");
        let label=if old.is_empty(){format!("Entrada {} · {}",i+1,s.name)}else{old.to_string()};
        let name=name_for(&mut names,&label);
        let overlays=if i==p.program{p.overlays}else{[None;4]};
        scenes.push(scene(&s.card,&name,i,overlays,p,&sources,settings,true));
    }
    let card_count=scenes.len();
    for sc in &p.scenes{
        if sc.program>=sources.len(){return Err("Una escena apunta a una entrada ausente.".into())}
        let name=name_for(&mut names,&sc.title);
        scenes.push(scene(&sc.original,&name,sc.program,sc.overlays,p,&sources,settings,false));
    }
    let matching=|i:usize,program:bool|{
        let refs=if program{p.overlays}else{[None;4]};
        let active=p.scenes.iter().position(|sc|sc.program==i && sc.overlays==refs);
        let index=active.map_or(cards[i],|id|card_count+id);
        scenes[index]["name"].clone()
    };
    doc["current_program_scene"]=matching(p.program,true);
    doc["current_scene"]=matching(p.preview,false);
    scenes[0]["private_settings"]["pampa"]["desk"]=json!({"duration":p.duration,"effects":p.effects,"quick":p.quick,"master":p.master,"mute":p.muted});
    doc["scene_order"]=Json::Array(scenes.iter().map(|sc|json!({"name":sc["name"]})).collect());
    sources.extend(scenes);
    doc["sources"]=Json::Array(sources);
    doc["name"]=json!(title);
    if doc.get("version").is_none(){doc["version"]=json!(2);}
    for key in ["groups","transitions","quick_transitions","saved_projectors","canvases"]{
        if doc.get(key).is_none(){doc[key]=json!([]);}
    }
    if doc.get("modules").is_none(){doc["modules"]=json!({});}
    if doc.get("current_transition").is_none(){doc["current_transition"]=json!("Desvanecimiento");}
    if doc.get("transition_duration").is_none(){doc["transition_duration"]=json!(p.quick);}
    Ok(doc)
}

fn restore_source(raw:Json)->Source{
    let settings=&raw["settings"];
    let id=text(&raw,"id");
    let custom=&raw["private_settings"]["pampa"];
    let external=||Kind::External(id.to_string());
    let kind=match id{
        "image_source"|"ffmpeg_source"=>{
            let path=text(settings,if id=="image_source"{"file"}else{"local_file"});
            let original=serde_json::from_value::<Kind>(custom["graphic"].clone()).ok();
            if text(custom,"file")==path && let Some(k @ (Kind::Landscape(_)|Kind::Bars|Kind::Title(..)))=original{k}
            else if Path::new(path).is_file(){Kind::File(path.into())}else{external()}
        }
        "color_source"|"color_source_v3"=>{
            let [r,g,b,_]=(settings["color"].as_u64().unwrap_or(0) as u32).to_le_bytes();
            Kind::Matte([r,g,b])
        }
        "dshow_input"=>Kind::Device(text(settings,"video_device_id").into(),true),
        "wasapi_input_capture"=>Kind::Device(text(settings,"device_id").into(),false),
        "monitor_capture"=>Kind::Display(text(settings,"monitor_id").into(),false),
        "window_capture"=>Kind::Display(text(settings,"window").into(),true),
        _=>external()
    };
    let mut src=Source::new(text(&raw,"name"),kind);
    src.gain=raw["volume"].as_f64().unwrap_or(1.).clamp(0.,2.) as f32;
    src.muted=raw["muted"].as_bool().unwrap_or(false);
    src.follow=custom["follow"].as_bool().unwrap_or(src.follow);
    src.repeat=settings["looping"].as_bool().unwrap_or(false);
    src.look=serde_json::from_value(custom["look"].clone()).unwrap_or_default();
    src.original=raw;
    src
}
pub fn decode(mut doc:Json)->Result<Project,String>{
    let rows=doc.get_mut("sources").and_then(Json::as_array_mut).ok_or("Falta la lista de fuentes de OBS.")?;
    let mut p=Project::blank();p.sources.clear();
    let mut scenes=vec![];
    for row in std::mem::take(rows){
        if !row.is_object()||text(&row,"id").is_empty(){return Err("Una fuente de OBS no tiene tipo.".into())}
        if row["id"]=="scene"{scenes.push(row);}
        else{p.sources.push(restore_source(row));}
    }
    if scenes.is_empty(){return Err("No hay escenas de OBS en este archivo.".into())}
    if p.sources.is_empty(){p.sources.push(Source::new("Negro",Kind::Matte([0;3])));}
    if p.sources.len()>64{return Err("Esta colección tiene más de 64 entradas. Podés abrirla en OBS completo.".into());}
    let order=array(&doc["scene_order"]);
    scenes.sort_by_key(|s|order.iter().position(|n|n["name"]==s["name"]).unwrap_or(usize::MAX));
    for raw in scenes{
        let meta=&raw["private_settings"]["pampa"];
        let controls=&meta["desk"];
        if controls.is_object(){
            if let Ok(v)=serde_json::from_value(controls["duration"].clone()){p.duration=v;}
            if let Ok(v)=serde_json::from_value(controls["effects"].clone()){p.effects=v;}
            if let Ok(v)=serde_json::from_value(controls["quick"].clone()){p.quick=v;}
            if let Ok(v)=serde_json::from_value(controls["master"].clone()){p.master=v;}
            if let Ok(v)=serde_json::from_value(controls["mute"].clone()){p.muted=v;}
        }
        let mut base=None;let mut overlays=[None;4];
        for item in array(&raw["settings"]["items"]){
            if item["visible"]==false || item["private_settings"]["pampa_audio"]==true{continue}
            let uuid=text(item,"source_uuid");
            let index=p.sources.iter().position(|s|!uuid.is_empty()&&text(&s.original,"uuid")==uuid)
                .or_else(||p.sources.iter().position(|s|text(&s.original,"name")==text(item,"name")));
            if let Some(index)=index{
                if base.is_none(){base=Some(index);}
                else if let Some(slot)=item["private_settings"]["pampa_slot"].as_u64().filter(|&n|n<4){
                    overlays[slot as usize]=Some(index);
                }else if let Some(slot)=overlays.iter_mut().find(|s|s.is_none()){*slot=Some(index);}
            }
        }
        let program=base.unwrap_or(0);
        if raw["name"]==doc["current_scene"]{p.preview=program;}
        if raw["name"]==doc["current_program_scene"]{p.program=program;p.overlays=overlays;}
        if meta["card"]==true && base.is_some() && p.sources[program].card.is_null(){p.sources[program].card=raw;}
        else{p.scenes.push(Scene{title:text(&raw,"name").into(),program,overlays,original:raw});}
    }
    p.collection=doc;
    if !p.validate(){return Err("La colección contiene un ajuste que no se puede usar.".into());}
    Ok(p)
}
pub fn read(path:&Path)->Result<(Project,String),String>{
    let data=fs::read_to_string(path).map_err(|_|"No se pudo abrir la colección.")?;
    let doc:Json=serde_json::from_str(data.trim_start_matches('\u{feff}')).map_err(|_|"No se pudo leer el archivo de escenas.")?;
    if doc.get("program").is_some() && doc.get("scene_order").is_none(){
        let p=serde_json::from_value::<Project>(doc).map_err(|_|"El proyecto anterior no es válido.")?;
        return Ok((p,path.file_stem().unwrap_or_default().to_string_lossy().into_owned()))
    }
    let name=text(&doc,"name").to_owned();
    Ok((decode(doc)?,if name.is_empty(){"Colección".into()}else{name}))
}
pub fn save(p:&mut Project,title:&str,file:&Path,format:Settings)->Result<(),String>{
    if file.parent()!=Some(directory().as_path())||file.extension().is_none_or(|s|s!="json"){
        return Err("Solo se puede guardar en el perfil de PAMPA.".into());
    }
    let doc=encode(p,title,&studio::config().join("basic/pampa-media"),format)?;
    let bytes=serde_json::to_vec_pretty(&doc).map_err(|_|"No se pudo preparar la colección.")?;
    let fresh=decode(doc)?;
    studio::replace_file(file,&bytes).map_err(|_|"No se pudo guardar la colección. Revisá el espacio disponible.")?;
    select(file,title)?;
    // Retain the IDs emitted by the first save for subsequent edits.
    for (source,updated) in p.sources.iter_mut().zip(fresh.sources){
        source.original=updated.original;
        source.card=updated.card;
    }
    for (sc,updated) in p.scenes.iter_mut().zip(fresh.scenes){sc.original=updated.original;}
    p.collection=fresh.collection;
    Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::desk::Desk;
    #[test]
    fn saves_and_reopens_private_profile() {
        let mut p=Project::demo();
        let cfg=Settings{width:1280,height:720,fps:25,rate:44100};
        cfg.store().unwrap();
        let file=new_path("Ensayo");
        assert!(save(&mut p,"Ensayo",Path::new("fuera.json"),cfg).is_err());
        save(&mut p,"Ensayo",&file,cfg).unwrap();
        let id=p.sources[0].original["uuid"].clone();
        assert!(id.is_string());
        p.sources[0].muted=true;
        save(&mut p,"Ensayo",&file,cfg).unwrap();
        assert_eq!(Settings::initialize().unwrap(),cfg);
        assert_eq!(active().as_ref(),Some(&file));
        assert_eq!(list(),[file.clone()]);
        let (saved,name)=read(&active().unwrap()).unwrap();
        assert_eq!(name,"Ensayo");
        assert_eq!(saved.sources.len(),p.sources.len());
        assert_eq!(saved.sources[0].original["uuid"],id);
        assert!(saved.sources[0].muted);
        let (backup,_)=read(&file.with_extension("json.bak")).unwrap();
        assert!(!backup.sources[0].muted);
    }
    #[test]
    fn round_trip_native_collection(){
        let dir=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/collection-test");
        let mut d=Desk::new(Project::demo()).unwrap();
        d.p.sources[0].muted=true;
        d.p.sources[1].gain=0.55;
        d.remember("Apertura".into());
        let doc=encode(&d.p,"Prueba",&dir,Settings::default()).unwrap();
        assert_eq!(doc["current_program_scene"],"Apertura");
        assert_eq!(doc["scene_order"].as_array().unwrap().len(),5);
        assert_eq!(doc["sources"][0]["id"],"image_source");
        let file=dir.join("Prueba.json");
        studio::replace_file(&file,&serde_json::to_vec(&doc).unwrap()).unwrap();
        let (p,name)=read(&file).unwrap();
        assert_eq!(name,"Prueba");
        assert_eq!(p.sources.len(),4);
        assert!(p.sources[0].muted);
        assert_eq!(p.sources[1].gain,0.55);
        assert_eq!(p.program,0);assert_eq!(p.preview,1);
        assert_eq!(p.scenes[0].title,"Apertura");
        assert_eq!(p.overlays,[Some(3),None,None,None]);
        let doc2=encode(&p,&name,&dir,Settings::default()).unwrap();
        assert_eq!(doc["sources"][0]["uuid"],doc2["sources"][0]["uuid"]);
        assert_eq!(doc2["sources"].as_array().unwrap().len(),9);
        assert!(Desk::new(p).is_ok());
    }
    #[test]
    fn obs_edits_and_plugin_data_survive(){
        let doc=json!({"name":"OBS","modules":{"custom":{"a":5}},"sources":[
            {"id":"color_source","versioned_id":"color_source_v3","uuid":"color","name":"Nuevo","settings":{"color":4278190335u32},"filters":[{"id":"filtro"}]},
            {"id":"other_plugin","name":"Web","settings":{"custom":123}},
            {"id":"scene","name":"Cámaras","settings":{"items":[{"name":"Anterior","source_uuid":"color","pos":{"x":30}},{"name":"Web","visible":false}]}}
        ],"current_scene":"Cámaras","current_program_scene":"Cámaras"});
        let p=decode(doc).unwrap();
        assert!(matches!(p.sources[0].kind,Kind::Matte([255,0,0])));
        assert_eq!(p.sources[0].name,"Nuevo");
        assert_eq!(p.scenes[0].overlays,[None;4]);
        let result=encode(&p,"Prueba",Path::new("target"),Settings::default()).unwrap();
        assert_eq!(result["modules"]["custom"]["a"],5);
        assert_eq!(result["sources"][1]["settings"]["custom"],123);
        assert_eq!(result["sources"][0]["filters"][0]["id"],"filtro");
        assert_eq!(result["sources"][4]["settings"]["items"][0]["pos"]["x"],30);
    }
}
