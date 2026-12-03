//! Google Translate through the unofficial endpoint used by Google's own web
//! clients (translate.googleapis.com, client=gtx). Free, no API key, but
//! undocumented: Google may rate-limit it (HTTP 429) or change it at any time.

use serde_json::Value;

use super::Engine;
use crate::http;

pub const ID: &str = "google_free";
pub const NAME: &str = "Google Translate";
pub const DESCRIPTION: &str = "Dùng endpoint không chính thức của Google: miễn phí, không cần API key. \
     Google có thể tạm chặn nếu gọi quá nhiều, hoặc đổi endpoint bất cứ lúc nào.";

const HOST: &str = "translate.googleapis.com";
const PATH: &str = "/translate_a/single";
const FORM_HEADER: &str = "Content-Type: application/x-www-form-urlencoded;charset=UTF-8\r\n";
/// Characters per request, the same limit as Google's own web page. The popup
/// stops at 5,000 characters too, so it always needs a single request.
pub const MAX_CHUNK_CHARS: usize = 5000;
const SENTENCE_ENDS: &[char] = &['。', '．', '.', '!', '?', '！', '？'];

pub struct GoogleFree {
    timeout_secs: u32,
}

impl GoogleFree {
    pub fn new(timeout_secs: u32) -> GoogleFree {
        GoogleFree { timeout_secs }
    }

    fn request(&self, text: &str, source: &str, target: &str) -> Result<(String, Option<String>), String> {
        let path = format!("{PATH}?client=gtx&sl={source}&tl={target}&dt=t&ie=UTF-8&oe=UTF-8");
        // The text goes in the POST body rather than the URL: a request holds
        // far more of it, and it stays out of URLs, which proxies tend to log.
        let form = format!("q={}", percent_encode(text));
        let (status, body) = http::post(HOST, &path, FORM_HEADER, form.as_bytes(), self.timeout_secs * 1000).map_err(|e| {
            if e.is_timeout() {
                format!("Google không phản hồi sau {} giây.", self.timeout_secs)
            } else {
                crate::log_warn!("Google connection error {}", e.code);
                "Không kết nối được tới Google. Kiểm tra mạng hoặc proxy.".to_string()
            }
        })?;
        match status {
            200 => {}
            429 => {
                return Err("Google đang tạm giới hạn vì gọi quá nhiều (HTTP 429). Đợi vài phút rồi thử lại.".into())
            }
            other => return Err(format!("Google trả lỗi HTTP {other}.")),
        }
        let data: Value = serde_json::from_slice(&body)
            .map_err(|_| "Không đọc được phản hồi của Google (có thể endpoint đã thay đổi).".to_string())?;
        parse_response(&data)
    }
}

impl Engine for GoogleFree {
    fn id(&self) -> &'static str {
        ID
    }

    fn name(&self) -> &'static str {
        NAME
    }

    fn translate(&self, text: &str, source: &str, target: &str) -> Result<String, String> {
        let mut out = String::new();
        for chunk in split_chunks(text, MAX_CHUNK_CHARS) {
            let (lead, core, trail) = split_edges(&chunk);
            if core.is_empty() {
                out.push_str(&chunk);
                continue;
            }
            let (translated, _detected) = self.request(core, source, target)?;
            out.push_str(lead);
            out.push_str(&translated);
            out.push_str(trail);
        }
        Ok(out)
    }
}

/// (translation, detected source) from the endpoint's nested JSON:
/// [[["<translated>", "<original>", ...], ...], null, "<src lang>", ...]
pub fn parse_response(data: &Value) -> Result<(String, Option<String>), String> {
    let segments = data
        .get(0)
        .and_then(Value::as_array)
        .ok_or_else(|| "Phản hồi của Google không đúng định dạng (có thể endpoint đã thay đổi).".to_string())?;
    let text: String = segments
        .iter()
        .filter_map(|seg| seg.get(0).and_then(Value::as_str))
        .collect();
    let detected = data.get(2).and_then(Value::as_str).map(str::to_string);
    Ok((text, detected))
}

fn is_unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~')
}

