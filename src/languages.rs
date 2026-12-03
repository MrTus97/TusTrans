//! Supported languages and the rule for picking a target language.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    En,
    Ja,
    Vi,
}

impl Lang {
    /// Order used by every language dropdown.
    pub const ALL: [Lang; 3] = [Lang::En, Lang::Ja, Lang::Vi];

    /// Code used by Google (and most APIs) and in config.json.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ja => "ja",
            Lang::Vi => "vi",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "Tiếng Anh",
            Lang::Ja => "Tiếng Nhật",
            Lang::Vi => "Tiếng Việt",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code() == code)
    }

    pub fn index(self) -> usize {
        Lang::ALL.iter().position(|&l| l == self).unwrap_or(0)
    }

    pub fn from_index(index: usize) -> Option<Lang> {
        Lang::ALL.get(index).copied()
    }
}

/// Target language for `source`: `preferred` unless it equals the source,
/// then `fallback`, then any other language — never the source itself.
pub fn pick_target(source: Lang, preferred: Lang, fallback: Lang) -> Lang {
    if preferred != source {
        preferred
    } else if fallback != source {
        fallback
    } else {
        Lang::ALL.into_iter().find(|&l| l != source).unwrap_or(Lang::En)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pick_target_never_returns_source() {
        assert_eq!(pick_target(Lang::Ja, Lang::Vi, Lang::En), Lang::Vi);
        assert_eq!(pick_target(Lang::Vi, Lang::Vi, Lang::Ja), Lang::Ja);
        assert_ne!(pick_target(Lang::Vi, Lang::Vi, Lang::Vi), Lang::Vi);
    }

    #[test]
    fn codes_round_trip() {
        for lang in Lang::ALL {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
            assert_eq!(Lang::from_index(lang.index()), Some(lang));
        }
        assert_eq!(Lang::from_code("fr"), None);
    }
}
