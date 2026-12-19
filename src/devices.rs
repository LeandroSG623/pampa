//! Supplement the OBS picker with present Windows camera interfaces.
// Configuration Manager only lists device metadata. OBS opens every source.
use crate::practice::Device;

#[cfg(windows)]
mod win {
    #[repr(C)] struct Guid(u32,u16,u16,[u8;8]);
    #[repr(C)] struct Key(Guid,u32);
    const CAMERA:Guid=Guid(0xe5323777,0xf976,0x4f5b,[0x9b,0x55,0xb9,0x46,0x99,0xc4,0x6e,0x44]);
    const CAPTURE:Guid=Guid(0x65e8773d,0x8f56,0x11d0,[0xa3,0xb9,0,0xa0,0xc9,0x22,0x31,0x96]);
    const NAME:Key=Key(Guid(0x026e516e,0xb814,0x414b,[0x83,0xcd,0x85,0x6d,0x6f,0xef,0x48,0x22]),2);
    #[link(name="cfgmgr32")]
    unsafe extern "system" {
        fn CM_Get_Device_Interface_List_SizeW(size:*mut u32,class:*const Guid,id:*const u16,flags:u32)->u32;
        fn CM_Get_Device_Interface_ListW(class:*const Guid,id:*const u16,data:*mut u16,len:u32,flags:u32)->u32;
        fn CM_Get_Device_Interface_PropertyW(path:*const u16,key:*const Key,kind:*mut u32,buf:*mut u8,size:*mut u32,flags:u32)->u32;
    }
    fn paths(class:&Guid)->Vec<(String,String)>{
        let mut list=vec![];
        unsafe{
            let mut len=0;
            let all=std::ptr::null();
            if CM_Get_Device_Interface_List_SizeW(&mut len,class,all,0)!=0||len<2{return list}
            let mut data=vec![0u16;len as usize];
            if CM_Get_Device_Interface_ListW(class,all,data.as_mut_ptr(),len,0)!=0{return list}
            for part in data.split_inclusive(|n|*n==0).filter(|p|p.len()>1){
                let path=String::from_utf16_lossy(&part[..part.len()-1]).to_lowercase();
                let mut title=[0u16;512];
                let mut size=std::mem::size_of_val(&title) as u32;
                let mut kind=0;
                let rc=CM_Get_Device_Interface_PropertyW(part.as_ptr(),&NAME,&mut kind,title.as_mut_ptr().cast(),&mut size,0);
                let label=if rc==0{String::from_utf16_lossy(&title[..title.iter().position(|u|*u==0).unwrap_or(title.len())])}else{String::new()};
                list.push((label,path));
            }
        }
        list
    }
    fn base(path:&str)->&str{path.split_once("#{").map_or(path,|(head,_)|head)}
    pub fn cameras()->Vec<(String,String)>{
        let capture=paths(&CAPTURE);
        paths(&CAMERA).into_iter().filter_map(|(label,device)|{
            let (name,path)=capture.iter().find(|(_,p)|base(p)==base(&device)).cloned().unwrap_or((String::new(),device));
            let title=if name.is_empty(){label}else{name};
            if title.is_empty(){return None}
            // The OBS DirectShow picker stores an escaped name/path pair.
            let escape=|s:&str|s.replace('#',"#22").replace(':',"#3A");
            let key=format!("{}:{}",escape(&title),escape(&path));
            Some((title,key))
        }).collect()
    }
}
pub fn supplement(list:&mut Vec<Device>){
    #[cfg(windows)]
    for (label,id) in win::cameras(){
        if !list.iter().any(|(name,_,cam)|*cam&&name.eq_ignore_ascii_case(&label)){list.push((label,id,true));}
    }
}
