use ab_glyph::{Font, FontArc, PxScale, ScaleFont, point};
use std::sync::Arc;
pub const W:usize=1280;
pub const H:usize=720;
pub const LEN:usize=W*H*3;
pub type Frame=Arc<Vec<u8>>;
pub type Color=[u8;3];
pub fn black()->Frame { Arc::new(vec![0;LEN]) }
pub fn solid(c:Color)->Frame { Arc::new(c.repeat(W*H)) }
fn mix(a:Color,b:Color,t:f32)->Color {
    let t=t.clamp(0.,1.);
    std::array::from_fn(|i| (a[i] as f32*(1.-t)+b[i] as f32*t) as u8)
}
fn hash(mut n:u32)->f32 {
    n^=n>>16;n=n.wrapping_mul(0x7feb352d);n^=n>>15;n=n.wrapping_mul(0x846ca68b);n^=n>>16;
    n as f32 / u32::MAX as f32
}
fn noise(x:f32,s:u32)->f32{
    let k=x.floor() as i32 as u32;
    let t=x-x.floor();
    let a=hash(k.wrapping_add(s));let b=hash(k.wrapping_add(s+1));
    a+(b-a)*t*t*(3.-2.*t)
}
fn fb(x:f32,s:u32)->f32 {
    let mut v=0.;let mut f=1.;
    for j in 0..8 {v+=(noise(x*f,s*177+j*136)-0.5)/f.powf(0.83);f*=2.13;}
    v
}
fn px(buf:&mut [u8],x:i32,y:i32,c:Color){
    if x>=0 && y>=0 && x<W as i32 && y<H as i32 {
        let i=(y as usize*W+x as usize)*3; buf[i..i+3].copy_from_slice(&c);
    }
}
fn area(buf:&mut [u8],x:i32,y:i32,w:i32,h:i32,c:Color){
    for j in y.max(0)..(y+h).min(H as i32){for i in x.max(0)..(x+w).min(W as i32){px(buf,i,j,c)}}
}
fn line(buf:&mut[u8],x:i32,y:i32,xx:i32,yy:i32,c:Color){
    let n=(xx-x).abs().max((yy-y).abs()).max(1);
    for k in 0..=n {px(buf,x+(xx-x)*k/n,y+(yy-y)*k/n,c);}
}
fn pine(buf:&mut [u8],x:i32,y:i32,h:i32,c:Color){
    area(buf,x-h/100,y-h,h/50+1,h,c);
    for k in 0..h*9/10 {
        let seed=(x*583+h*41+k) as u32;
        let width=(k as f32*(0.06+hash(seed)*0.15)) as i32;
        let sy=y-h+k;
        for sign in [-1,1] {let dx=(width as f32*(0.6+hash(seed+8)*0.6)) as i32;
        line(buf,x,sy,x+sign*dx,sy+width/2,c);
        line(buf,x,sy+1,x+sign*dx,sy+width/3,c);}
    }
}
// Two original landscapes. Layers are generated once, directly at output resolution.
pub fn scene(dusk:bool)->Frame{
    let mut b=vec![0;LEN];
    let (sx,sy,sun,horizon) = if dusk {(839,222,64,437)} else {(446,241,88,457)};
    let sky=if dusk {[[20,34,84],[92,86,155],[237,142,163],[255,198,161]]}else{[[33,115,157],[97,184,198],[244,210,159],[255,178,98]]};
    let ridges=if dusk {[[167,112,159],[127,91,146],[80,68,125],[43,48,97],[22,34,69],[12,23,48]]}else{[[166,155,151],[108,151,161],[57,125,144],[28,92,116],[15,63,81],[7,37,52]]};
    for y in 0..horizon{
        let syf=(y as f32 / horizon as f32)*2.999;
        let i=syf as usize;let base=mix(sky[i],sky[i+1],syf.fract());
        for x in 0..W as i32{
            let r=(((x-sx)*(x-sx)+(y-sy)*(y-sy)) as f32).sqrt();
            let mut c=mix(base,[255,194,120],(1.-r/560.).max(0.).powi(2)*if dusk{0.3}else{0.9});
            if r<sun as f32+1. {c=mix(c,if dusk{[255,235,214]}else{[255,247,196]},sun as f32+1.-r);}
            let z=0.57*noise(y as f32*0.041+x as f32*0.0009,810)+0.23*noise(x as f32*0.009+y as f32*0.11,321)+0.2*noise(x as f32*0.003-y as f32*0.02,55);
            let wisps=((z-0.60)*2.1).max(0.)*(y as f32/185.).min(1.);
            px(&mut b,x,y,mix(c,[255,223,194],wisps*0.54));
        }
    }
    for layer in 0..6 {
        let mut last=0.;
        for x in 0..W as i32 {
            let u=x as f32/W as f32;
            let side=if dusk{u}else{1.-u};
            let edge=if layer%2==0{side}else{1.-side};
            let f=fb(u*5.6+4.,layer+if dusk{77}else{90});
            let h=match layer {
                0=> 135.+f*132.+(u*7.3).sin()*19.,
                1=> 102.+f*135.+(side*9.).sin()*21.,
                2=> 62.+edge.powi(3)*170.+96.*f,
                3=> 24.+edge.powi(2)*174.+68.*f,
                4=> 13.+(edge-0.58)*228.+45.*f,
                _=> (edge-0.73)*445.+43.*f
            };
            let top=horizon-h as i32;
            let c=ridges[layer as usize];
            for y in top..horizon{
                let mut cc=mix(c,sky[3],((y-top) as f32/170.).min(1.)*0.19);
                if layer<2 && h>145. && ((y-top) as f32)<(h-145.)*(0.33+(f-last)*13.).clamp(0.02,0.93){
                    cc=mix(cc,[255,221,202],0.52);
                }
                px(&mut b,x,y,cc)
            }
            if layer>=3 && h>4. && hash((x+52*layer as i32) as u32)<0.49{
                pine(&mut b,x,top+3,(hash((x+7) as u32)*((layer-2) as f32).powi(3)*0.87) as i32+3,c);
            }
            last=f;
        }
    }
    for y in horizon..H as i32 {
        let dy=y-horizon;let v=dy as f32/(H as i32-horizon) as f32;
        let base=if dusk{mix([206,138,170],[26,36,86],v.sqrt())}else{mix([249,190,135],[9,93,117],v.sqrt())};
        let row=noise(y as f32*0.56,553);
        for x in 0..W as i32{
            let n=noise(x as f32*(0.047-0.026*v),y as u32*662);
            let shift=(row-0.5)*20.+(n-0.5)*29.;
            let i=(((horizon-1-dy*3/4+(shift*v) as i32).min(horizon-1) as usize)*W+(x+(shift*(v+0.6)) as i32).clamp(0,W as i32-1) as usize)*3;
            let mut c=mix(base,[b[i],b[i+1],b[i+2]],0.62-v*0.35);
            let ray=1.-((x-sx) as f32+shift*2.).abs()/(23.+v*112.);
            c=mix(c,[255,218,157],ray.max(0.)*(n+row-0.4).clamp(0.,1.)*0.95);
            c=mix(c,sky[3],(n+row-1.42).max(0.)*0.43);
            px(&mut b,x,y,c)
        }
    }
    if dusk {
        // A small sailboat.
        for y in 0..101 {let w=(y as f32*0.48) as i32;
            line(&mut b,593-w,405+y,592,405+y,[254,203,189]);
            if y>16 {line(&mut b,598,406+y,598+(y-16)/3,406+y,[189,134,165]);}}
        area(&mut b,595,398,2,120,ridges[5]);
        for y in 0..10 {line(&mut b,534+y,514+y,636-y,514+y,ridges[5]);}
        for k in 0..26{let x=550+(hash(k)*82.) as i32;line(&mut b,x,525+k as i32*2,x+12,525+k as i32*2,[113,85,134]);}
    }
    for x in 0..W as i32 {
        let u=x as f32/W as f32;
        let side=if dusk{1.-u}else{u};
        let hh=(side-0.65)*425.+fb(u*8.,47)*28.+28.;
        if hh>0.{
            let y=H as i32-hh as i32;
            area(&mut b,x,y,1,300,ridges[5]);
            if hash(x as u32+39)>0.81{pine(&mut b,x,y+12,((hh*1.28+14.)*hash(x as u32+32)) as i32,ridges[5]);}
        }
    }
    for k in 0..9 {
        let x=if dusk{271}else{739}+(hash(k+500)*260.) as i32;
        let y=91+(hash(k+513)*115.) as i32;
        let w=5+(hash(k+613)*12.) as i32;
        for side in [-1,1]{for dx in 0..w{let d=dx as f32/w as f32;let yy=y-(d*2.5).sin().mul_add(w as f32*0.33,0.) as i32;
            px(&mut b,x+dx*side,yy,ridges[4]);if dx<w*3/4{px(&mut b,x+dx*side,yy+1,ridges[4]);}}}
    }
    for (i,c) in b.chunks_exact_mut(3).enumerate(){let g=(hash(i as u32)*6.) as i16-3;for p in c{*p=(*p as i16+g).clamp(0,255) as u8;}}
    Arc::new(b)
}
pub fn bars()->Frame{
    let mut b=vec![0;LEN];
    let colors=[[201,204,207],[221,214,44],[41,198,206],[48,195,91],[202,55,178],[216,61,60],[40,71,213]];
    for y in 0..H { for x in 0..W {
        let k=7*x/W;
        let c=if y<H*2/3 {colors[k]} else if y<H*3/4 {if k%2==0{colors[6-k]}else{[25;3]}}
        else {[[15,33,73],[232;3],[57,16,85],[12;3],[35;3],[12;3]][x*6/W]};
        px(&mut b,x as i32,y as i32,c)
    }}
    Arc::new(b)
}
fn font(bold:bool)->Option<FontArc>{
    let paths=if bold{["C:/Windows/Fonts/seguisb.ttf","/System/Library/Fonts/Supplemental/Arial Bold.ttf","/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"]}else{["C:/Windows/Fonts/segoeui.ttf","/System/Library/Fonts/Supplemental/Arial.ttf","/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]};
    paths.iter().find_map(|p|FontArc::try_from_vec(std::fs::read(p).ok()?).ok())
}
fn label(b:&mut[u8],s:&str,x:i32,y:i32,size:f32,bold:bool,clr:Color,limit:f32)->i32{
    let Some(f)=font(bold) else{return 0};
    let scaled=f.as_scaled(PxScale::from(size));
    let w:f32=s.chars().map(|ch|scaled.h_advance(f.glyph_id(ch))).sum();
    let scaled=f.as_scaled(PxScale::from(size*(limit/w.max(1.)).min(1.)));
    let mut pos=point(x as f32,y as f32+scaled.ascent());
    for ch in s.chars(){
        let id=f.glyph_id(ch);
        let glyph=id.with_scale_and_position(scaled.scale(),pos);
        if let Some(g)=f.outline_glyph(glyph){let r=g.px_bounds();g.draw(|cx,cy,a|{
            let xx=r.min.x as i32+cx as i32;let yy=r.min.y as i32+cy as i32;
            if xx<0||yy<0||xx>=W as i32||yy>=H as i32{return;}
            let p=(yy as usize*W+xx as usize)*3;
            for i in 0..3{b[p+i]=(b[p+i] as f32*(1.-a)+clr[i] as f32*a) as u8;}
        });}
        pos.x+=scaled.h_advance(id);
    }(pos.x-x as f32) as i32
}
pub fn title(name:&str,sub:&str,accent:Color)->Frame{
    let mut b=vec![0;LEN];
    let len=|s:&str,size:f32,bold:bool|->i32{font(bold).map(|f|{let scale=f.as_scaled(size);s.chars().map(|ch|scale.h_advance(f.glyph_id(ch))).sum::<f32>() as i32}).unwrap_or(300)};
    let w=(len(name,56.,true).max(len(sub,31.,false))+92).clamp(400,1120);
    area(&mut b,66,532,w,126,[12,24,42]);
    area(&mut b,66,532,9,126,accent);
    label(&mut b,name,100,540,56.,true,[247,251,255],(w-60) as f32);
    label(&mut b,sub,102,606,31.,false,accent,(w-60) as f32);
    Arc::new(b)
}
