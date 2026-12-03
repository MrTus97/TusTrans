//! The 文 app icon, drawn at runtime (no image files): a blue rounded square
//! with a white glyph, plus a green dot when auto mode is on.

use std::ffi::c_void;
use std::ptr::null_mut;

use crate::win32::*;

const BLUE: (f32, f32, f32) = (37.0, 99.0, 235.0);
const GREEN: (f32, f32, f32) = (34.0, 197.0, 94.0);
const WHITE: (f32, f32, f32) = (255.0, 255.0, 255.0);

/// Fraction (0..1) of the pixel at (px, py) inside `inside`, using 4x4 samples.
fn coverage(px: i32, py: i32, inside: impl Fn(f32, f32) -> bool) -> f32 {
    let mut hits = 0;
    for sy in 0..4 {
        for sx in 0..4 {
            if inside(px as f32 + (sx as f32 + 0.5) / 4.0, py as f32 + (sy as f32 + 0.5) / 4.0) {
                hits += 1;
            }
        }
    }
    hits as f32 / 16.0
}

fn lerp(a: (f32, f32, f32), b: (f32, f32, f32), t: f32) -> (f32, f32, f32) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t)
}

/// Grayscale coverage (0..255 per pixel) of `glyph` drawn with GDI.
fn glyph_mask(size: i32, glyph: &str) -> Vec<u8> {
    let mut mask = vec![0u8; (size * size) as usize];
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = size;
        info.bmiHeader.biHeight = -size; // top-down
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut c_void = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            DeleteDC(dc);
            return mask;
        }
        let old_bitmap = SelectObject(dc, bitmap);
        let face = wide("Yu Gothic UI");
        let font = CreateFontW(
            -((size as f32 * 0.72) as i32).max(9),
            0, 0, 0, FW_BOLD, 0, 0, 0,
            DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, DEFAULT_PITCH,
            face.as_ptr(),
        );
        let old_font = SelectObject(dc, font);
        SetTextColor(dc, rgb(255, 255, 255));
        SetBkMode(dc, TRANSPARENT);
        let text = wide(glyph);
        let mut rect = RECT { left: 0, top: 0, right: size, bottom: size };
        DrawTextW(dc, text.as_ptr(), -1, &mut rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        GdiFlush();
        let pixels = std::slice::from_raw_parts(bits as *const u32, (size * size) as usize);
        for (m, p) in mask.iter_mut().zip(pixels) {
            *m = ((p >> 8) & 0xFF) as u8; // green channel of white-on-black
        }
        SelectObject(dc, old_font);
        DeleteObject(font);
        SelectObject(dc, old_bitmap);
        DeleteObject(bitmap);
        DeleteDC(dc);
    }
    mask
}

/// BGRA pixels (straight alpha) of the icon at `size` x `size`.
fn render(size: i32, auto_on: bool) -> Vec<u8> {
    let s = size as f32;
    let radius = s * 0.22;
    let glyph = glyph_mask(size, "文");
    let dot = s * 0.42;
    let (dcx, dcy) = (s - dot / 2.0 - 0.5, s - dot / 2.0 - 0.5);
    let ring = (s * 0.06).max(1.0);
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let square = coverage(px, py, |x, y| {
                let cx = x.clamp(radius, s - radius);
                let cy = y.clamp(radius, s - radius);
                (x - cx).powi(2) + (y - cy).powi(2) <= radius * radius
            });
            let g = glyph[(py * size + px) as usize] as f32 / 255.0;
            let mut color = lerp(BLUE, WHITE, g);
            let mut alpha = square;
            if auto_on {
                let outer = coverage(px, py, |x, y| (x - dcx).powi(2) + (y - dcy).powi(2) <= (dot / 2.0).powi(2));
                let inner = coverage(px, py, |x, y| {
                    (x - dcx).powi(2) + (y - dcy).powi(2) <= (dot / 2.0 - ring).max(0.0).powi(2)
                });
                color = lerp(color, WHITE, outer);
                color = lerp(color, GREEN, inner);
                alpha = alpha.max(outer);
            }
            out.extend_from_slice(&[color.2 as u8, color.1 as u8, color.0 as u8, (alpha * 255.0).round() as u8]);
        }
    }
    out
}

pub fn create_icon(size: i32, auto_on: bool) -> HICON {
    let pixels = render(size, auto_on);
    unsafe {
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = size;
        info.bmiHeader.biHeight = -size;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut c_void = null_mut();
        let color = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if color.is_null() || bits.is_null() {
            return null_mut();
        }
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());
        let mask_bits = vec![0u8; ((size + 15) / 16 * 2 * size) as usize];
        let mask = CreateBitmap(size, size, 1, 1, mask_bits.as_ptr() as *const c_void);
        let icon_info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&icon_info);
        DeleteObject(color);
        DeleteObject(mask);
        icon
    }
}

/// Icons at the sizes Windows wants for the current DPI.
pub struct AppIcons {
    pub small: HICON,
    pub big: HICON,
    pub small_auto: HICON,
}

impl AppIcons {
    pub fn new() -> AppIcons {
        let dpi = unsafe { GetDpiForSystem() };
        let small = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) }.max(16);
        let big = unsafe { GetSystemMetricsForDpi(SM_CXICON, dpi) }.max(32);
        AppIcons {
            small: create_icon(small, false),
            big: create_icon(big, false),
            small_auto: create_icon(small, true),
        }
    }
}

impl Drop for AppIcons {
    fn drop(&mut self) {
        unsafe {
            for icon in [self.small, self.big, self.small_auto] {
                if !icon.is_null() {
                    DestroyIcon(icon);
                }
            }
        }
    }
}
