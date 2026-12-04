//! Reads the text in a screen region (OCR) so it can be translated.
//!
//! Windows OCR (built into Windows 10/11, offline, free) does English and
//! Japanese. It has no Vietnamese, so Tesseract, when installed, reads
//! Vietnamese. Which engine runs:
//!
//! | Source language | Engine                                                        |
//! | --------------- | ------------------------------------------------------------- |
//! | auto            | Windows Japanese if the result is Japanese, else Windows      |
//! |                 | English; Tesseract (vie) if that looks like Vietnamese        |
//! | en / ja         | Windows (Tesseract eng / jpn if Windows lacks the language)   |
//! | vi              | Tesseract (vie); Windows English, with a warning, without it  |

pub mod install;
pub mod tesseract;
pub mod winrt;

use crate::langdetect::{detect_language, is_japanese};
use crate::languages::Lang;
use tesseract::Tesseract;
use winrt::{Recognizer, WindowsOcr};

/// Install command for the Windows Japanese OCR pack (PowerShell as Administrator).
pub const JA_INSTALL_COMMAND: &str = "Add-WindowsCapability -Online -Name \"Language.OCR~~~ja-JP~0.0.1.0\"";
pub const EN_INSTALL_COMMAND: &str = "Add-WindowsCapability -Online -Name \"Language.OCR~~~en-US~0.0.1.0\"";

/// Windows OCR handles big images, but a 2x copy of a whole 4K screen would
/// need hundreds of MB: only enlarge regions up to this many pixels.
const MAX_UPSCALE_PIXELS: usize = 2_500_000;

/// A BGRA image (8 bits per channel, rows top to bottom, no padding).
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub bgra: Vec<u8>,
}

impl Image {
    pub fn new(width: usize, height: usize, bgra: Vec<u8>) -> Image {
        assert_eq!(bgra.len(), width * height * 4, "BGRA buffer size");
        Image { width, height, bgra }
    }

    fn pixel(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.width + x) * 4;
        [self.bgra[i], self.bgra[i + 1], self.bgra[i + 2], self.bgra[i + 3]]
    }

    /// Bilinear resize to `width` x `height` (each at least 1).
    pub fn resized(&self, width: usize, height: usize) -> Image {
        let (width, height) = (width.max(1), height.max(1));
        if (width, height) == (self.width, self.height) {
            return self.clone();
        }
        let mut out = vec![0u8; width * height * 4];
        let sx = self.width as f32 / width as f32;
        let sy = self.height as f32 / height as f32;
        // Source position and weight for each output column (same for every row).
        let columns: Vec<(usize, usize, f32)> = (0..width)
            .map(|x| {
                let fx = ((x as f32 + 0.5) * sx - 0.5).clamp(0.0, (self.width - 1) as f32);
                let x0 = fx as usize;
                (x0, (x0 + 1).min(self.width - 1), fx - x0 as f32)
            })
            .collect();
        for y in 0..height {
            let fy = ((y as f32 + 0.5) * sy - 0.5).clamp(0.0, (self.height - 1) as f32);
            let y0 = fy as usize;
            let y1 = (y0 + 1).min(self.height - 1);
            let wy = fy - y0 as f32;
            for (x, &(x0, x1, wx)) in columns.iter().enumerate() {
                let (a, b, c, d) = (self.pixel(x0, y0), self.pixel(x1, y0), self.pixel(x0, y1), self.pixel(x1, y1));
                let o = (y * width + x) * 4;
                for ch in 0..4 {
                    let top = a[ch] as f32 + (b[ch] as f32 - a[ch] as f32) * wx;
                    let bottom = c[ch] as f32 + (d[ch] as f32 - c[ch] as f32) * wx;
                    out[o + ch] = (top + (bottom - top) * wy + 0.5) as u8;
                }
            }
        }
        Image::new(width, height, out)
    }

    pub fn scaled(&self, factor: f32) -> Image {
        let w = (self.width as f32 * factor).round() as usize;
        let h = (self.height as f32 * factor).round() as usize;
        self.resized(w, h)
    }

    /// Most common color along the border (quantized): the background, as a
    /// tight selection usually has text in the middle.
    fn border_color(&self) -> [u8; 4] {
        // (count, sum of B G R) per color with 4 bits per channel.
        let mut counts = vec![(0u32, [0u32; 3]); 4096];
        let mut add = |x: usize, y: usize| {
            let p = self.pixel(x, y);
            let key = ((p[0] as usize >> 4) << 8) | ((p[1] as usize >> 4) << 4) | (p[2] as usize >> 4);
            let entry = &mut counts[key];
            entry.0 += 1;
            for ch in 0..3 {
                entry.1[ch] += p[ch] as u32;
            }
        };
        for x in 0..self.width {
            add(x, 0);
            add(x, self.height - 1);
        }
        for y in 0..self.height {
            add(0, y);
            add(self.width - 1, y);
        }
        let (n, sum) = counts.into_iter().max_by_key(|(n, _)| *n).filter(|(n, _)| *n > 0).unwrap_or((1, [255; 3]));
        [(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8, 255]
    }

    /// Adds a `pad`-pixel margin of the background color: OCR engines miss
    /// letters that touch the image edge.
    pub fn padded(&self, pad: usize) -> Image {
        let (w, h) = (self.width + 2 * pad, self.height + 2 * pad);
        let bg = self.border_color();
        let mut out = bg.repeat(w * h);
        for y in 0..self.height {
            let src = &self.bgra[y * self.width * 4..(y + 1) * self.width * 4];
            let start = ((y + pad) * w + pad) * 4;
            out[start..start + src.len()].copy_from_slice(src);
        }
        Image::new(w, h, out)
    }

    /// Gray copy with dark text on a light background (Tesseract reads
    /// light-on-dark text poorly).
    pub fn dark_on_light(&self) -> Image {
        let mut out = Vec::with_capacity(self.bgra.len());
        let mut total = 0u64;
        for p in self.bgra.as_chunks::<4>().0 {
            let luma = ((p[2] as u32 * 299 + p[1] as u32 * 587 + p[0] as u32 * 114) / 1000) as u8;
            total += luma as u64;
            out.extend_from_slice(&[luma, luma, luma, 255]);
        }
        let pixels = (self.width * self.height).max(1) as u64;
        if total / pixels < 128 {
            for p in out.as_chunks_mut::<4>().0 {
                let v = 255 - p[0];
                p[..3].copy_from_slice(&[v, v, v]);
            }
        }
        Image::new(self.width, self.height, out)
    }
}