pub fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for &b in text.as_bytes() {
        if is_unreserved(b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn char_len(text: &str) -> usize {
    text.chars().count()
}

/// Splits text into pieces of at most `limit` characters: between lines
/// first, then between sentences, and only as a last resort inside a sentence.
/// Joining the pieces gives back the input.
pub fn split_chunks(text: &str, limit: usize) -> Vec<String> {
    let limit = limit.max(1);
    let mut pieces: Vec<&str> = Vec::new();
    for line in text.split_inclusive('\n') {
        if char_len(line) <= limit {
            pieces.push(line);
        } else {
            pieces.extend(split_long_line(line, limit));
        }
    }
    let mut chunks = Vec::new();
    let mut current = String::new();
    let mut current_len = 0;
    for piece in pieces {
        let size = char_len(piece);
        if !current.is_empty() && current_len + size > limit {
            chunks.push(std::mem::take(&mut current));
            current_len = 0;
        }
        current.push_str(piece);
        current_len += size;
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

fn split_long_line(line: &str, limit: usize) -> Vec<&str> {
    let mut out = Vec::new();
    for mut sentence in line.split_inclusive(SENTENCE_ENDS) {
        while let Some((cut, _)) = sentence.char_indices().nth(limit) {
            out.push(&sentence[..cut]);
            sentence = &sentence[cut..];
        }
        if !sentence.is_empty() {
            out.push(sentence);
        }
    }
    out
}

/// (leading whitespace, core, trailing whitespace): Google drops the edges.
fn split_edges(chunk: &str) -> (&str, &str, &str) {
    let core = chunk.trim();
    if core.is_empty() {
        return ("", "", "");
    }
    let start = chunk.len() - chunk.trim_start().len();
    let end = start + core.len();
    (&chunk[..start], core, &chunk[end..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_response() {
        let data = json!([[["Xin chào. ", "こんにちは。", null, null, 10], ["Tạm biệt", "さようなら", null, null, 10]],
                          null, "ja", null, null, null, 1.0]);
        assert_eq!(parse_response(&data).unwrap(), ("Xin chào. Tạm biệt".to_string(), Some("ja".to_string())));
    }

    #[test]
    fn rejects_bad_shapes() {
        for data in [json!(null), json!([]), json!({"a": 1}), json!([null])] {
            assert!(parse_response(&data).is_err(), "{data}");
        }
    }

    #[test]
    fn chunks_round_trip_and_fit() {
        let text = format!("{}\n", "これはテストの文です。".repeat(120)).repeat(3) + "short line\n" + &"x".repeat(9000);
        let chunks = split_chunks(&text, 2000);
        assert_eq!(chunks.concat(), text);
        assert!(chunks.iter().all(|c| char_len(c) <= 2000));
        assert_eq!(chunks.len(), 8);
    }

    #[test]
    fn popup_sized_text_is_one_chunk() {
        assert_eq!(split_chunks("こんにちは\n世界", MAX_CHUNK_CHARS), vec!["こんにちは\n世界".to_string()]);
        let longest = "これはテストの文です。".repeat(MAX_CHUNK_CHARS / 11) + "あ";
        assert!(char_len(&longest) <= MAX_CHUNK_CHARS);
        assert_eq!(split_chunks(&longest, MAX_CHUNK_CHARS).len(), 1);
    }

    #[test]
    fn edges_are_kept() {
        assert_eq!(split_edges("  abc \n"), ("  ", "abc", " \n"));
        assert_eq!(split_edges(" \n "), ("", "", ""));
    }

    #[test]
    fn encodes_like_a_url() {
        assert_eq!(percent_encode("a b&é=+"), "a%20b%26%C3%A9%3D%2B");
    }

    /// By hand: cargo test --release live_google -- --ignored --nocapture
    #[test]
    #[ignore = "calls Google over the network"]
    fn live_google() {
        let engine = GoogleFree::new(10);
        for i in 1..=4 {
            let started = std::time::Instant::now();
            let out = engine.translate(&format!("これは{i}回目のテストです。"), "ja", "vi").unwrap();
            eprintln!("short #{i}: {} ms  {out:?}", started.elapsed().as_millis());
            assert!(!out.is_empty());
        }
        let long = "これはテストの文です。\n".repeat(400);
        let started = std::time::Instant::now();
        let out = engine.translate(&long, "ja", "vi").unwrap();
        eprintln!("long: {} chars -> {} chars in {} ms", char_len(&long), char_len(&out), started.elapsed().as_millis());
        assert!(char_len(&out) > 2000);
    }
}
