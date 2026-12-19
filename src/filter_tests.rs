//! Runs the real egui dropdown inside the input window. Only the popup's
//! open state is forced, so the same frames can be reproduced on any DPI.
use super::*;
thread_local!{
    pub static RUN:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
    static OPEN:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
    static VISIBLE:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};
}
pub fn open()->bool{OPEN.get()}
pub fn popup(ui:&Ui){
    if open(){eg::Popup::open_id(ui.ctx(),ui.make_persistent_id(eg::IdSalt::new("add-filter")).with("popup"));}
}
pub fn list(count:usize){VISIBLE.set(count);}
fn sample(app:&mut App,ctx:&Context)->f64{
    let input=eg::RawInput{screen_rect:Some(r(0.,0.,1360.,808.)),..Default::default()};
    let start=Instant::now();
    let mut out=ctx.run_ui(input,|_|app.dialogs(ctx));
    out.textures_delta.clear();
    start.elapsed().as_secs_f64()*1000.
}
fn sources(devices:&[practice::Device])->[Source;5]{
    let device=|cam|devices.iter().find(|d|d.2==cam).map_or("",|d|d.1.as_str());
    let file=|name:&str,id:&str|{
        let p=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets").join(name).to_string_lossy().to_string();
        let mut s=Source::new(name,Kind::File(p.clone()));
        s.original=serde_json::json!({"id":id,"versioned_id":id,"settings":{if id=="image_source"{"file"}else{"local_file"}:p}});
        s
    };
    [Source::device("Cámara",device(true),true),
     Source::new("Título",Kind::Title("Prueba".into(),"PAMPA".into(),[15,112,129])),
     file("Practica-PAMPA.mp4","ffmpeg_source"),
     file("Imagen-PAMPA.png","image_source"),
     Source::device("Micrófono",device(false),false)]
}
#[test] #[ignore]
fn filter_dialog_timing(){
    RUN.set(true);
    let ctx=Context::default();
    let cc=eframe::CreationContext::_new_kittest(ctx.clone());
    let mut app=App::new(&cc,None);
    let engine=obs::Studio::with_settings(studio::Settings::default()).unwrap();
    let devices=engine.devices();
    app.d.studio=Some(engine);
    let mut report=String::from("entrada,cuadro,ms\n");
    for (which,source) in ["camara","titulo","video","imagen","microfono"].into_iter().zip(sources(&devices)){
        let i=app.d.feeds.len();
        app.d.add(source).unwrap();
        app.edit_source(i);
        let now=Instant::now();
        loop{
            sample(&mut app,&ctx);
            if !app.device_panel.loading(){break}
            assert!(now.elapsed()<Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!app.device_panel.failed);
        for _ in 0..6{sample(&mut app,&ctx);}
        VISIBLE.set(0);OPEN.set(true);
        let first=sample(&mut app,&ctx);
        for _ in 0..5{sample(&mut app,&ctx);}
        let mut times=vec![];
        for frame in 1..=100{
            VISIBLE.set(0);
            let ms=sample(&mut app,&ctx);
            assert!(VISIBLE.get()>0,"No se dibujó el menú en {which}");
            times.push(ms);report.push_str(&format!("{which},{frame},{ms:.6}\n"));
        }
        times.sort_by(f64::total_cmp);
        eprintln!("FILTROS {which} opciones {} apertura {first:.3} media {:.3} p95 {:.3} max {:.3}",VISIBLE.get(),times.iter().sum::<f64>()/100.,times[94],times[99]);
        OPEN.set(false);
        app.popup=Dialog::None;
        sample(&mut app,&ctx);
        std::fs::write("target/filtros.csv",&report).unwrap();
    }
}