/// A recognized word and its box, in pixels of the image given to the engine.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub words: Vec<Word>,
}

/// Chinese/Japanese characters and full-width punctuation: no spaces around them.
fn is_cjk(c: char) -> bool {
    is_japanese(c) || matches!(c as u32, 0x3000..=0x303F | 0xFF00..=0xFFEF)
}

impl Line {
    /// Words joined with spaces, except next to Japanese characters: Windows
    /// OCR returns each kanji/kana as a separate word.
    pub fn text(&self) -> String {
        let mut out = String::new();
        for word in &self.words {
            let text = word.text.trim();
            if text.is_empty() {
                continue;
            }
            if let (Some(a), Some(b)) = (out.chars().last(), text.chars().next()) {
                if !is_cjk(a) && !is_cjk(b) {
                    out.push(' ');
                }
            }
            out.push_str(text);
        }
        out
    }

    fn bounds(&self) -> (f32, f32, f32, f32) {
        self.words.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |(l, t, r, b), w| {
            (l.min(w.left), t.min(w.top), r.max(w.right), b.max(w.bottom))
        })
    }
}

fn ends_sentence(text: &str) -> bool {
    let trimmed = text.trim_end_matches(|c: char| "\"'”’」』)）]】".contains(c) || c.is_whitespace());
    trimmed.ends_with(|c: char| ".!?:;。！？：；…".contains(c))
}

fn starts_list_item(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if "•·・-–—*●○■□▪◦►▶※".contains(first) {
        return true;
    }
    // "1." "2)" "10." ...
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    !digits.is_empty() && text[digits.len()..].starts_with(['.', ')', '、'])
}

