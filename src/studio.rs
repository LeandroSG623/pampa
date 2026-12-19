//! Isolated desktop edition. Never edits the normal OBS installation or its profiles.
use std::{path::{Path,PathBuf},fs,io};
const THEME:&str=include_str!("../obs-pampa/frontend/data/themes/PAMPA.ovt");
fn copy_runtime(from:&Path,to:&Path)->io::Result<()>{
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)?{
        let entry=entry?;
        let file_type=entry.file_type()?;
        let src=entry.path();let dst=to.join(entry.file_name());
        if file_type.is_dir(){copy_runtime(&src,&dst)?;}
        else if file_type.is_file() && !src.extension().is_some_and(|e|e=="pdb"||e=="lib"||e=="exp"){
            if dst.metadata().map(|m|m.len()).ok()!=Some(entry.metadata()?.len()){fs::copy(src,dst)?;}
        }
    }Ok(())
}
// Only update the keys owned by this interface. Other portable profiles and scenes
// remain available through the OBS menus.
pub(crate) fn ini_value(ini: &str, section:&str, key:&str, value:&str)->String {
    let header=format!("[{section}]");
    let entry=format!("{key}={value}");
    let mut lines:Vec<_>=ini.trim_start_matches('\u{feff}').lines().map(str::to_owned).collect();
    if let Some(i)=lines.iter().position(|line|line.trim()==header){
        let start=i+1;
        let end=(start..lines.len()).find(|&i|lines[i].trim_start().starts_with('[')).unwrap_or(lines.len());
        if let Some(i)=(start..end).find(|&i|lines[i].split_once('=').is_some_and(|(name,_)|name.trim()==key)){
            lines[i]=entry;
        }else{lines.insert(end,entry);}
    }else{
        lines.push(header);
        lines.push(entry);
    }
    lines.join("\n")+"\n"
}
pub fn read_ini<'a>(ini:&'a str, section:&str, key:&str)->Option<&'a str>{
    let mut active=false;
    for line in ini.trim_start_matches('\u{feff}').lines().map(str::trim){
        if line.starts_with('['){active=line.strip_prefix('[')?.strip_suffix(']')?==section;}
        else if active && let Some((name,value))=line.split_once('=') && name.trim()==key {
            return Some(value.trim());
        }
    }
    None
}

