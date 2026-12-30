use crate::media_formats::{AUDIO,matches};
use image::{DynamicImage, ImageReader, Limits};
use lofty::{config::ParseOptions, picture::PictureType, prelude::TaggedFileExt, probe::Probe};
use std::{io::Cursor,os::windows::fs::MetadataExt,path::Path,ptr};
use windows::Win32::Graphics::Gdi::HBITMAP;
use windows_sys::Win32::Graphics::Gdi::*;

const MAX_BYTES: u64 = 32 << 20;

fn local(path:&Path)->Option<u64>{
    let m=path.symlink_metadata().ok()?;
    (m.is_file() && m.file_attributes() & (0x1000|0x40000|0x400000)==0).then_some(m.len())
}

fn decode(bytes:&[u8])->Option<DynamicImage>{
    if bytes.len() as u64 > MAX_BYTES {return None;}
    let mut reader=ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits=Limits::default();
    limits.max_image_width=Some(16384);
    limits.max_image_height=Some(16384);
    limits.max_alloc=Some(128 << 20);
    reader.limits(limits);
    reader.decode().ok()
}

fn cover(path:&Path)->Option<DynamicImage>{
    let file=Probe::open(path).ok()?.options(ParseOptions::new().read_properties(false)).read().ok()?;
    let pictures=||file.tags().iter().flat_map(|t|t.pictures());
    pictures().filter(|p|p.pic_type()==PictureType::CoverFront)
        .chain(pictures().filter(|p|p.pic_type()!=PictureType::CoverFront))
        .take(5).find_map(|p|decode(p.data()))
}

fn photo(path:&Path)->Option<DynamicImage>{
    if local(path)? > MAX_BYTES {return None;}
    decode(&std::fs::read(path).ok()?)
}

// Keep untrusted video decoding out of the shell. Only one bounded preview job runs at once.
fn video(path:&Path)->Option<DynamicImage>{
    use std::{io::Read,os::windows::process::CommandExt,process::{Command,Stdio},sync::{Mutex,mpsc},time::Duration};
    static WORKER:Mutex<()>=Mutex::new(());
    let _guard=WORKER.lock().ok()?;
    if local(path)?==0 || !path.is_absolute(){return None;}
    let nearby=std::env::current_exe().ok()?.parent()?.join("wintools.exe");
    let tool=if nearby.is_file(){nearby}else{Path::new(&crate::launch::program_files_dir()).join(r"wintools\wintools.exe")};
    let mut child=Command::new(tool).arg("--video-thumbnail").arg(path)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x08000000).spawn().ok()?;
    let output=child.stdout.take()?;
    let (tx,rx)=mpsc::sync_channel(1);
    std::thread::spawn(move||{
        let mut buf=Vec::new();
        if output.take(320*320*4+9).read_to_end(&mut buf).is_ok(){let _=tx.send(buf);}
    });
    let result=rx.recv_timeout(Duration::from_secs(5));
    if result.is_err(){let _=child.kill();}
    if !child.wait().ok()?.success(){return None;}
    let mut buf=result.ok()?;
    let w=u32::from_le_bytes(buf.get(..4)?.try_into().ok()?);
    let h=u32::from_le_bytes(buf.get(4..8)?.try_into().ok()?);
    if !(1..=320).contains(&w) || !(1..=320).contains(&h) || buf.len()!=8+(w*h*4) as usize {return None;}
    buf.drain(..8);
    for px in buf.chunks_exact_mut(4){px.swap(0,2);px[3]=255;}
    Some(DynamicImage::ImageRgba8(image::RgbaImage::from_raw(w,h,buf)?))
}

fn load(path:&Path)->Option<DynamicImage>{
    if matches(path,AUDIO) {
        local(path)?;
        if let Some(image)=cover(path) {return Some(image);}
        for suffix in ["jpg","png","jpeg","webp"] {
            if let Some(image)=photo(&path.with_extension(suffix)) {return Some(image);}
        }
        let dir=path.parent()?;
        for name in ["cover","folder","front","album","albumartsmall"] {
            for suffix in ["jpg","png","jpeg","webp"] {
                if let Some(image)=photo(&dir.join(format!("{name}.{suffix}"))) {return Some(image);}
            }
        }
    } else if matches(path,crate::media_formats::VIDEO) {
        return video(path);
    } else if matches(path,&["jpg","jpeg","png","bmp","webp","jfif","jpe"]) {return photo(path);}
    None
}

/// Returns an owned top-down premultiplied bitmap. Call DeleteObject after use.
pub fn fallback(path:&Path,edge:i32)->Option<HBITMAP>{
    let edge=edge.clamp(1,1024) as u32;
    let image=load(path)?;
    let mut rgba=if image.width().max(image.height())>edge {image.thumbnail(edge,edge)}else{image}.into_rgba8();
    for pixel in rgba.pixels_mut(){
        let [r,g,b,a]=pixel.0;
        let scale=|v:u8|((u16::from(v)*u16::from(a)+127)/255) as u8;
        pixel.0=[scale(b),scale(g),scale(r),a];
    }
    let info=BITMAPINFO{
        bmiHeader:BITMAPINFOHEADER{
            biSize:size_of::<BITMAPINFOHEADER>() as u32,biWidth:rgba.width() as i32,
            biHeight:-(rgba.height() as i32),biPlanes:1,biBitCount:32,biCompression:BI_RGB,
            ..Default::default()
        },..Default::default()
    };
    let mut bits=ptr::null_mut();
    unsafe{
        let bmp=CreateDIBSection(ptr::null_mut(),&info,DIB_RGB_COLORS,&mut bits,ptr::null_mut(),0);
        if bmp.is_null(){return None;}
        ptr::copy_nonoverlapping(rgba.as_ptr(),bits.cast(),rgba.len());
        Some(HBITMAP(bmp))
    }
}