/// Text of the lines, with the lines of a wrapped paragraph joined: a
/// sentence cut in two by a line break translates badly. A line ends the
/// paragraph if it is short, ends a sentence, or the next line is a list
/// item or further down than normal line spacing.
pub fn assemble(lines: &[Line]) -> String {
    let lines: Vec<(String, (f32, f32, f32, f32))> =
        lines.iter().map(|l| (l.text(), l.bounds())).filter(|(t, _)| !t.is_empty()).collect();
    if lines.is_empty() {
        return String::new();
    }
    let mut heights: Vec<f32> = lines.iter().map(|(_, b)| b.3 - b.1).collect();
    heights.sort_by(f32::total_cmp);
    let line_h = heights[heights.len() / 2].max(1.0);
    let left = lines.iter().map(|(_, b)| b.0).fold(f32::MAX, f32::min);
    let right = lines.iter().map(|(_, b)| b.2).fold(f32::MIN, f32::max);
    let width = (right - left).max(1.0);

    let mut out = String::new();
    for (i, (text, bounds)) in lines.iter().enumerate() {
        if i > 0 {
            let (prev_text, prev) = &lines[i - 1];
            let gap = bounds.1 - prev.3;
            // Wrapped lines reach the right side and hold more than a few
            // words (a column of short menu items is not a paragraph).
            let wrapped = prev.2 >= left + 0.6 * width && prev.2 - prev.0 >= 8.0 * line_h;
            let joined = wrapped
                && gap > -0.5 * line_h
                && gap < 0.9 * line_h
                && !ends_sentence(prev_text)
                && !starts_list_item(text);
            if !joined {
                out.push('\n');
            } else {
                let last = out.chars().last().unwrap_or(' ');
                let first = text.chars().next().unwrap_or(' ');
                if last == '-' && first.is_lowercase() && out.chars().rev().nth(1).is_some_and(char::is_alphabetic) {
                    out.pop(); // "transla-" + "tion"
                } else if !is_cjk(last) && !is_cjk(first) {
                    out.push(' ');
                }
            }
        }
        out.push_str(text);
    }
    out
}

/// Windows OCR, run on Latin text, turns Vietnamese tone marks into ö ä å...
/// (or detects Vietnamese outright when a few marks survive).
fn looks_vietnamese(text: &str) -> bool {
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    let accented = text.chars().filter(|c| c.is_alphabetic() && !c.is_ascii()).count();
    detect_language(text) == Some(Lang::Vi) || (accented >= 2 && accented * 15 >= letters)
}

/// The OCR result for the popup.
#[derive(Clone, Debug, Default)]
pub struct OcrText {
    pub text: String,
    /// e.g. "Windows OCR (ja)", shown in the popup status line.
    pub engine: String,
    /// Shown in the popup when the result is probably poor.
    pub warning: Option<String>,
}

/// Sent while a slow engine runs (to show "please wait").
pub trait Progress {
    fn slow_engine_started(&self);
}

impl<F: Fn()> Progress for F {
    fn slow_engine_started(&self) {
        self()
    }
}

fn prepare_for_windows(image: &Image, max_dim: usize) -> Image {
    let longest = image.width.max(image.height);
    // Small text (most screen text) is read much better at twice the size.
    if longest * 2 + 32 <= max_dim && image.width * image.height <= MAX_UPSCALE_PIXELS {
        image.scaled(2.0).padded(16)
    } else if longest + 32 <= max_dim {
        image.padded(16)
    } else {
        image.scaled((max_dim - 32) as f32 / longest as f32).padded(16)
    }
}

/// Height of a typical text line in `gray` (dark text on a light background,
/// as from `dark_on_light`): the median height of the bands of rows that hold
/// dark pixels. None if there is no such band.
fn typical_line_height(gray: &Image) -> Option<usize> {
    let row_bytes = gray.width * 4;
    let mut bands = Vec::new();
    let mut band = 0;
    for y in 0..gray.height {
        let row = &gray.bgra[y * row_bytes..(y + 1) * row_bytes];
        let dark = row.as_chunks::<4>().0.iter().filter(|p| p[0] < 140).count();
        if dark >= 2 {
            band += 1;
        } else if band > 0 {
            bands.push(band);
            band = 0;
        }
    }
    if band > 0 {
        bands.push(band);
    }
    bands.retain(|&h| h >= 5); // lone accents, underlines, specks
    bands.sort_unstable();
    bands.get(bands.len() / 2).copied()
}

/// Line height (pixels, accents included) Tesseract reads best. Measured on
/// Vietnamese screen text: lines scaled to about 20-45 px read exactly, while
/// 55 px and taller ones pick up stray diacritics (gửi giờ -> gửi gưiờ) and
/// 16 px ones lose some.
const TESSERACT_LINE_HEIGHT: f32 = 34.0;

fn prepare_for_tesseract(image: &Image) -> Image {
    let gray = image.dark_on_light();
    let factor = match typical_line_height(&gray) {
        Some(h) => (TESSERACT_LINE_HEIGHT / h as f32).clamp(1.0, 2.5),
        None => 2.0,
    };
    // Keep the image a sane size for very large selections.
    let longest = image.width.max(image.height) as f32;
    let factor = factor.min((5000.0 / longest).max(1.0));
    gray.scaled(factor).padded(24)
}

