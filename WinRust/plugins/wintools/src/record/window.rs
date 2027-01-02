use super::{app_audio, mp4, plan, PAUSED, STOP, TIME};
use std::{path::Path, sync::atomic::Ordering::Relaxed, thread, time::{Duration, Instant}};
use windows::{
    core::{factory, Interface, Result},
    Graphics::{Capture::*, DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat}, SizeInt32},
    Win32::{
        Foundation::{E_FAIL, HMODULE, HWND},
        Graphics::{Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*, Dxgi::IDXGIDevice},
        System::WinRT::{Direct3D11::*, Graphics::Capture::IGraphicsCaptureItemInterop, RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
        UI::WindowsAndMessaging::{GetWindowThreadProcessId, IsWindowVisible, IsIconic},
    },
};

const FORMAT: DirectXPixelFormat = DirectXPixelFormat::B8G8R8A8UIntNormalized;

pub(super) unsafe fn valid(handle: isize, pid: u32) -> bool {
    let mut current = 0;
    let hwnd = HWND(handle as _);
    pid != 0 && GetWindowThreadProcessId(hwnd, Some(&mut current)) != 0 && current == pid
}

struct Video {
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    api: IDirect3DDevice,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    input: SizeInt32,
    output: (i32, i32),
    last: Option<ID3D11Texture2D>,
    staging: Option<ID3D11Texture2D>,
    pixels: Vec<u8>,
    gpu: bool,
}

impl Drop for Video {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

impl Video {
    unsafe fn start(handle: isize, pid: u32) -> Result<Self> {
        let hwnd = HWND(handle as _);
        if !valid(handle, pid) || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return Err(E_FAIL.into());
        }
        let item: GraphicsCaptureItem = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForWindow(hwnd)?;
        let input = item.Size()?;
        if input.Width < 2 || input.Height < 2 || !valid(handle, pid) { return Err(E_FAIL.into()); }
        let (mut device, mut ctx) = (None, None);
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut ctx))?;
        let (device, ctx) = (device.ok_or(E_FAIL)?, ctx.ok_or(E_FAIL)?);
        let _ = ctx.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
        let api: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)?.cast()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&api, FORMAT, 2, input)?;
        let session = pool.CreateCaptureSession(&item)?;
        session.StartCapture()?;
        let output = plan::video_size(input.Width, input.Height);
        let mut video = Self { device, ctx, api, pool, session, input, output,
            last: None, staging: None, pixels: Vec::new(), gpu: true };
        let start = Instant::now();
        while video.last.is_none() {
            if start.elapsed() > Duration::from_secs(4) || STOP.load(Relaxed) || !valid(handle, pid) {
                return Err(E_FAIL.into());
            }
            video.update()?;
            if video.last.is_none() { thread::sleep(Duration::from_millis(8)); }
        }
        Ok(video)
    }

    unsafe fn texture(&self, w: u32, h: u32, staging: bool) -> Result<ID3D11Texture2D> {
        let mut desc = D3D11_TEXTURE2D_DESC {
            Width: w, Height: h, MipLevels: 1, ArraySize: 1,
            Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            ..Default::default()
        };
        desc.SampleDesc.Count = 1;
        if staging {
            desc.Usage = D3D11_USAGE_STAGING;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        }
        let mut texture = None;
        self.device.CreateTexture2D(&desc, None, Some(&mut texture))?;
        Ok(texture.ok_or(E_FAIL)?)
    }

    unsafe fn update(&mut self) -> Result<()> {
        let Ok(frame) = self.pool.TryGetNextFrame() else { return Ok(()) };
        let size = frame.ContentSize()?;
        if size.Width <= 0 || size.Height <= 0 { return frame.Close(); }
        if size != self.input {
            frame.Close()?;
            self.pool.Recreate(&self.api, FORMAT, 2, size)?;
            self.staging = None;
            self.input = size;
            return Ok(());
        }
        let src: ID3D11Texture2D = frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
        let (w, h) = self.output;
        if self.gpu && (w,h) == (size.Width, size.Height) {
            let dst = self.texture(w as u32, h as u32, false)?;
            self.ctx.CopyResource(&dst, &src);
            self.last = Some(dst);
        } else {
            if self.staging.is_none() {
                self.staging = Some(self.texture(size.Width as u32, size.Height as u32, true)?);
            }
            let stage = self.staging.as_ref().unwrap();
            self.ctx.CopyResource(stage, &src);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(stage, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let rows = std::slice::from_raw_parts(map.pData.cast::<u8>(), map.RowPitch as usize * size.Height as usize);
            fit(rows, map.RowPitch as usize, (size.Width, size.Height), &mut self.pixels, self.output);
            self.ctx.Unmap(stage, 0);
            if self.gpu {
                let dst = self.texture(w as u32, h as u32, false)?;
                self.ctx.UpdateSubresource(&dst, 0, None, self.pixels.as_ptr().cast(), w as u32 * 4, 0);
                self.last = Some(dst);
            }
        }
        frame.Close()
    }

    unsafe fn send(&mut self, out: &mp4::Mp4, n: i64) -> Result<()> {
        self.update()?;
        if self.gpu {
            out.frame_on_gpu(self.last.as_ref().ok_or(E_FAIL)?, n)
        } else {
            if self.pixels.is_empty() { return Err(E_FAIL.into()); }
            out.frame(&self.pixels, n)
        }
    }
}