#[cfg(not(test))]
pub fn config()->PathBuf {portable_root().join("config/obs-studio")}
#[cfg(test)]
pub fn config()->PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join(format!("test-collections-{}",std::process::id())).join("config/obs-studio")
}
pub fn replace_file(path:&Path,bytes:&[u8])->io::Result<()>{
    let folder=path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(folder)?;
    let temporary=path.with_extension(format!("{}.tmp",std::process::id()));
    fs::write(&temporary,bytes)?;
    if path.is_file(){fs::copy(path,path.with_extension(format!("{}.bak",path.extension().unwrap_or_default().to_string_lossy())))?;}
    fs::rename(temporary,path)
}
pub fn select_scene(file:&str,name:&str)->io::Result<()> {
    let path=config().join("user.ini");
    let text=if path.is_file(){fs::read_to_string(&path)?}else{String::from("[General]
Language=es-ES
[BasicWindow]
PreviewProgramMode=true
")};
    let mut text=ini_value(&text,"Basic","SceneCollectionFile",file);
    for (section,k,v) in [("Basic","SceneCollection",name),("Basic","Profile","PAMPA"),("Basic","ProfileDir","PAMPA"),("Appearance","Theme","local.pampa.studio")] {
        text=ini_value(&text,section,k,&v.replace(['\r','\n']," "));
    }
    replace_file(&path,text.as_bytes())
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Settings {pub width:u32,pub height:u32,pub fps:u32,pub rate:u32}
impl Default for Settings {
    fn default()->Self {Self{width:1920,height:1080,fps:crate::media::FPS as u32,rate:crate::media::SAMPLE_RATE as u32}}
}
impl Settings {
    pub const SIZES:[(u32,u32);3]=[(1280,720),(1920,1080),(3840,2160)];
    pub const RATES:[u32;2]=[44100,48000];
    pub const SPEEDS:[u32;6]=[24,25,30,48,50,60];
    pub fn interval(self)->std::time::Duration{std::time::Duration::from_secs_f64(1./self.fps as f64)}
    #[cfg(test)]
    pub fn audio_frames(self,tick:usize)->usize{
        let n=tick%self.fps as usize;
        let rate=self.rate as usize;
        (n+1)*rate/self.fps as usize - n*rate/self.fps as usize
    }
    fn file()->PathBuf {config().join("basic/profiles/PAMPA/basic.ini")}
    pub fn read()->Self {Self::parse(&fs::read_to_string(Self::file()).unwrap_or_default())}
    pub fn initialize()->Result<Self,String>{
        let file=Self::file();
        let base=if file.exists(){fs::read_to_string(&file).map_err(|_|"No se pudo leer el perfil de PAMPA.")?}else{String::new()};
        let cfg=Self::initial(&base);
        if read_ini(&base,"PAMPA","ProfileVersion").is_none(){
            replace_file(&file,cfg.merge(&base).as_bytes()).map_err(|_|"No se pudo preparar el perfil privado de PAMPA.")?;
        }
        Ok(cfg)
    }
    fn initial(data:&str)->Self{
        let mut cfg=Self::parse(data);
        // OBS created a downscaled 720p output for the original portable profile.
        if read_ini(data,"PAMPA","ProfileVersion").is_none() &&
            read_ini(data,"General","Name")==Some("PAMPA") &&
            read_ini(data,"Video","BaseCX")==Some("1920") && read_ini(data,"Video","BaseCY")==Some("1080")
            && (cfg.width,cfg.height,cfg.fps,cfg.rate)==(1280,720,30,48000) {
            cfg=Self::default();
        }
        cfg
    }
    fn parse(data:&str)->Self{
        let mut v=Self::default();
        let num=|s,k|read_ini(data,s,k).and_then(|t|t.parse().ok()).unwrap_or(0u32);
        let size=(num("Video","OutputCX"),num("Video","OutputCY"));
        if Self::SIZES.contains(&size){(v.width,v.height)=size;}
        let speed=num("Video",if num("Video","FPSType")==1{"FPSInt"}else{"FPSCommon"});
        if Self::SPEEDS.contains(&speed){v.fps=speed;}
        let rate=num("Audio","SampleRate");
        if Self::RATES.contains(&rate){v.rate=rate;}
        v
    }
    fn merge(self,base:&str)->String{
        let mut ini=ini_value(base,"General","Name","PAMPA");
        ini=ini_value(&ini,"PAMPA","ProfileVersion","2");
        for (key,n) in [("BaseCX",self.width),("BaseCY",self.height),("OutputCX",self.width),("OutputCY",self.height),
            ("FPSType",0),("FPSCommon",self.fps),("FPSInt",self.fps)] {
            ini=ini_value(&ini,"Video",key,&n.to_string());
        }
        ini=ini_value(&ini,"Audio","SampleRate",&self.rate.to_string());
        ini_value(&ini,"Audio","ChannelSetup","Stereo")
    }
    pub fn store(self)->io::Result<()>{
        let path=Self::file();
        let base=if path.exists(){fs::read_to_string(&path)?}else{String::new()};
        replace_file(&path,self.merge(&base).as_bytes())
    }
}
fn profile(root:&Path)->io::Result<()>{
    let config=root.join("config/obs-studio");
    fs::create_dir_all(config.join("themes"))?;
    fs::write(config.join("themes/PAMPA.ovt"),THEME)?;
    let user=config.join("user.ini");
    let mut ini=if user.exists(){fs::read_to_string(&user)?}else{
        "[General]\nLanguage=es-ES\n\n[Appearance]\nFontScale=10\nDensity=1\n\n[BasicWindow]\nPreviewProgramMode=true\nStudioModeLabels=true\nSwapScenesMode=true\nVerticalVolumeControl=true\ngridMode=true\nVerticalPreviewProgramLayout=false\n".into()
    };
    for (section,key,value) in [("Appearance","Theme","local.pampa.studio"),("Basic","Profile","PAMPA"),("Basic","ProfileDir","PAMPA")]{
        ini=ini_value(&ini,section,key,value);
    }
    fs::write(user,ini)?;
    let profile=config.join("basic/profiles/PAMPA");
    fs::create_dir_all(&profile)?;
    let basic=profile.join("basic.ini");
    if !basic.exists(){
        fs::write(basic,Settings::default().merge(""))?;
    }
    let global=config.join("global.ini");
    if !global.exists(){fs::write(global,"[General]\nEnableAutoUpdates=false\n")?;}
    fs::write(root.join("portable_mode.txt"),"PAMPA\n")
}
pub fn portable_root()->PathBuf{PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("estudio-portatil")}
pub fn prepare()->io::Result<PathBuf>{
    let src=std::env::var_os("PAMPA_OBS_DIR").map(PathBuf::from).unwrap_or_else(||PathBuf::from(r"C:\Program Files\obs-studio"));
    let root=portable_root();
    if !src.join("bin/64bit/obs64.exe").is_file(){return Err(io::Error::new(io::ErrorKind::NotFound,"Falta OBS Studio."))}
    // Use a private copy because the original Qt frontend resolves portable data relative to its binary.
    let target=root.join("bin/64bit/obs64.exe");
    if !root.join("pampa.ready").is_file()||!target.exists(){
        for folder in ["bin","data","core","obs-plugins"]{
            let source=src.join(folder);if source.exists(){copy_runtime(&source,&root.join(folder))?;}
        }
        fs::write(root.join("pampa.ready"),"1")?;
    }
    profile(&root)?;
    Ok(target)
}
pub fn launch()->io::Result<()>{
    let exe=prepare()?;
    std::process::Command::new(&exe).current_dir(exe.parent().unwrap())
        .args(["--portable","--studio-mode","--disable-updater","--profile","PAMPA"]).status().and_then(|s|if s.success(){Ok(())}else{Err(io::Error::other("OBS se cerró con un error."))})?;
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn obs_profile_round_trip(){
        assert_eq!(Settings::parse(""),Settings::default());
        let old="[General]\nName=PAMPA\n[Video]\nBaseCX=1920\nBaseCY=1080\nOutputCX=1280\nOutputCY=720\n";
        assert_eq!(Settings::initial(old),Settings::default());
        assert_eq!(Settings::initial(&format!("{old}[PAMPA]\nProfileVersion=2\n")).width,1280);
        for fps in Settings::SPEEDS{
            let cfg=Settings{width:1280,height:720,fps,rate:44100};
            let data=cfg.merge("[General]
Test=yes
[Video]
OutputCX=10
");
            assert_eq!(Settings::parse(&data),cfg);
            assert_eq!(read_ini(&data,"General","Test"),Some("yes"));
            assert_eq!((0..fps as usize).map(|n|cfg.audio_frames(n)).sum::<usize>(),44100);
        }
    }
    #[test]fn pampa_theme_matches_frontend(){
        let settings=include_str!("../obs-pampa/PAMPA.patch");
        let (ui,bar)=(settings,settings);
        assert!(THEME.contains("id: 'local.pampa.studio'")&&settings.contains(r#""Theme", "local.pampa.studio""#));
        assert!(settings.contains(r#""PreviewProgramMode", true"#));
        for selector in ["pampaProgram","pampaTake","pampaSwitcher"]{assert!(THEME.contains(selector)&&ui.contains(selector));}
        for selector in ["pampaTools","pampaWordmark","pampaAdd"]{assert!(THEME.contains(selector)&&bar.contains(selector));}
        assert_eq!(THEME.matches('{').count(),THEME.matches('}').count());
    }
    #[test]
    fn private_profile_does_not_replace_user_data(){
        let root=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join(format!("test-profile-{}",std::process::id()));
        let cfg=root.join("config/obs-studio");
        fs::create_dir_all(&cfg).unwrap();
        fs::write(cfg.join("user.ini"),"[Basic]\nProfile=Prueba\nSceneCollection=Actual\n[General]\nLanguage=es-ES\n").unwrap();
        profile(&root).unwrap();
        let ini=fs::read_to_string(cfg.join("user.ini")).unwrap();
        assert!(ini.contains("Profile=PAMPA\n")&&ini.contains("SceneCollection=Actual\n"));
        assert!(ini.contains("Theme=local.pampa.studio\n")&&ini.contains("ProfileDir=PAMPA\n"));
        let basic=cfg.join("basic/profiles/PAMPA/basic.ini");
        assert!(fs::read_to_string(&basic).unwrap().contains("FPSCommon=30"));
        fs::write(&basic,"[General]\nName=PAMPA\n[Video]\nFPSCommon=60\n").unwrap();
        profile(&root).unwrap();
        assert_eq!(fs::read_to_string(cfg.join("user.ini")).unwrap(),ini);
        assert!(fs::read_to_string(&basic).unwrap().contains("FPSCommon=60"));
        fs::remove_dir_all(root).unwrap();
    }
    #[test] #[ignore]
    fn prepare_desktop(){
        let path=prepare().unwrap();
        assert!(path.is_file());
        let root=path.parent().unwrap().parent().unwrap().parent().unwrap();
        assert!(root.join("bin/64bit/obs.dll").exists());
        assert!(root.join("data/obs-studio/themes/Yami.obt").exists());
        assert!(root.join("data/libobs/default.effect").exists());
        assert!(root.join("config/obs-studio/themes/PAMPA.ovt").exists());
        assert!(root.join("portable_mode.txt").is_file());
    }
}