fn windows_read(recognizer: &Recognizer, image: &Image, max_dim: usize) -> Result<String, String> {
    let prepared = prepare_for_windows(image, max_dim);
    let started = std::time::Instant::now();
    match recognizer.recognize(&prepared) {
        Ok(lines) => {
            crate::log_info!(
                "Windows OCR ({}): {} lines from {}x{} in {} ms",
                recognizer.tag,
                lines.len(),
                prepared.width,
                prepared.height,
                started.elapsed().as_millis() as u64
            );
            Ok(assemble(&lines))
        }
        Err(hr) => {
            crate::log_warn!("Windows OCR ({}) failed: 0x{:08X}", recognizer.tag, hr as u32);
            Err(format!("OCR của Windows bị lỗi (0x{:08X}).", hr as u32))
        }
    }
}

fn tesseract_read(tesseract: &Tesseract, image: &Image, langs: &str, progress: &dyn Progress) -> Result<String, String> {
    progress.slow_engine_started();
    let started = std::time::Instant::now();
    let lines = tesseract.recognize(&prepare_for_tesseract(image), langs)?;
    crate::log_info!("Tesseract ({langs}): {} lines in {} ms", lines.len(), started.elapsed().as_millis() as u64);
    Ok(assemble(&lines))
}

/// Windows recognizer for Latin-script text: English if installed, else the
/// user's language if it is not Japanese/Chinese/Korean.
fn latin_recognizer(windows: &WindowsOcr) -> Option<Recognizer> {
    ["en-US", "en-GB", "en"].into_iter().find_map(|tag| windows.recognizer(tag)).or_else(|| {
        windows.user_profile_recognizer().filter(|r| !["ja", "zh", "ko"].iter().any(|p| r.tag.starts_with(p)))
    })
}

fn vietnamese_warning(tesseract: Option<&Tesseract>) -> String {
    match tesseract {
        Some(t) => format!(
            "Có vẻ là chữ tiếng Việt nhưng Tesseract ({}) chưa có dữ liệu tiếng Việt (vie.traineddata). \
             Bấm \"Cài Tesseract\" trong Cài đặt để cài bản có sẵn tiếng Việt.",
            t.exe.display()
        ),
        None => "Có vẻ là chữ tiếng Việt: OCR của Windows không đọc được dấu tiếng Việt. \
                 Để đọc đúng, mở Cài đặt và bấm \"Cài Tesseract\" trong mục Dịch chữ trong ảnh."
            .into(),
    }
}

/// Reads the text in `image`. `source` is the configured source language
/// (None = detect). Errors are user-facing (Vietnamese). Blocks: run it on a
/// worker thread.
pub fn recognize(image: &Image, source: Option<Lang>, tesseract_path: &str, progress: &dyn Progress) -> Result<OcrText, String> {
    let _apartment = winrt::Apartment::enter();
    let windows = match WindowsOcr::new() {
        Ok(w) => Some(w),
        Err(hr) => {
            crate::log_warn!("Windows OCR unavailable: 0x{:08X}", hr as u32);
            None
        }
    };
    let max_dim = windows.as_ref().map_or(2600, |w| w.max_image_dimension() as usize);
    let tesseract = tesseract::find(tesseract_path);
    let tesseract_with = |lang: &str| tesseract.as_ref().filter(|t| t.has_language(lang));

    let from_windows = |r: &Recognizer| -> Result<OcrText, String> {
        Ok(OcrText { text: windows_read(r, image, max_dim)?, engine: format!("Windows OCR ({})", r.tag), warning: None })
    };
    let from_tesseract = |t: &Tesseract, langs: &str| -> Result<OcrText, String> {
        Ok(OcrText { text: tesseract_read(t, image, langs, progress)?, engine: format!("Tesseract ({langs})"), warning: None })
    };
    let ja = || windows.as_ref().and_then(|w| w.recognizer("ja"));
    let latin = || windows.as_ref().and_then(latin_recognizer);

    match source {
        Some(Lang::Ja) => match (ja(), tesseract_with("jpn")) {
            (Some(r), _) => from_windows(&r),
            (None, Some(t)) => from_tesseract(t, "jpn"),
            (None, None) => Err(format!(
                "Windows chưa cài OCR tiếng Nhật. Mở PowerShell bằng quyền Administrator và chạy:\n{JA_INSTALL_COMMAND}"
            )),
        },
        Some(Lang::Vi) => match (tesseract_with("vie"), latin()) {
            (Some(t), _) => from_tesseract(t, "vie"),
            (None, Some(r)) => {
                let mut result = from_windows(&r)?;
                result.warning = Some(vietnamese_warning(tesseract.as_ref()));
                Ok(result)
            }
            (None, None) => Err(vietnamese_warning(tesseract.as_ref())),
        },
        Some(Lang::En) => match (latin(), tesseract_with("eng")) {
            (Some(r), _) => from_windows(&r),
            (None, Some(t)) => from_tesseract(t, "eng"),
            (None, None) => Err(no_engine_message()),
        },
        None => {
            let mut japanese = None;
            if let Some(r) = ja() {
                let result = from_windows(&r)?;
                if detect_language(&result.text) == Some(Lang::Ja) {
                    return Ok(result);
                }
                japanese = Some(result);
            }
            if let Some(r) = latin() {
                let mut result = from_windows(&r)?;
                if looks_vietnamese(&result.text) {
                    match tesseract_with("vie") {
                        Some(t) => match from_tesseract(t, "vie") {
                            Ok(vi) if !vi.text.trim().is_empty() => return Ok(vi),
                            Ok(_) => {}
                            Err(e) => result.warning = Some(e),
                        },
                        None => result.warning = Some(vietnamese_warning(tesseract.as_ref())),
                    }
                }
                return Ok(result);
            }
            if let Some(result) = japanese.filter(|r| !r.text.trim().is_empty()) {
                return Ok(result); // no Latin recognizer: better than nothing
            }
            if let Some(t) = &tesseract {
                let langs: Vec<&str> = ["vie", "eng", "jpn"].into_iter().filter(|l| t.has_language(l)).collect();
                if !langs.is_empty() {
                    return from_tesseract(t, &langs.join("+"));
                }
            }
            Err(no_engine_message())
        }
    }
}