// Keep the encoded dimensions fixed when the window changes shape.
fn fit(src: &[u8], pitch: usize, (sw,sh): (i32,i32), px: &mut Vec<u8>, (w,h): (i32,i32)) {
    let scale = (w as f64 / sw as f64).min(h as f64 / sh as f64);
    let (fw,fh) = ((sw as f64*scale).round() as usize, (sh as f64*scale).round() as usize);
    let (w,h) = (w as usize,h as usize);
    px.resize(w*h*4, 0);
    if (fw,fh) != (w,h) { px.fill(0); }
    for y in 0..fh {
        let from = (y*sh as usize/fh)*pitch;
        let to = ((y+(h-fh)/2)*w+(w-fw)/2)*4;
        let row = &mut px[to..to+fw*4];
        if fw == sw as usize { row.copy_from_slice(&src[from..from+fw*4]); }
        else {
            for (x,pixel) in row.chunks_exact_mut(4).enumerate() {
                let i = from + (x*sw as usize/fw)*4;
                pixel.copy_from_slice(&src[i..i+4]);
            }
        }
    }
}

pub(super) unsafe fn record(hwnd: isize, pid: u32, audio: bool, path: &Path) -> std::result::Result<Option<String>,String> {
    RoInitialize(RO_INIT_MULTITHREADED).map_err(|_| "window")?;
    let result = run(hwnd, pid, audio, path);
    RoUninitialize();
    if result.is_err() { let _ = std::fs::remove_file(path); }
    result
}

unsafe fn run(hwnd: isize, pid: u32, audio: bool, path: &Path) -> std::result::Result<Option<String>,String> {
    let mf = mp4::Mf::load().ok_or("Media Foundation")?;
    let mut video = Video::start(hwnd, pid).map_err(|e| { eprintln!("Window capture: {e}"); "window" })?;
    let (w,h) = video.output;
    let mut track = if audio { Some(app_audio::open(pid).ok_or("app audio")?) } else { None };
    let hardware = mf.device_manager(&video.device).and_then(|m| mp4::Mp4::create(&mf, path, w, h, audio, Some(&m)))
        .and_then(|out| video.send(&out, 0).map(|_| out));
    let out = match hardware {
        Ok(out) => out,
        Err(_) => {
            video.gpu = false;
            let out = mp4::Mp4::create(&mf, path, w, h, audio, None).map_err(|e| e.to_string())?;
            let start = Instant::now();
            while video.pixels.is_empty() {
                video.update().map_err(|e| e.to_string())?;
                if start.elapsed() > Duration::from_secs(3) { return Err("window".into()); }
                thread::sleep(Duration::from_millis(5));
            }
            video.send(&out, 0).map_err(|e| e.to_string())?;
            out
        }
    };

    let mut pcm = Vec::new();
    if let Some(t) = &track { t.read(&mut pcm); pcm.clear(); }
    let (start,mut clock) = (Instant::now(), plan::Clock::default());
    let (mut last,mut written) = (0,0);
    let mut reason = None;
    while !STOP.load(Relaxed) && valid(hwnd, pid) {
        let tick = start.elapsed().as_nanos() as i64 / 100;
        if let Some(t) = track.as_mut() {
            if !t.read(&mut pcm) { reason = Some("app audio".into()); break; }
        }
        if PAUSED.load(Relaxed) {
            clock.skip(tick);
            pcm.clear();
            thread::sleep(Duration::from_millis(10));
            continue;
        }
        let now = clock.tick(tick);
        TIME.store(now, Relaxed);
        let n = now * plan::fps() / 10_000_000;
        if n > last {
            if let Err(e) = video.send(&out, n) { reason = Some(e.to_string()); break; }
            last = n;
        }
        if track.is_some() {
            let hole = plan::silence(now, written + pcm.len() as i64 / 4);
            pcm.resize(pcm.len() + hole as usize * 4, 0);
            if !pcm.is_empty() {
                if let Err(e) = out.sound(&pcm, written) { reason = Some(e.to_string()); break; }
                written += pcm.len() as i64 / 4;
                pcm.clear();
            }
        }
        let due = (last + 1)*10_000_000/plan::fps() + 1;
        let left = due-now-(start.elapsed().as_nanos() as i64 / 100-tick);
        thread::sleep(Duration::from_nanos(left.max(0) as u64 * 100));
    }
    out.finish().map_err(|e| e.to_string())?;
    Ok(reason)
}

#[test]
fn resize_clears_bars_and_skips_pitch_padding() {
    let mut px=vec![1;32];
    fit(&[2,2,2,2,9,9,9,9,3,3,3,3,9,9,9,9],8,(1,2),&mut px,(4,2));
    assert_eq!(&px[4..8], &[2;4]);
    assert_eq!(&px[20..24], &[3;4]);
    assert_eq!(&px[8..20], &[0;12]);
}
