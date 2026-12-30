use super::wt_dir;
use std::{fs,io::{Cursor,Read},path::Path};
use sha2::{Digest,Sha256};

const DLL:&str="libmpv-2.dll";
const DIGEST:&str="94fb87247732c59915cd59808bc582e843a71c22214b7b6c1e5563aa8149cef4";
const ARCHIVE:&[u8]=include_bytes!("../../../target/mpv-0.42/libmpv.zip");
const NOTICES:[(&str,&str);3]=[
    ("LGPL-3.0.txt",include_str!("../../../plugins/wintools/licenses/lgpl-3.0.txt")),
    ("GPL-3.0.txt",include_str!("../../../plugins/wintools/licenses/gpl-3.0.txt")),
    ("WinSmooth-Media.txt","WinSmooth Media Player uses unmodified libmpv 0.42.0 for Windows x64 with FFmpeg, distributed under LGPLv3.\r\nThe library may be replaced with a compatible modified version.\r\nBuild and upstream source links\r\nhttps://github.com/mpv-player/mpv/releases/tag/v0.42.0\r\nhttps://github.com/mpv-player/mpv/tree/v0.42.0\r\nhttps://ffmpeg.org/download.html\r\nSee LGPL-3.0.txt and GPL-3.0.txt.\r\n"),
];
fn owned(path:&Path)->bool{
    let Ok(mut file)=fs::File::open(path) else{return false};
    let mut hash=Sha256::new();
    std::io::copy(&mut file,&mut hash).is_ok() && format!("{:x}",hash.finalize())==DIGEST
}

pub(crate) fn ensure_player_runtime()->Result<(),String>{
    let dir=wt_dir();
    let path=dir.join(DLL);
    if !owned(&path){
        let install=||->std::io::Result<()>{
            let mut zip=zip::ZipArchive::new(Cursor::new(ARCHIVE))?;
            let entry=zip.by_name(DLL)?;
            let stage=dir.join(format!("libmpv-{}.tmp",std::process::id()));
            let mut file=fs::File::create_new(&stage)?;
            let result=std::io::copy(&mut entry.take(128*1024*1024),&mut file);
            drop(file);
            if result.is_err() || !owned(&stage){
                let _=fs::remove_file(stage);
                return Err(std::io::Error::other("Invalid media runtime"));
            }
            if let Err(e)=fs::rename(&stage,&path){let _=fs::remove_file(stage);return Err(e);}
            Ok(())
        };
        install().map_err(|e|format!("Media Player · {e}"))?;
    }
    for (name,contents) in NOTICES {
        let file=dir.join(name);
        if !file.exists(){fs::write(file,contents).map_err(|e|e.to_string())?;}
    }
    Ok(())
}

pub(super) fn remove(){
    let dir=wt_dir();
    let dll=dir.join(DLL);
    if owned(&dll){let _=fs::remove_file(dll);}
    for (name,contents) in NOTICES {
        let file=dir.join(name);
        if fs::read_to_string(&file).as_deref().ok()==Some(contents){let _=fs::remove_file(file);}
    }
}