fn no_engine_message() -> String {
    format!(
        "Không có engine OCR nào dùng được. Mở PowerShell bằng quyền Administrator và chạy:\n{EN_INSTALL_COMMAND}\n\
         (đổi en-US thành ja-JP để thêm tiếng Nhật), hoặc cài Tesseract."
    )
}

/// Whether a Tesseract with Vietnamese data is available.
pub fn tesseract_reads_vietnamese(tesseract_path: &str) -> bool {
    tesseract::find(tesseract_path).is_some_and(|t| t.languages().contains(&"vie"))
}

/// One-line summary of the available OCR engines, for the Settings window.
/// Blocks briefly: call it off the UI thread.
pub fn describe_engines(tesseract_path: &str) -> String {
    let _apartment = winrt::Apartment::enter();
    let windows = match WindowsOcr::new().and_then(|w| w.languages()) {
        Ok(tags) if !tags.is_empty() => {
            let names: Vec<String> = tags
                .iter()
                .map(|tag| match Lang::from_code(tag.split('-').next().unwrap_or(tag)) {
                    Some(lang) => format!("{} ({tag})", lang.name()),
                    None => tag.clone(),
                })
                .collect();
            format!("OCR của Windows: {}.", names.join(", "))
        }
        Ok(_) => "OCR của Windows: chưa cài ngôn ngữ nào.".to_string(),
        Err(hr) => format!("OCR của Windows: không dùng được (0x{:08X}).", hr as u32),
    };
    let tesseract = match tesseract::find(tesseract_path) {
        Some(t) => {
            let names: Vec<&str> = t
                .languages()
                .iter()
                .map(|code| match *code {
                    "vie" => Lang::Vi.name(),
                    "eng" => Lang::En.name(),
                    "jpn" => Lang::Ja.name(),
                    other => other,
                })
                .collect();
            let langs = if names.is_empty() { "không rõ ngôn ngữ".to_string() } else { names.join(", ") };
            // A long path does not wrap in the Settings label: keep it short.
            let place = if t.exe.parent() == Some(install::install_dir().as_path()) {
                "bản cài bằng nút bên dưới".to_string()
            } else {
                shorten_middle(&t.exe.display().to_string(), 56)
            };
            format!("Tesseract: {langs} ({place}).")
        }
        None => "Tesseract: chưa cài. Chỉ cần nếu muốn đọc chữ tiếng Việt: bấm nút bên dưới.".to_string(),
    };
    format!("{windows}\n{tesseract}")
}

