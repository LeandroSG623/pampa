//! Rehearsal collection. Persist stable roles in private settings and only
//! bind a device when OBS reports a suitable match, never a second copy of it.
use crate::{desk::{Project,Source,Kind},studio,collection};
use serde_json::json;
use std::{path::PathBuf,fs};
pub const TITLE:&str="Práctica · dos cámaras";
pub type Device=(String,String,bool);
fn smart(name:&str)->bool{
    let s=name.to_lowercase();
    s.contains("smart connect")||s.contains("smartconnect")
}
fn laptop(name:&str,video:bool)->i32{
    let s=name.to_lowercase();
    if smart(name)||["virtual","droidcam","iriun","capture card","obs camera","camo studio","ndi video","bluetooth","screen capture"].iter().any(|k|s.contains(k)){return -1;}
    let words:&[&str]=if video{&["integrated","integrada","built-in","internal","front camera","hp truevision","fhd webcam","easycamera","hd webcam","hd camera","webcam","usb2.0 hd","vga camera","realtek pc camera","hd user facing","usb camera","pc camera"]}else{&["array","matriz","integrado","internal","realtek","intel","built-in","micrófono","microphone"]};
    words.iter().position(|w|s.contains(w)).map_or(0,|i|100-i as i32)
}
pub fn resolve(s:&Source,devices:&[Device])->Option<String>{
    let Kind::Device(key,video)=&s.kind else{return None};
    let role=s.original["private_settings"]["pampa"]["device_role"].as_str().unwrap_or("");
    let valid=|d:&&Device|d.2==*video && !d.1.is_empty();
    let options=devices.iter().filter(valid);
    if let Some(d)=options.clone().find(|d|d.1==*key && (role!="phone"||smart(&d.0))){return Some(d.1.clone())}
    match role{
        "phone"=>options.filter(|d|smart(&d.0)).max_by_key(|d|d.0.to_lowercase().contains("video")).map(|d|d.1.clone()),
        "webcam"|"mic"=>options.filter(|d|laptop(&d.0,*video)>0).max_by_key(|d|laptop(&d.0,*video)).map(|d|d.1.clone())
            .or_else(||if role=="mic"{devices.iter().find(|d|!d.2&&d.1=="default").map(|d|d.1.clone())}else{None}),
        _=>None,
    }
}
fn device(title:&str,role:&str,devices:&[Device])->Source{
    let video=role!="mic";
    let mut s=Source::new(title,Kind::Device(String::new(),video));
    s.original=json!({"private_settings":{"pampa":{"device_role":role}}});
    if let Some(id)=resolve(&s,devices){s.kind=Kind::Device(id,video);}
    s
}
pub fn setup(devices:&[Device],format:studio::Settings)->Result<PathBuf,String>{
    let path=collection::directory().join("PAMPA - Practica dos camaras.json");
    if path.is_file(){
        if let Ok((mut p,title))=collection::read(&path){
            // A rehearsal may have been prepared before the phone was paired.
            // Keep all previous edits and only fill unassigned device roles.
            let mut assigned=false;
            for s in &mut p.sources{
                if let Kind::Device(ref old,video)=s.kind && old.is_empty() && let Some(key)=resolve(s,devices){
                    s.kind=Kind::Device(key,video);assigned=true;
                }
            }
            if assigned{
                let doc=collection::encode(&p,&title,&studio::config().join("basic/pampa-media"),format)?;
                let bytes=serde_json::to_vec_pretty(&doc).map_err(|_|"No se pudo preparar la colección.")?;
                studio::replace_file(&path,&bytes).map_err(|_|"No se pudo actualizar la práctica.")?;
            }
            return Ok(path);
        }
        return Err("La práctica existente está dañada. Se conservó para poder recuperarla.".into());
    }
    let dir=studio::config().join("basic/pampa-media");
    fs::create_dir_all(&dir).map_err(|_|"No se pudo preparar la práctica.")?;
    let media=|file:&str|->Result<String,String>{
        let path=dir.join(file);
        if !path.is_file(){
            let data:&[u8]=match file{
                "Practica-PAMPA.mp4"=>include_bytes!("../assets/Practica-PAMPA.mp4"),
                _=>include_bytes!("../assets/Imagen-PAMPA.png"),
            };
            fs::write(&path,data).map_err(|_|format!("No se pudo crear el medio de práctica {file}."))?;
        }
        Ok(path.to_string_lossy().replace('\\',"/"))
    };
    let mut clip=Source::new("Video en bucle",Kind::File(media("Practica-PAMPA.mp4")?));
    clip.repeat=true;
    let mut p=Project::blank();
    p.sources=vec![
        device("Webcam notebook","webcam",devices),device("Smart Connect","phone",devices),
        clip,Source::new("Imagen de prueba",Kind::File(media("Imagen-PAMPA.png")?)),
        device("Micrófono notebook","mic",devices),
    ];
    p.program=2;p.preview=0;
    let doc=collection::encode(&p,TITLE,&dir,format)?;
    let bytes=serde_json::to_vec_pretty(&doc).map_err(|_|"No se pudo preparar la colección.")?;
    studio::replace_file(&path,&bytes).map_err(|_|"No se pudo guardar la práctica.")?;
    Ok(path)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn portable_practice_is_independent_and_reusable(){
        let path=setup(&[],studio::Settings::default()).unwrap();
        let (p,title)=collection::read(&path).unwrap();
        assert_eq!(title,TITLE);assert_eq!(p.program,2);assert_eq!(p.preview,0);
        assert_eq!(p.sources.iter().filter(|s|!s.kind.mic()).count(),4);
        assert_eq!(p.sources[1].original["private_settings"]["pampa"]["device_role"],"phone");
        assert!(p.sources[2].repeat && p.sources[4].kind.mic() && !p.sources[4].follow);
        let data=fs::read(&path).unwrap();let saved:serde_json::Value=serde_json::from_slice(&data).unwrap();
        assert_eq!(saved["scene_order"].as_array().unwrap().len(),4);
        for scene in saved["sources"].as_array().unwrap().iter().filter(|s|s["id"]=="scene"){
            assert_eq!(scene["settings"]["items"][1]["source_uuid"],saved["sources"][4]["uuid"]);
        }
        assert_eq!(setup(&[],studio::Settings::default()).unwrap(),path);
        assert_eq!(data,fs::read(&path).unwrap());
    }
    #[test]
    fn phone_unplugs_and_comes_back_under_a_different_name(){
        let mut list=vec![("OBS Virtual Camera".into(),"virtual".into(),true),
            ("Integrated Camera".into(),"internal".into(),true),
            ("Microphone Array (Realtek)".into(),"mic".into(),false),
            ("Smart Connect Video".into(),"phone1".into(),true)];
        let phone=device("Motorola","phone",&list);
        let cam=device("Webcam","webcam",&list);
        let mic=device("Mic","mic",&list);
        assert_eq!(resolve(&phone,&list).as_deref(),Some("phone1"));
        list.pop();assert_eq!(resolve(&phone,&list),None);
        assert_eq!(resolve(&cam,&list).as_deref(),Some("internal"));
        assert_eq!(resolve(&mic,&list).as_deref(),Some("mic"));
        list.push(("Smart Connect Camera".into(),"phone2".into(),true));
        assert_eq!(resolve(&phone,&list).as_deref(),Some("phone2"));
        list.remove(1);assert_eq!(resolve(&cam,&list),None);
    }
}
