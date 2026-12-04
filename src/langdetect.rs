//! Tells English, Japanese and Vietnamese apart by the characters used.
//!
//! No model needed: Japanese uses kana/kanji, Vietnamese uses letters such as
//! đ, ơ, ư and stacked tone marks that English never has.

use crate::languages::Lang;

/// Letters only Vietnamese uses (among en/ja/vi), besides the Latin Extended
/// Additional block U+1EA0..U+1EF9 (ạ ả ấ ầ ... ỹ), checked separately.
const VI_STRONG: &[char] = &['đ', 'Đ', 'ă', 'Ă', 'ơ', 'Ơ', 'ư', 'Ư'];
/// Accented letters Vietnamese shares with French/Spanish loanwords.
const VI_WEAK: &str = "àáâãèéêìíòóôõùúýÀÁÂÃÈÉÊÌÍÒÓÔÕÙÚÝ";

pub fn is_japanese(c: char) -> bool {
    matches!(c as u32,
        0x3040..=0x30FF     // hiragana, katakana
        | 0x31F0..=0x31FF   // katakana phonetic extensions
        | 0xFF66..=0xFF9F   // half-width katakana
        | 0x3400..=0x4DBF   // CJK extension A
        | 0x4E00..=0x9FFF   // CJK unified ideographs
        | 0xF900..=0xFAFF)  // CJK compatibility ideographs
}

/// "ja", "vi" or "en"; None when the text has no letters.
pub fn detect_language(text: &str) -> Option<Lang> {
    let (mut ja, mut latin, mut strong, mut weak) = (0usize, 0usize, 0usize, 0usize);
    for ch in text.chars() {
        let cp = ch as u32;
        if is_japanese(ch) {
            ja += 1;
        } else if matches!(cp, 0x0309 | 0x0323 | 0x031B) {
            // Combining hook above / dot below / horn: decomposed (NFD) Vietnamese.
            strong += 1;
        } else if matches!(cp, 0x0300..=0x0303 | 0x0306) {
            weak += 1; // combining grave, acute, circumflex, tilde, breve
        } else if ch.is_alphabetic() {
            latin += 1;
            if VI_STRONG.contains(&ch) || (0x1EA0..=0x1EF9).contains(&cp) {
                strong += 1;
            } else if VI_WEAK.contains(ch) {
                weak += 1;
            }
        }
    }

    // One kanji/kana carries roughly as much as a short Latin word part, so
    // weight it x3: "設計書を確認" is Japanese, "Please check 設計書" is English.
    if ja > 0 && ja * 3 >= latin {
        Some(Lang::Ja)
    } else if strong > 0 {
        Some(Lang::Vi)
    } else if weak > 0 && weak * 12 >= latin {
        Some(Lang::Vi) // about 8% accented letters
    } else if latin > 0 || ja > 0 {
        Some(Lang::En)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_languages() {
        let cases = [
            ("詳細設計書を確認してください", Lang::Ja),
            ("カタカナ", Lang::Ja),
            ("ﾃｽﾄ", Lang::Ja),
            ("設計書のreviewをお願いします", Lang::Ja),
            ("Please check 設計書 before Friday", Lang::En),
            ("Vui lòng kiểm tra tài liệu", Lang::Vi),
            ("Đi", Lang::Vi),
            ("ngày mai", Lang::Vi),
            // "Tiếng Việt" decomposed (NFD)
            ("Tie\u{302}\u{301}ng Vie\u{323}\u{302}t", Lang::Vi),
            ("Please review the document", Lang::En),
            ("The résumé is attached to this email for your review", Lang::En),
        ];
        for (text, expected) in cases {
            assert_eq!(detect_language(text), Some(expected), "{text}");
        }
    }

    #[test]
    fn no_letters_means_unknown() {
        for text in ["", "12345 !!", "   \n"] {
            assert_eq!(detect_language(text), None, "{text:?}");
        }
    }
}