/// `text` cut to at most `max` characters by replacing its middle with "...".
fn shorten_middle(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max {
        return text.to_string();
    }
    let head = (max - 3) / 3;
    let tail = max - 3 - head;
    let mut out: String = chars[..head].iter().collect();
    out.push_str("...");
    out.extend(&chars[chars.len() - tail..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, left: f32, top: f32, right: f32, bottom: f32) -> Word {
        Word { text: text.into(), left, top, right, bottom }
    }

    /// A line of `words` spanning `left..right` at row `top`, 10 px high.
    fn line(text: &str, left: f32, right: f32, top: f32) -> Line {
        let words: Vec<&str> = text.split(' ').collect();
        let step = (right - left) / words.len() as f32;
        Line {
            words: words
                .iter()
                .enumerate()
                .map(|(i, w)| word(w, left + i as f32 * step, top, left + (i + 1) as f32 * step - 2.0, top + 10.0))
                .collect(),
        }
    }

    #[test]
    fn joins_japanese_characters_without_spaces() {
        let chars = ["設", "定", "を", "保", "存", "し", "ま", "し", "た", "。"];
        let words = chars.iter().enumerate().map(|(i, c)| word(c, i as f32 * 10.0, 0.0, i as f32 * 10.0 + 9.0, 10.0));
        assert_eq!(Line { words: words.collect() }.text(), "設定を保存しました。");
        let mixed = Line { words: vec![word("Windows", 0.0, 0.0, 50.0, 10.0), word("の", 52.0, 0.0, 60.0, 10.0), word("設定", 62.0, 0.0, 80.0, 10.0)] };
        assert_eq!(mixed.text(), "Windowsの設定");
        assert_eq!(line("Click the OK button", 0.0, 100.0, 0.0).text(), "Click the OK button");
    }

    #[test]
    fn joins_wrapped_paragraph_lines() {
        let lines = [
            line("The quick brown fox jumps over", 0.0, 200.0, 0.0),
            line("the lazy dog and keeps running", 0.0, 195.0, 13.0),
            line("until the end.", 0.0, 90.0, 26.0),
            line("Next paragraph here.", 0.0, 120.0, 50.0),
        ];
        assert_eq!(
            assemble(&lines),
            "The quick brown fox jumps over the lazy dog and keeps running until the end.\nNext paragraph here."
        );
    }

    #[test]
    fn keeps_short_lines_and_list_items_apart() {
        let menu = [line("Open file", 0.0, 60.0, 0.0), line("Save", 0.0, 30.0, 13.0), line("Close window", 0.0, 80.0, 26.0)];
        assert_eq!(assemble(&menu), "Open file\nSave\nClose window");
        let list = [line("Items to check before the release", 0.0, 200.0, 0.0), line("- update the version", 0.0, 190.0, 13.0)];
        assert_eq!(assemble(&list), "Items to check before the release\n- update the version");
        let sentences = [line("This line ends a sentence.", 0.0, 200.0, 0.0), line("New one", 0.0, 60.0, 13.0)];
        assert_eq!(assemble(&sentences), "This line ends a sentence.\nNew one");
    }

    #[test]
    fn joins_japanese_lines_and_hyphenated_words() {
        let ja = [
            Line { words: vec![word("ファイルが", 0.0, 0.0, 100.0, 10.0)] },
            Line { words: vec![word("見つかりません", 0.0, 13.0, 90.0, 23.0)] },
        ];
        assert_eq!(assemble(&ja), "ファイルが見つかりません");
        let hyphen = [line("an automatic transla-", 0.0, 200.0, 0.0), line("tion tool", 0.0, 60.0, 13.0)];
        assert_eq!(assemble(&hyphen), "an automatic translation tool");
    }

    #[test]
    fn detects_vietnamese_mangled_by_windows_ocr() {
        assert!(looks_vietnamese("Khöng läy dugc vån bån dang böi den, häy lei."));
        assert!(looks_vietnamese("Vui lòng kiểm tra tài liệu"));
        assert!(!looks_vietnamese("The quick brown fox jumps over the lazy dog."));
        assert!(!looks_vietnamese("Please send the résumé to the manager before Friday morning."));
    }

    fn solid(width: usize, height: usize, color: [u8; 4]) -> Image {
        Image::new(width, height, color.repeat(width * height))
    }

    #[test]
    fn resize_keeps_flat_colors_and_interpolates() {
        let img = solid(3, 2, [10, 20, 30, 255]);
        let big = img.scaled(2.0);
        assert_eq!((big.width, big.height), (6, 4));
        assert!(big.bgra.chunks(4).all(|p| p == [10, 20, 30, 255]));

        // Black | white: the middle of the 2x copy is gray.
        let mut two = solid(2, 1, [0, 0, 0, 255]);
        two.bgra[4..8].copy_from_slice(&[255, 255, 255, 255]);
        let wide = two.resized(4, 1);
        let reds: Vec<u8> = wide.bgra.chunks(4).map(|p| p[2]).collect();
        assert_eq!(reds[0], 0);
        assert_eq!(reds[3], 255);
        assert!(reds[1] > 0 && reds[1] < reds[2] && reds[2] < 255, "{reds:?}");
    }

    #[test]
    fn padding_uses_background_color() {
        let mut img = solid(4, 4, [200, 200, 200, 255]);
        img.bgra[(4 + 1) * 4..(4 + 1) * 4 + 4].copy_from_slice(&[0, 0, 0, 255]); // a "text" pixel
        let padded = img.padded(2);
        assert_eq!((padded.width, padded.height), (8, 8));
        assert_eq!(padded.pixel(0, 0), [200, 200, 200, 255]);
        assert_eq!(padded.pixel(3, 3), [0, 0, 0, 255]);
    }

    /// `text` drawn by GDI (ClearType, like real screen text) in a box of
    /// `width` x `height`, wrapped at the box width.
    fn render(text: &str, face: &str, px: i32, width: i32, height: i32, dark: bool) -> Image {
        use crate::win32::*;
        use std::ptr::null_mut;
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = width;
            info.bmiHeader.biHeight = -height;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let old = SelectObject(dc, bitmap);
            let (bg, fg) = if dark { (rgb(30, 30, 30), rgb(230, 230, 230)) } else { (rgb(255, 255, 255), rgb(0, 0, 0)) };
            let brush = CreateSolidBrush(bg);
            let mut rect = RECT { left: 0, top: 0, right: width, bottom: height };
            FillRect(dc, &rect, brush);
            let face = wide(face);
            let font = CreateFontW(-px, 0, 0, 0, FW_NORMAL, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, face.as_ptr());
            let old_font = SelectObject(dc, font);
            SetTextColor(dc, fg);
            SetBkMode(dc, TRANSPARENT);
            rect.left = 4;
            rect.top = 4;
            let w = wide(text);
            DrawTextW(dc, w.as_ptr(), -1, &mut rect, DT_WORDBREAK | DT_NOPREFIX);
            GdiFlush();
            let mut bgra = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize).to_vec();
            for p in bgra.as_chunks_mut::<4>().0 {
                p[3] = 255;
            }
            SelectObject(dc, old_font);
            SelectObject(dc, old);
            DeleteObject(font);
            DeleteObject(brush);
            DeleteObject(bitmap);
            DeleteDC(dc);
            Image::new(width as usize, height as usize, bgra)
        }
    }

    /// Installed Windows OCR languages; empty (test skipped) where Windows
    /// OCR is missing, e.g. some CI images.
    fn windows_languages() -> Vec<String> {
        let _apartment = winrt::Apartment::enter();
        WindowsOcr::new().and_then(|w| w.languages()).unwrap_or_default()
    }

    fn read(image: &Image, source: Option<Lang>) -> OcrText {
        // A path that does not exist: Tesseract is never used by these tests.
        recognize(image, source, r"Z:\no-tesseract\tesseract.exe", &|| {}).expect("OCR failed")
    }

    /// Tesseract named by TUSTRAN_TEST_TESSERACT (exe or folder), if any.
    fn test_tesseract() -> Option<String> {
        std::env::var("TUSTRAN_TEST_TESSERACT").ok().filter(|p| tesseract::find(p).is_some_and(|t| t.has_language("vie")))
    }

    #[test]
    fn tesseract_reads_vietnamese_screen_text() {
        let Some(path) = test_tesseract() else {
            eprintln!("skipped: set TUSTRAN_TEST_TESSERACT to a Tesseract with vie.traineddata");
            return;
        };
        let text = "Không lấy được văn bản đang bôi đen, hãy thử lại sau.";
        let fonts = [12, 15, 18, 22, 28, 36].map(|px| ("Segoe UI", px)).into_iter().chain([("Arial", 15), ("Times New Roman", 18)]);
        for (face, px) in fonts {
            let start = std::time::Instant::now();
            let image = render(text, face, px, px * 26, px * 2, false);
            let result = recognize(&image, None, &path, &|| {}).expect("OCR failed");
            eprintln!("{face} {px}px: {:?} in {:?}", result.text, start.elapsed());
            assert_eq!(result.engine, "Tesseract (vie)");
            assert_eq!(result.warning, None);
            let same = result.text.chars().zip(text.chars()).filter(|(a, b)| a == b).count();
            assert!(same * 10 >= text.chars().count() * 9, "{face}: {:?}", result.text);
        }
    }

    #[test]
    fn windows_ocr_reads_english_screen_text() {
        if !windows_languages().iter().any(|l| l.starts_with("en")) {
            eprintln!("skipped: no English Windows OCR");
            return;
        }
        let text = "The quick brown fox jumps over the lazy dog. Settings saved successfully.";
        let result = read(&render(text, "Segoe UI", 12, 520, 24, false), None);
        assert_eq!(result.text, text);
        assert!(result.engine.starts_with("Windows OCR (en"), "{}", result.engine);
        assert_eq!(result.warning, None);

        // Light text on a dark background, and a forced source language.
        let dark = read(&render("Build succeeded with 3 warnings", "Consolas", 13, 300, 24, true), Some(Lang::En));
        assert_eq!(dark.text, "Build succeeded with 3 warnings");
    }

    #[test]
    fn windows_ocr_joins_a_wrapped_paragraph() {
        if !windows_languages().iter().any(|l| l.starts_with("en")) {
            eprintln!("skipped: no English Windows OCR");
            return;
        }
        let text = "Select the region that holds the text you want to translate, then release the mouse \
                    button and the translation appears next to the cursor.";
        let result = read(&render(text, "Segoe UI", 14, 300, 120, false), None);
        assert!(!result.text.contains('\n'), "{:?}", result.text);
        assert_eq!(result.text, text);
    }

    #[test]
    fn windows_ocr_reads_japanese_screen_text() {
        if !windows_languages().iter().any(|l| l.starts_with("ja")) {
            eprintln!("skipped: no Japanese Windows OCR");
            return;
        }
        let text = "設定を保存しました。ファイルが見つかりません。";
        let result = read(&render(text, "Yu Gothic UI", 13, 400, 26, false), None);
        assert_eq!(result.engine, "Windows OCR (ja)");
        let same = result.text.chars().zip(text.chars()).filter(|(a, b)| a == b).count();
        assert!(same * 10 >= text.chars().count() * 9, "{:?}", result.text);
    }

    #[test]
    fn vietnamese_without_tesseract_gets_a_warning() {
        if !windows_languages().iter().any(|l| l.starts_with("en")) {
            eprintln!("skipped: no English Windows OCR");
            return;
        }
        let text = "Không lấy được văn bản đang bôi đen, hãy thử lại sau.";
        let result = read(&render(text, "Segoe UI", 13, 420, 24, false), None);
        assert!(result.warning.as_deref().is_some_and(|w| w.contains("Tesseract")), "{result:?}");
    }

    #[test]
    fn line_height_is_measured_from_the_text() {
        for px in [12, 22, 36] {
            let image = render("Mọi người vui lòng gửi báo cáo trước 17 giờ.", "Segoe UI", px, px * 26, px * 2, false);
            let h = typical_line_height(&image.dark_on_light()).expect("no text found") as i32;
            assert!(h >= px * 3 / 4 && h <= px * 3 / 2, "{px}px text: line height {h}");
        }
        assert_eq!(typical_line_height(&solid(40, 40, [255, 255, 255, 255])), None);
    }

    #[test]
    fn long_paths_are_shortened_in_the_middle() {
        assert_eq!(shorten_middle(r"C:\Tesseract\tesseract.exe", 56), r"C:\Tesseract\tesseract.exe");
        let long = r"D:\Very\Long\Folder\Name\That\Goes\On\And\On\Tesseract-OCR\tesseract.exe";
        let short = shorten_middle(long, 40);
        assert_eq!(short.chars().count(), 40);
        assert!(short.starts_with(r"D:\Very\Long") && short.ends_with(r"-OCR\tesseract.exe"), "{short}");
    }

    #[test]
    fn dark_backgrounds_are_inverted() {
        let dark = solid(2, 2, [20, 20, 20, 255]).dark_on_light();
        assert!(dark.bgra.chunks(4).all(|p| p[0] > 200 && p[0] == p[1] && p[1] == p[2]));
        let light = solid(2, 2, [240, 240, 240, 255]).dark_on_light();
        assert!(light.bgra.chunks(4).all(|p| p[0] == 240));
    }
}


