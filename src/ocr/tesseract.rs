//! Optional Tesseract OCR (https://github.com/tesseract-ocr/tesseract), used
//! for Vietnamese, which Windows OCR cannot read. Not bundled: TusTran runs
//! tesseract.exe if the user installed it, or the add-on from `install`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use super::{Image, Line, Word};
use crate::win32::run_hidden;

const TIMEOUT: Duration = Duration::from_secs(30);
/// Language data TusTran can use (Tesseract codes), plus "osd" that every install has.
const KNOWN_DATA: [&str; 4] = ["eng", "jpn", "vie", "osd"];

pub struct Tesseract {
    pub exe: PathBuf,
    /// Folder with the *.traineddata files, if found.
    tessdata: Option<PathBuf>,
}

/// Where installers put tesseract.exe, most specific first.
fn candidates(configured: &str) -> Vec<PathBuf> {
    let mut list = Vec::new();
    let configured = configured.trim().trim_matches('"');
    if !configured.is_empty() {
        let path = PathBuf::from(configured);
        list.push(path.join("tesseract.exe")); // a folder was given
        list.push(path);
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        // A copy next to TusTran.exe travels with the portable folder.
        list.push(dir.join("tesseract").join("tesseract.exe"));
        list.push(dir.join("Tesseract-OCR").join("tesseract.exe"));
    }
    // The add-on installed from Settings, when not in portable mode.
    list.extend(super::install::local_install_dir().map(|dir| dir.join("tesseract.exe")));
    let env_dir = |var: &str, rest: &[&str]| {
        std::env::var_os(var).map(|base| rest.iter().fold(PathBuf::from(base), |p, part| p.join(part)))
    };
    list.extend(
        [
            env_dir("ProgramFiles", &["Tesseract-OCR", "tesseract.exe"]),
            env_dir("ProgramFiles(x86)", &["Tesseract-OCR", "tesseract.exe"]),
            env_dir("LOCALAPPDATA", &["Programs", "Tesseract-OCR", "tesseract.exe"]),
            env_dir("LOCALAPPDATA", &["Tesseract-OCR", "tesseract.exe"]),
            env_dir("USERPROFILE", &["scoop", "apps", "tesseract", "current", "tesseract.exe"]),
        ]
        .into_iter()
        .flatten(),
    );
    if let Some(path) = std::env::var_os("PATH") {
        list.extend(std::env::split_paths(&path).map(|dir| dir.join("tesseract.exe")));
    }
    list
}

fn find_tessdata(exe: &Path) -> Option<PathBuf> {
    let has_data = |dir: &Path| KNOWN_DATA.iter().any(|code| dir.join(format!("{code}.traineddata")).is_file());
    let mut dirs = Vec::new();
    if let Some(prefix) = std::env::var_os("TESSDATA_PREFIX") {
        let prefix = PathBuf::from(prefix);
        dirs.push(prefix.join("tessdata"));
        dirs.push(prefix);
    }
    if let Some(dir) = exe.parent() {
        dirs.push(dir.join("tessdata"));
    }
    dirs.into_iter().find(|d| has_data(d))
}

/// The Tesseract to use: `configured` (exe or its folder; "" = search the
/// usual install folders and PATH).
pub fn find(configured: &str) -> Option<Tesseract> {
    let exe = candidates(configured).into_iter().find(|p| p.is_file())?;
    let tessdata = find_tessdata(&exe);
    Some(Tesseract { exe, tessdata })
}

/// `path` quoted for a command line (Windows paths cannot contain quotes; a
/// trailing backslash would escape the closing quote).
pub(super) fn quote(path: &Path) -> String {
    format!("\"{}\"", path.display().to_string().trim_end_matches('\\'))
}

