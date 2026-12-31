use std::{cell::RefCell,collections::{HashMap,HashSet,VecDeque},path::{Path,PathBuf},sync::mpsc};
use windows_sys::Win32::{Foundation::{HWND,POINT,RECT},Graphics::Gdi::*,UI::WindowsAndMessaging::PostMessageW};
use windows::{core::PCWSTR, Win32::{Foundation::SIZE,System::Com::*,UI::Shell::*}};

pub const READY: u32 = 0x8000+361;
struct Image { handle: isize, width: i32, height: i32 }
impl Drop for Image {
    fn drop(&mut self) { unsafe { DeleteObject(self.handle as _); } }
}

fn read(path: &Path) -> Option<Image> {
    use std::os::windows::fs::MetadataExt;
    let meta = path.symlink_metadata().ok()?;
    if meta.file_attributes() & (0x1000|0x40000|0x400000) != 0 { return None; }
    let file = super::wide(&path.to_string_lossy());
    unsafe {
        let shell=||{
            let factory: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(file.as_ptr()),None).ok()?;
            factory.GetImage(SIZE{cx:320,cy:320},SIIGBF_THUMBNAILONLY).ok()
        };
        let native=||super::art::fallback(path,320);
        let bmp=if crate::media_formats::matches(path,crate::media_formats::AUDIO) {
            native().or_else(shell)
        }else{shell().or_else(native)}?;
        let mut b = BITMAP::default();
        GetObjectW(bmp.0,size_of::<BITMAP>() as _,(&mut b as *mut BITMAP).cast());
        let image = Image {handle:bmp.0 as isize,width:b.bmWidth,height:b.bmHeight};
        (image.width > 0 && image.height > 0 && image.width.max(image.height) <= 1024).then_some(image)
    }
}

struct Cache {
    jobs: mpsc::SyncSender<(isize,PathBuf)>,
    ready: mpsc::Receiver<(PathBuf,Option<Image>)>,
    in_flight: HashSet<PathBuf>,
    keys: VecDeque<PathBuf>,
    cache: HashMap<PathBuf,Option<Image>>,
}

impl Cache {
    fn new() -> Self {
        let (jobs,rx) = mpsc::sync_channel::<(isize,PathBuf)>(20);
        let (done,ready) = mpsc::channel();
        std::thread::spawn(move || unsafe {
            if CoInitializeEx(None,COINIT_APARTMENTTHREADED).is_err() {return;}
            for (hwnd,path) in rx {
                let result = read(&path);
                if done.send((path,result)).is_err() { break; }
                PostMessageW(hwnd as HWND,READY,0,0);
            }
            CoUninitialize();
        });
        Self { jobs,ready,in_flight:HashSet::new(),keys:VecDeque::new(),cache:HashMap::new() }
    }
    fn get(&mut self, hwnd: HWND, path: &Path) -> Option<&Image> {
        for (path,result) in self.ready.try_iter() {
            self.in_flight.remove(&path);
            if self.keys.len() >= 112 && let Some(old) = self.keys.pop_front() { self.cache.remove(&old); }
            self.keys.push_back(path.clone());
            self.cache.insert(path,result);
        }
        if !self.cache.contains_key(path) && !self.in_flight.contains(path)
            && self.jobs.try_send((hwnd as isize,path.into())).is_ok() {
            self.in_flight.insert(path.into());
        }
        self.cache.get(path)?.as_ref()
    }
}
thread_local! { static CACHE: RefCell<Cache> = RefCell::new(Cache::new()); }

pub fn clear() {
    CACHE.with_borrow_mut(|cache| {
        cache.keys.clear();
        cache.cache.clear();
    });
}

pub fn draw(h: HWND, dc: HDC, path: &Path, rect: RECT, radius: i32) -> bool {
    CACHE.with_borrow_mut(|cache| {
        let Some(image) = cache.get(h,path) else { return false };
        let (w,ht) = (rect.right-rect.left,rect.bottom-rect.top);
        if w <= 0 || ht <= 0 { return false; }
        let scale = (image.width as f64/w as f64).min(image.height as f64/ht as f64);
        let (sw,sh) = ((scale*w as f64).round() as i32,(scale*ht as f64).round() as i32);
        unsafe {
            // The list's buffered DC shifts its viewport below the header. GDI regions use device coordinates.
            let mut corners = [POINT { x: rect.left, y: rect.top }, POINT { x: rect.right, y: rect.bottom }];
            if LPtoDP(dc,corners.as_mut_ptr(),2) == 0 { return false; }
            let [tl,br] = corners;
            let src = CreateCompatibleDC(dc);
            if src.is_null() { return false; }
            let prev = SelectObject(src,image.handle as _);
            if prev.is_null() { DeleteDC(src); return false; }
            let saved = SaveDC(dc);
            let mut painted = false;
            if saved != 0 {
                let clip = CreateRoundRectRgn(tl.x,tl.y,br.x+1,br.y+1,radius*2,radius*2);
                if !clip.is_null() {
                    ExtSelectClipRgn(dc,clip,RGN_AND);
                    DeleteObject(clip as _);
                }
                SetStretchBltMode(dc, HALFTONE);
                SetBrushOrgEx(dc,0,0,std::ptr::null_mut());
                painted = StretchBlt(dc,rect.left,rect.top,w,ht,src,(image.width-sw)/2,(image.height-sh)/2,sw,sh,SRCCOPY) != 0;
                RestoreDC(dc,saved);
            }
            SelectObject(src,prev);
            DeleteDC(src as _);
            painted
        }
    })
}
