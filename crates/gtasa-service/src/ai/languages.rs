//! Curated searchable target languages for One-Click AI localization.

#[derive(Debug, Clone, Copy)]
pub struct LanguageOption {
    pub name: &'static str,
    pub display: &'static str,
    pub gtasa_latin_safe: bool,
    pub note: &'static str,
}

pub const LANGUAGE_CATALOG: &[LanguageOption] = &[
    LanguageOption {
        name: "Indonesian (Bahasa Indonesia)",
        display: "Indonesian (Bahasa Indonesia)",
        gtasa_latin_safe: true,
        note: "ASCII / GTA SA 8-bit safe",
    },
    LanguageOption {
        name: "Javanese (Basa Jawa)",
        display: "Javanese (Basa Jawa)",
        gtasa_latin_safe: true,
        note: "ASCII / Latin-1 safe",
    },
    LanguageOption {
        name: "Sundanese (Basa Sunda)",
        display: "Sundanese (Basa Sunda)",
        gtasa_latin_safe: true,
        note: "ASCII / Latin-1 safe",
    },
    LanguageOption {
        name: "Malay (Bahasa Melayu)",
        display: "Malay (Bahasa Melayu)",
        gtasa_latin_safe: true,
        note: "ASCII / GTA SA 8-bit safe",
    },
    LanguageOption {
        name: "English",
        display: "English (Naturalize / Rewrite)",
        gtasa_latin_safe: true,
        note: "Native ASCII",
    },
    LanguageOption {
        name: "Spanish (Español)",
        display: "Spanish (Español)",
        gtasa_latin_safe: true,
        note: "Accents supported in GTA SA",
    },
    LanguageOption {
        name: "Portuguese (Português BR)",
        display: "Portuguese (Português BR)",
        gtasa_latin_safe: true,
        note: "Latin-1 (normalized accents)",
    },
    LanguageOption {
        name: "French (Français)",
        display: "French (Français)",
        gtasa_latin_safe: true,
        note: "Native GTA SA codepage",
    },
    LanguageOption {
        name: "German (Deutsch)",
        display: "German (Deutsch)",
        gtasa_latin_safe: true,
        note: "Native GTA SA codepage",
    },
    LanguageOption {
        name: "Italian (Italiano)",
        display: "Italian (Italiano)",
        gtasa_latin_safe: true,
        note: "Native GTA SA codepage",
    },
    LanguageOption {
        name: "Dutch (Nederlands)",
        display: "Dutch (Nederlands)",
        gtasa_latin_safe: true,
        note: "ASCII / Latin-1 safe",
    },
    LanguageOption {
        name: "Tagalog (Filipino)",
        display: "Tagalog (Filipino)",
        gtasa_latin_safe: true,
        note: "ASCII safe",
    },
    LanguageOption {
        name: "Turkish (Türkçe - ASCII normalized)",
        display: "Turkish (Türkçe)",
        gtasa_latin_safe: false,
        note: "Some chars auto-normalized to ASCII",
    },
    LanguageOption {
        name: "Polish (Polski - ASCII normalized)",
        display: "Polish (Polski)",
        gtasa_latin_safe: false,
        note: "Diacritics auto-normalized to ASCII",
    },
    LanguageOption {
        name: "Vietnamese (Tiếng Việt - ASCII/No-diacritics)",
        display: "Vietnamese (Tiếng Việt)",
        gtasa_latin_safe: false,
        note: "Requires ASCII mode for GTA SA",
    },
    LanguageOption {
        name: "Japanese (Romaji)",
        display: "Japanese (Romaji)",
        gtasa_latin_safe: true,
        note: "Romaji fits GTA SA 8-bit font",
    },
];

pub fn filter_languages(query: &str) -> Vec<&'static LanguageOption> {
    let needle = query.trim().to_ascii_lowercase();
    LANGUAGE_CATALOG
        .iter()
        .filter(|lang| {
            needle.is_empty()
                || lang.name.to_ascii_lowercase().contains(&needle)
                || lang.display.to_ascii_lowercase().contains(&needle)
                || lang.note.to_ascii_lowercase().contains(&needle)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_search_filters_by_name_and_region() {
        assert!(!filter_languages("indo").is_empty());
        assert!(filter_languages("jawa").iter().any(|l| l.name.contains("Javanese")));
        assert_eq!(filter_languages("").len(), LANGUAGE_CATALOG.len());
    }
}