impl Tesseract {
    /// Installed languages among those TusTran uses ("eng", "jpn", "vie").
    pub fn languages(&self) -> Vec<&'static str> {
        KNOWN_DATA[..3].iter().copied().filter(|code| self.tessdata.is_some() && self.has_language(code)).collect()
    }

    pub fn has_language(&self, code: &str) -> bool {
        match &self.tessdata {
            Some(dir) => dir.join(format!("{code}.traineddata")).is_file(),
            None => true, // data folder unknown: let tesseract.exe find it
        }
    }

    /// Lines of text in `image`. `langs` is e.g. "vie" or "eng+jpn".
    /// Errors are user-facing (Vietnamese).
    pub fn recognize(&self, image: &Image, langs: &str) -> Result<Vec<Line>, String> {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let input = std::env::temp_dir().join(format!(
            "tustran-ocr-{}-{}.bmp",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(&input, to_bmp(image)).map_err(|e| format!("Không ghi được ảnh tạm cho Tesseract: {e}"))?;
        let result = self.run(&input, langs);
        let _ = std::fs::remove_file(&input);
        result.map(|tsv| parse_tsv(&tsv))
    }

    fn command_line(&self, input: &Path, langs: &str) -> String {
        let mut command = format!("{} {} stdout -l {langs} --psm 6 --dpi 300", quote(&self.exe), quote(input));
        if let Some(dir) = &self.tessdata {
            command += &format!(" --tessdata-dir {}", quote(dir));
        }
        command + " tsv"
    }

    fn run(&self, input: &Path, langs: &str) -> Result<String, String> {
        let output = run_hidden(&self.command_line(input, langs), TIMEOUT)
            .map_err(|e| format!("Tesseract ({}): {e}", self.exe.display()))?;
        if output.exit_code != 0 {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let detail = stderr.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
            crate::log_warn!("Tesseract exited with {}: {detail}", output.exit_code);
            return Err(format!("Tesseract báo lỗi: {detail}"));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

/// Words from Tesseract's TSV output, grouped into lines (block, paragraph, line).
fn parse_tsv(tsv: &str) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut current_key: Option<(String, String, String)> = None;
    for row in tsv.lines() {
        // level page block par line word left top width height conf text
        let cols: Vec<&str> = row.split('\t').collect();
        if cols.len() < 12 || cols[0] != "5" {
            continue; // header, or a page/block/line row
        }
        let num = |i: usize| cols[i].trim().parse::<f32>().unwrap_or(0.0);
        if num(10) < 0.0 {
            continue;
        }
        let text = cols[11..].join("\t").trim().to_string();
        if text.is_empty() {
            continue;
        }
        let (left, top) = (num(6), num(7));
        let word = Word { text, left, top, right: left + num(8), bottom: top + num(9) };
        let key = (cols[2].to_string(), cols[3].to_string(), cols[4].to_string());
        match lines.last_mut() {
            Some(line) if current_key.as_ref() == Some(&key) => line.words.push(word),
            _ => {
                lines.push(Line { words: vec![word] });
                current_key = Some(key);
            }
        }
    }
    lines
}

/// 24-bit BMP file of `image` (300 DPI, which Tesseract expects for its sizes).
fn to_bmp(image: &Image) -> Vec<u8> {
    let (w, h) = (image.width, image.height);
    let row = (w * 3 + 3) & !3;
    let data = row * h;
    let mut out = Vec::with_capacity(54 + data);
    let u32le = |out: &mut Vec<u8>, v: u32| out.extend_from_slice(&v.to_le_bytes());
    out.extend_from_slice(b"BM");
    u32le(&mut out, (54 + data) as u32);
    u32le(&mut out, 0);
    u32le(&mut out, 54);
    u32le(&mut out, 40); // BITMAPINFOHEADER
    u32le(&mut out, w as u32);
    u32le(&mut out, h as u32); // positive: rows bottom to top
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    u32le(&mut out, 0); // BI_RGB
    u32le(&mut out, data as u32);
    u32le(&mut out, 11_811); // 300 DPI in pixels per meter
    u32le(&mut out, 11_811);
    u32le(&mut out, 0);
    u32le(&mut out, 0);
    for y in (0..h).rev() {
        let start = out.len();
        for p in image.bgra[y * w * 4..(y + 1) * w * 4].as_chunks::<4>().0 {
            out.extend_from_slice(&p[..3]);
        }
        out.resize(start + row, 0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tsv_into_lines() {
        let tsv = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n\
                   1\t1\t0\t0\t0\t0\t0\t0\t300\t100\t-1\t\n\
                   4\t1\t1\t1\t1\t0\t10\t10\t200\t20\t-1\t\n\
                   5\t1\t1\t1\t1\t1\t10\t10\t60\t20\t95.5\tXin\n\
                   5\t1\t1\t1\t1\t2\t75\t10\t60\t20\t91.0\tchào\n\
                   5\t1\t1\t1\t2\t1\t10\t40\t80\t20\t90.0\tthế\n\
                   5\t1\t1\t1\t2\t2\t95\t40\t80\t20\t89.0\t \n\
                   5\t1\t1\t1\t2\t3\t180\t40\t80\t20\t88.0\tgiới\n";
        let lines = parse_tsv(tsv);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text(), "Xin chào");
        assert_eq!(lines[1].text(), "thế giới");
        assert_eq!((lines[1].words[0].left, lines[1].words[0].bottom), (10.0, 60.0));
    }

    #[test]
    fn writes_padded_bottom_up_bmp() {
        // 2x2: top row blue, red; bottom row green, white.
        let bgra = [[255, 0, 0, 255], [0, 0, 255, 255], [0, 255, 0, 255], [255, 255, 255, 255]].concat();
        let bmp = to_bmp(&Image::new(2, 2, bgra));
        assert_eq!(&bmp[..2], b"BM");
        assert_eq!(bmp.len(), 54 + 2 * 8); // 6 bytes of pixels + 2 of padding per row
        assert_eq!(u32::from_le_bytes(bmp[2..6].try_into().unwrap()) as usize, bmp.len());
        assert_eq!(&bmp[54..60], &[0, 255, 0, 255, 255, 255]); // bottom row first
        assert_eq!(&bmp[62..68], &[255, 0, 0, 0, 0, 255]);
    }

    #[test]
    fn command_line_quotes_paths() {
        let t = Tesseract { exe: r"C:\Program Files\Tesseract-OCR\tesseract.exe".into(), tessdata: Some(r"D:\data\".into()) };
        assert_eq!(
            t.command_line(Path::new(r"C:\Temp\in.bmp"), "vie"),
            r#""C:\Program Files\Tesseract-OCR\tesseract.exe" "C:\Temp\in.bmp" stdout -l vie --psm 6 --dpi 300 --tessdata-dir "D:\data" tsv"#
        );
    }

    #[test]
    fn configured_folder_or_exe_comes_first() {
        let list = candidates(r#""C:\Tools\Tesseract-OCR""#);
        assert_eq!(list[0], PathBuf::from(r"C:\Tools\Tesseract-OCR\tesseract.exe"));
        assert_eq!(list[1], PathBuf::from(r"C:\Tools\Tesseract-OCR"));
    }
}
