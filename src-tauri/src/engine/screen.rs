//! Samples the primary screen into a small colour grid for the ambient effect, about 30 times a
//! second. The graphics card shrinks the picture (desktop duplication); where that is not
//! possible Windows does it (GDI), which costs more. Runs only while the ambient effect is active.

use super::effects::ScreenGrid;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use windows::core::{Interface, Result};
use windows::Win32::Foundation::{E_FAIL, HMODULE};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_UNKNOWN, D3D_SRV_DIMENSION_TEXTURE2D};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11ShaderResourceView, ID3D11Texture2D, D3D11_BIND_RENDER_TARGET,
    D3D11_BIND_SHADER_RESOURCE, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_READ,
    D3D11_RESOURCE_MISC_GENERATE_MIPS, D3D11_SDK_VERSION, D3D11_SHADER_RESOURCE_VIEW_DESC, D3D11_SHADER_RESOURCE_VIEW_DESC_0,
    D3D11_TEX2D_SRV, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_MODE_ROTATION_IDENTITY, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1, IDXGIOutput1, IDXGIOutputDuplication, DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject, SetStretchBltMode,
    StretchBlt, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, COLORONCOLOR, DIB_RGB_COLORS, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

const GW: usize = 16;
const GH: usize = 6;
const PACE: Duration = Duration::from_millis(33);

pub fn spawn(grid: Arc<Mutex<ScreenGrid>>, on: Arc<AtomicBool>) {
    thread::spawn(move || {
        let mut card: Option<Card> = None;
        let mut next_try = Instant::now();
        loop {
            if !on.load(Ordering::Relaxed) {
                card = None; // gives the video memory back
                thread::sleep(Duration::from_millis(100));
                continue;
            }
            let start = Instant::now();
            if card.is_none() && start >= next_try {
                next_try = start + Duration::from_secs(5);
                match unsafe { Card::open() } {
                    Ok(c) => card = Some(c),
                    Err(e) => log::warn!("screen capture without the graphics card: {}", e.message()),
                }
            }
            let px = match &card {
                Some(c) => match unsafe { c.read(100) } {
                    Ok(px) => px, // None = the picture did not change
                    Err(_) => {
                        // another resolution, a full-screen game, the lock screen: open it again
                        card = None;
                        next_try = Instant::now();
                        thread::sleep(PACE);
                        continue;
                    }
                },
                None => unsafe { gdi() },
            };
            if let Some(px) = px {
                *grid.lock() = ScreenGrid { w: GW, h: GH, px };
            }
            if let Some(rest) = PACE.checked_sub(start.elapsed()) {
                thread::sleep(rest);
            }
        }
    });
}

/// Average of each grid cell of a small BGRA picture, a little more colourful than the screen so
/// the keyboard shows its colour and not its grey average.
fn cells(buf: &[u8], w: usize, h: usize, pitch: usize) -> Vec<[f32; 3]> {
    let mut px = Vec::with_capacity(GW * GH);
    for gy in 0..GH {
        for gx in 0..GW {
            let (x0, x1) = (gx * w / GW, ((gx + 1) * w / GW).max(gx * w / GW + 1));
            let (y0, y1) = (gy * h / GH, ((gy + 1) * h / GH).max(gy * h / GH + 1));
            let mut sum = [0f32; 3];
            for y in y0..y1 {
                for x in x0..x1 {
                    let o = y * pitch + x * 4;
                    for c in 0..3 {
                        sum[c] += buf[o + 2 - c] as f32;
                    }
                }
            }
            let c = sum.map(|v| v / ((x1 - x0) * (y1 - y0)) as f32);
            let grey = (c[0] + c[1] + c[2]) / 3.0;
            px.push(c.map(|v| (grey + (v - grey) * 1.6).clamp(0.0, 255.0)));
        }
    }
    px
}

/// Desktop duplication: the screen's picture stays on the graphics card, which shrinks it.
struct Card {
    ctx: ID3D11DeviceContext,
    dup: IDXGIOutputDuplication,
    /// the whole picture with all its half sizes
    full: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    /// one of the small sizes, readable from here
    small: ID3D11Texture2D,
    level: u32,
    w: usize,
    h: usize,
}

impl Card {
    unsafe fn open() -> Result<Card> {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut a = 0;
        while let Ok(adapter) = factory.EnumAdapters1(a) {
            a += 1;
            let mut o = 0;
            while let Ok(output) = adapter.EnumOutputs(o) {
                o += 1;
                let d = output.GetDesc()?;
                // the primary screen is the one at 0, 0
                if d.AttachedToDesktop.as_bool() && d.DesktopCoordinates.left == 0 && d.DesktopCoordinates.top == 0 {
                    if d.Rotation.0 > DXGI_MODE_ROTATION_IDENTITY.0 {
                        return Err(windows::core::Error::new(E_FAIL, "rotated screen"));
                    }
                    return Self::on(&adapter, output.cast()?);
                }
            }
        }
        Err(windows::core::Error::new(E_FAIL, "no primary screen"))
    }

