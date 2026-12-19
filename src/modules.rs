//! Discovery for the versioned, traditional and per-user Windows OBS layouts.
use std::{collections::BTreeMap, fs, path::{Path,PathBuf}};

#[derive(Debug)]
pub struct Module {
    pub name:String,
    pub binary:PathBuf,
    pub data:PathBuf,
    pub origin:&'static str,
}
impl Module {
    pub fn needs_desktop(&self)->bool {
        // These modules construct Qt widgets or require the desktop frontend API.
        matches!(self.name.as_str(),"frontend-tools"|"decklink-output-ui"|"aja-output-ui"|
            "decklink-captions"|"obs-websocket") || self.name.ends_with("-output-ui")
    }
}
fn children(root:&Path)->Vec<PathBuf>{
    let mut paths:Vec<_>=fs::read_dir(root).into_iter().flatten().flatten().map(|e|e.path()).collect();
    paths.sort();
    paths
}
fn discover(install:&Path,extra:&[(PathBuf,&'static str)])->Vec<Module>{
    let mut found=BTreeMap::new();
    let mut add=|file:PathBuf,data:PathBuf,origin:&'static str|{
        if !file.is_file()||!file.extension().is_some_and(|e|e.eq_ignore_ascii_case("dll")){return}
        let Some(id)=file.file_stem().and_then(|s|s.to_str()) else{return};
        let name=id.to_owned();
        found.entry(name.to_lowercase()).or_insert(Module{name,binary:file,data,origin});
    };
    for dir in children(&install.join("core")){
        if let Some(id)=dir.file_name(){
            add(dir.join(id).with_extension("dll"),dir.join("data"),"OBS");
        }
    }
    for (root,origin) in extra {
        for dir in children(root) {
            if dir.is_file(){
                if let Some(stem)=dir.file_stem(){add(dir.clone(),root.join("data").join(stem),origin);}
                continue;
            }
            let Some(id)=dir.file_name().and_then(|n|n.to_str()) else{continue};
            for bin in [dir.clone(),dir.join("bin/64bit"),dir.join("bin/windows-x64"),dir.join("bin/x64")] {
                add(bin.join(format!("{id}.dll")),dir.join("data"),origin);
            }
        }
    }
    for file in children(&install.join("obs-plugins/64bit")){
        if let Some(name)=file.file_stem(){
            add(file.clone(),install.join("data/obs-plugins").join(name),"OBS");
        }
    }
    found.into_values().collect()
}
pub fn installed(install:&Path)->Vec<Module>{
    let mut extra=vec![(install.join("plugins"),"OBS")];
    for (var,label) in [("APPDATA","Usuario"),("PROGRAMDATA","Equipo")] {
        if let Some(base)=std::env::var_os(var){
            extra.push((PathBuf::from(base).join("obs-studio/plugins"),label));
        }
    }
    extra.push((crate::studio::portable_root().join("config/obs-studio/plugins"),"PAMPA"));
    discover(install,&extra)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_both_layouts_and_user_plugins_without_loading_dependencies() {
        let root=PathBuf::from("target").join(format!("modules-{}",std::process::id()));
        for file in ["core/a/a.dll","core/a/support.dll","obs-plugins/64bit/b.dll","user/c/bin/64bit/c.dll","user/d/d.dll","user/a/a.dll"] {
            let path=root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path,[]).unwrap();
        }
        let list=discover(&root,&[(root.join("user"),"Usuario")]);
        assert_eq!(list.iter().map(|m|m.name.as_str()).collect::<Vec<_>>(),["a","b","c","d"]);
        assert_eq!(list[0].origin,"OBS");
        assert_eq!(list[2].origin,"Usuario");
        fs::remove_dir_all(root).unwrap();
    }
}
