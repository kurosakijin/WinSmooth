//! Sample the composed wallpaper, never the screen or the already painted labels.
use std::cell::RefCell;

const STEP: usize = 8;

struct Map {
    stride: usize,
    width: usize,
    height: usize,
    luma: Vec<f32>,
}

thread_local! {
    static MAP: RefCell<Option<Map>> = const { RefCell::new(None) };
}

fn luminance(rgb: u32) -> f32 {
    static LINEAR: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    let lut = LINEAR.get_or_init(|| std::array::from_fn(|i| {
        let s = i as f32 / 255.0;
        if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    }));
    let [b, g, r, _] = rgb.to_le_bytes();
    0.2126 * lut[r as usize] + 0.7152 * lut[g as usize] + 0.0722 * lut[b as usize]
}

fn black(l: f32) -> bool {
    (l + 0.05).powi(2) >= 1.05 * 0.05
}

impl Map {
    fn new(px: &[u32], width: usize, height: usize) -> Self {
        let stride = width.div_ceil(STEP);
        let mut luma = Vec::with_capacity(stride * height.div_ceil(STEP));
        for row in (0..height).step_by(STEP) {
            let y = (row + STEP / 2).min(height - 1);
            for col in (0..width).step_by(STEP) {
                let x = (col + STEP / 2).min(width - 1);
                luma.push(luminance(px[y * width + x]));
            }
        }
        Self { stride, width, height, luma }
    }

    fn sample(&self, x: i32, y: i32, width: i32, height: i32) -> Option<f32> {
        let col = |a: i32| a.clamp(0, self.width as i32) as usize;
        let row = |a: i32| a.clamp(0, self.height as i32) as usize;
        let (left,right) = (col(x - width / 2) / STEP, col(x + width / 2).div_ceil(STEP));
        let (top,bottom) = (row(y) / STEP, row(y + height).div_ceil(STEP));
        if left >= right || top >= bottom { return None; }
        let mut sum = 0.0;
        for y in top..bottom {
            let i = y * self.stride;
            sum += self.luma[i+left..i+right].iter().sum::<f32>();
        }
        Some(sum / ((right-left)*(bottom-top)) as f32)
    }
}

pub(super) fn set(px: &[u32], width: usize, height: usize) {
    MAP.replace((!px.is_empty()).then(|| Map::new(px, width, height)));
}

pub(crate) fn black_text(cx: i32, top: i32, width: i32, height: i32) -> bool {
    let (dx,dy) = crate::desk::list_offset();
    let level = MAP.with_borrow(|map| map.as_ref()?.sample(cx + dx, top + dy, width, height));
    black(level.unwrap_or_else(|| luminance(super::bg_color().swap_bytes() >> 8)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn black_and_white_choose_the_higher_contrast() {
        for c in [0x000000, 0x111111, 0x747474, 0x0000ff] { assert!(!black(luminance(c))); }
        for c in [0xffffff, 0x767676, 0xffff00, 0x00ff00] { assert!(black(luminance(c))); }
    }
    #[test]
    fn neighboring_displays_and_partial_cells_are_independent() {
        let px: Vec<_> = (0..193*43).map(|i| if i%193 < 96 { 0xff000000 } else { 0xffffffff }).collect();
        let m = Map::new(&px, 193, 43);
        assert!(!black(m.sample(12, -1, 60, 18).unwrap()));
        assert!(black(m.sample(172, 30, 60, 16).unwrap()));
        assert!(m.sample(-160, 20, 30, 20).is_none());
    }
}