    unsafe fn on(adapter: &IDXGIAdapter1, output: IDXGIOutput1) -> Result<Card> {
        let (mut device, mut ctx) = (None::<ID3D11Device>, None::<ID3D11DeviceContext>);
        D3D11CreateDevice(adapter, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut ctx))?;
        let (Some(device), Some(ctx)) = (device, ctx) else { return Err(E_FAIL.into()) };
        let dup = output.DuplicateOutput(&device)?;
        let mode = dup.GetDesc().ModeDesc;
        // the smallest size that still has a few pixels for every cell
        let mut level = 0;
        while mode.Width >> (level + 1) >= 6 * GW as u32 && mode.Height >> (level + 1) >= 4 * GH as u32 {
            level += 1;
        }
        let (w, h) = (mode.Width >> level, mode.Height >> level);
        let mut desc = D3D11_TEXTURE2D_DESC {
            Width: mode.Width,
            Height: mode.Height,
            MipLevels: level + 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
        };
        let mut full = None;
        device.CreateTexture2D(&desc, None, Some(&mut full))?;
        desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0, ..desc };
        let mut small = None;
        device.CreateTexture2D(&desc, None, Some(&mut small))?;
        let (Some(full), Some(small)) = (full, small) else { return Err(E_FAIL.into()) };
        let all = D3D11_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            ViewDimension: D3D_SRV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: level + 1 } },
        };
        let mut view = None;
        device.CreateShaderResourceView(&full, Some(&all), Some(&mut view))?;
        let Some(view) = view else { return Err(E_FAIL.into()) };
        Ok(Card { ctx, dup, full, view, small, level, w: w as usize, h: h as usize })
    }

    /// `None` when nothing on the screen changed within `wait` milliseconds.
    unsafe fn read(&self, wait: u32) -> Result<Option<Vec<[f32; 3]>>> {
        let (mut info, mut res) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
        match self.dup.AcquireNextFrame(wait, &mut info, &mut res) {
            Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(None),
            r => r?,
        }
        let fresh = info.LastPresentTime != 0; // otherwise only the mouse pointer moved
        if let (true, Some(res)) = (fresh, &res) {
            let picture: ID3D11Texture2D = res.cast()?;
            self.ctx.CopySubresourceRegion(&self.full, 0, 0, 0, 0, &picture, 0, None);
        }
        drop(res);
        self.dup.ReleaseFrame()?;
        if !fresh {
            return Ok(None);
        }
        self.ctx.GenerateMips(&self.view);
        self.ctx.CopySubresourceRegion(&self.small, 0, 0, 0, 0, &self.full, self.level, None);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        self.ctx.Map(&self.small, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
        let pitch = map.RowPitch as usize;
        let buf = std::slice::from_raw_parts(map.pData as *const u8, pitch * (self.h - 1) + self.w * 4);
        let px = cells(buf, self.w, self.h, pitch);
        self.ctx.Unmap(&self.small, 0);
        Ok(Some(px))
    }
}

unsafe fn gdi() -> Option<Vec<[f32; 3]>> {
    const SUB: usize = 6; // samples per grid cell side
    let (w, h) = ((GW * SUB) as i32, (GH * SUB) as i32);
    let screen = GetDC(None);
    let mem = CreateCompatibleDC(Some(screen));
    let bmp = CreateCompatibleBitmap(screen, w, h);
    let old = SelectObject(mem, bmp.into());
    SetStretchBltMode(mem, COLORONCOLOR);
    let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
    let ok = StretchBlt(mem, 0, 0, w, h, Some(screen), 0, 0, sw, sh, SRCCOPY).as_bool();
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let lines = GetDIBits(mem, bmp, 0, h as u32, Some(buf.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
    SelectObject(mem, old);
    let _ = DeleteObject(bmp.into());
    let _ = DeleteDC(mem);
    ReleaseDC(None, screen);
    (ok && lines != 0).then(|| cells(&buf, w as usize, h as usize, w as usize * 4))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_average_and_gain_colour() {
        // left half red-ish, right half grey; rows padded like a graphics card does
        let (w, h, pitch) = (32, 12, 32 * 4 + 16);
        let mut buf = vec![255u8; pitch * h];
        for y in 0..h {
            for x in 0..w {
                buf[y * pitch + x * 4..][..3].copy_from_slice(if x < 16 { &[40, 40, 120] } else { &[90, 90, 90] });
            }
        }
        let px = cells(&buf, w, h, pitch);
        assert_eq!(px.len(), GW * GH);
        assert!(px[0][0] > 120.0 && px[0][2] < 40.0, "{:?}", px[0]);
        assert!(px[GW - 1].iter().all(|v| (*v - 90.0).abs() < 0.01), "{:?}", px[GW - 1]);
    }

    /// `cargo test --lib both_ways_see_the_same_screen -- --ignored --nocapture`
    #[test]
    #[ignore = "looks at this PC's screen"]
    fn both_ways_see_the_same_screen() {
        unsafe {
            let card = Card::open().unwrap();
            println!("small picture {}x{}", card.w, card.h);
            let mut a = None;
            for _ in 0..20 {
                a = card.read(200).unwrap().or(a);
            }
            let (a, b) = (a.expect("a picture"), gdi().unwrap());
            let off = a.iter().zip(&b).flat_map(|(x, y)| (0..3).map(move |c| (x[c] - y[c]).abs())).sum::<f32>() / (a.len() * 3) as f32;
            println!("average difference {off:.1} of 255");
            assert!(off < 30.0);
            for (name, f) in [("card", &(|| drop(card.read(100))) as &dyn Fn()), ("gdi", &|| drop(gdi()))] {
                let mut ms: Vec<f32> = (0..40).map(|_| { let t = Instant::now(); f(); let e = t.elapsed().as_secs_f32() * 1000.0; thread::sleep(PACE); e }).collect();
                ms.sort_by(f32::total_cmp);
                println!("{name}: median {:.1} ms, worst {:.1} ms", ms[20], ms[39]);
            }
        }
    }
}
