use super::*;
use windows::Win32::Graphics::{Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*, Dxgi::{Common::*, *}};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

struct Surface(HWND, IDXGISwapChain);
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            let _ = self.1.SetFullscreenState(false,None);
            let _ = DestroyWindow(self.0);
        }
    }
}

#[test]
#[ignore = "Shows a fullscreen D3D11 paddle game and saves one local recording"]
fn live_fullscreen_game() {
    let exe = std::env::var_os("WINSMOOTH_TEST_RECORDER").map(std::path::PathBuf::from).unwrap_or_else(||
        std::path::PathBuf::from(std::env::var_os("ProgramFiles").unwrap()).join(r"wintools\wintools.exe"));
    assert!(exe.is_file() && !game_recording(false));
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let monitor = MonitorFromPoint(POINT::default(),MONITOR_DEFAULTTOPRIMARY);
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        assert!(GetMonitorInfoW(monitor,&mut m).as_bool());
        let (w,h) = (m.rcMonitor.right as usize,m.rcMonitor.bottom as usize);
        let window = CreateWindowExW(WS_EX_TOPMOST, w!("STATIC"), w!("WinSmooth paddle test"),
            WS_POPUP | WS_VISIBLE, 0,0,w as i32,h as i32,None,None,None,None).unwrap();
        let _ = SetForegroundWindow(window);
        let desc = DXGI_SWAP_CHAIN_DESC {
            BufferDesc: DXGI_MODE_DESC { Width:w as _,Height:h as _,Format:DXGI_FORMAT_B8G8R8A8_UNORM,..Default::default() },
            SampleDesc: DXGI_SAMPLE_DESC {Count:1,Quality:0},BufferUsage:DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount:2,OutputWindow:window,Windowed:true.into(),SwapEffect:DXGI_SWAP_EFFECT_DISCARD,
            ..Default::default()
        };
        let (mut chain,mut device,mut ctx)=(None,None,None);
        D3D11CreateDeviceAndSwapChain(None,D3D_DRIVER_TYPE_HARDWARE,HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,None,D3D11_SDK_VERSION,Some(&desc),Some(&mut chain),
            Some(&mut device),None,Some(&mut ctx)).unwrap();
        let surface=Surface(window,chain.unwrap());
        let (ctx,swap)=(ctx.unwrap(),&surface.1);
        swap.SetFullscreenState(true,None).unwrap();
        let target:ID3D11Texture2D=swap.GetBuffer(0).unwrap();
        let active=|| {
            let mut on=BOOL::default();
            swap.GetFullscreenState(Some(&mut on),None).is_ok() && on.as_bool() && GetForegroundWindow()==window
        };
        let mut pixels=vec![0xff101827u32;w*h];
        let mut msg=MSG::default();
        let (mut x,mut y,mut vx,mut vy)=(0.50f32,0.37f32,0.53f32,0.63f32);
        let (mut left,mut right)=(0.5f32,0.5f32);
        let mut last=Instant::now();
        let start=last;
        let mut frames=0;
        let mut worker=None;
        let mut png=None;
        while start.elapsed()<Duration::from_secs(9) && active() {
            while PeekMessageW(&mut msg,None,0,0,PM_REMOVE).as_bool() {
                let _=TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if !active() { break; }
            let dt=last.elapsed().as_secs_f32().min(0.04);
            last=Instant::now();
            x+=vx*dt;
            y+=vy*dt;
            if !(0.035..=0.965).contains(&y) { vy= -vy; y=y.clamp(0.035,0.965); }
            let mut pointer=POINT::default();
            let _=GetCursorPos(&mut pointer);
            let human=pointer.y as f32/h as f32;
            left+=(if (human-0.5).abs()>0.25 {human-left} else {y-left}).clamp(-dt,dt);
            right+=(y-right).clamp(-dt,dt);
            if (x<=0.06 && vx<0. && (y-left).abs()<0.13) || (x>=0.94 && vx>0. && (y-right).abs()<0.13) { vx= -vx; }
            if !(0.0..=1.).contains(&x) { x=0.5; y=0.5; }
            pixels.fill(0xff101827);
            let mut rect=|a:f32,b:f32,r:f32,s:f32,color:u32| {
                let x0=((a-r)*w as f32) as usize;
                let x1=(((a+r)*w as f32) as usize).min(w);
                for j in ((b-s)*h as f32) as usize..(((b+s)*h as f32) as usize).min(h) {
                    pixels[j*w+x0..j*w+x1].fill(color);
                }
            };
            for i in 0..18 { rect(0.5,(i as f32+0.5)/18.,0.001,0.014,0xff415776); }
            rect(0.04,left,0.009,0.11,0xff40d5aa);
            rect(0.96,right,0.009,0.11,0xff9a8bff);
            rect(x,y,0.011,0.019,0xffffe5ad);
            ctx.UpdateSubresource(&target,0,None,pixels.as_ptr().cast(),(w*4) as _,0);
            if let Err(e)=swap.Present(1,DXGI_PRESENT(0)).ok() { eprintln!("Present failed {e}"); break; }
            frames+=1;
            if worker.is_none() && start.elapsed()>Duration::from_secs(1) {
                let path=exe.clone();
                let id=monitor.0 as isize;
                png=game_shot(id);
                worker=Some(std::thread::spawn(move || record_with(&path,id)));
            }
        }
        let mut state=BOOL::default();
        swap.GetFullscreenState(Some(&mut state),None).unwrap();
        eprintln!("Fullscreen {} foreground {} our window {} after {:?}",state.as_bool(),class(GetForegroundWindow()),GetForegroundWindow()==window,start.elapsed());
        let held=active() && start.elapsed()>=Duration::from_secs(9);
        let child=worker.expect("could not establish exclusive focus");
        let signalled=!child.is_finished() && game_recording(true);
        let file=child.join().unwrap().unwrap();
        drop(surface);
        CoUninitialize();
        println!("Exclusive {held}, {frames} rendered frames\nPNG: {}\nMP4: {file}",png.unwrap().display());
        assert!(held && signalled && frames>120);
    }
}

#[test]
#[ignore = "Requires the local Half-Life intro map running fullscreen"]
fn live_half_life_capture() {
    let exe = std::env::var_os("WINSMOOTH_TEST_RECORDER").map(std::path::PathBuf::from).unwrap_or_else(||
        std::path::PathBuf::from(std::env::var_os("ProgramFiles").unwrap()).join(r"wintools\wintools.exe"));
    assert!(exe.is_file() && !game_recording(false));
    unsafe {
        CoInitializeEx(None,COINIT_MULTITHREADED).ok().unwrap();
        let _=SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let started=Instant::now();
        let (game,monitor)=loop {
            let front=GetForegroundWindow();
            let output=MonitorFromWindow(front,MONITOR_DEFAULTTONEAREST);
            let mut m=MONITORINFO { cbSize:size_of::<MONITORINFO>() as _,..Default::default() };
            let mut bounds=RECT::default();
            if process_path(pid(front)).is_some_and(|p|p.to_ascii_lowercase().ends_with(r"\half-life\hl.exe"))
                && GetMonitorInfoW(output,&mut m).as_bool() && GetWindowRect(front,&mut bounds).is_ok()
                && bounds==m.rcMonitor {
                println!("Half-Life {}x{} fullscreen",bounds.right-bounds.left,bounds.bottom-bounds.top);
                break (front,output.0 as isize)
            }
            assert!(started.elapsed()<Duration::from_secs(50),"Half-Life never reached fullscreen");
            std::thread::sleep(Duration::from_millis(200));
        };
        std::thread::sleep(Duration::from_secs(7));
        assert_eq!(game,GetForegroundWindow());
        let png=game_shot(monitor);
        let child=std::thread::spawn(move || record_with(&exe,monitor));
        let interval=Instant::now();
        while interval.elapsed()<Duration::from_secs(8) && GetForegroundWindow()==game && !child.is_finished() {
            std::thread::sleep(Duration::from_millis(20));
        }
        let held=GetForegroundWindow()==game && interval.elapsed()>=Duration::from_secs(8);
        let signalled=!child.is_finished() && game_recording(true);
        let file=child.join().unwrap().unwrap();
        CoUninitialize();
        println!("Focus held {held}\nPNG: {}\nMP4: {file}",png.unwrap().display());
        assert!(held && signalled);
    }
}
