//! Names for language codes, so a stream's `en` or `pt-BR` reads as
//! `English` or `Brazilian Portuguese`.

mod data;

/// The name of a language code as yt-dlp gives it: `en` → `English`,
/// `pt-AO` → `Portuguese (Angola)`, `zh-Hant-TW` → `Traditional Chinese
/// (Taiwan)`, `sr-Cyrl` → `Serbian (Cyrillic)`. A descriptive track, which
/// yt-dlp marks with `.desc`, says so: `en.desc` → `English (descriptive)`.
/// A code nobody has a name for is given as it came, so nothing is hidden:
/// `qtx` → `qtx`, `en-QQ` → `English (QQ)`.
pub fn name(code: &str) -> String {
    let code = code.trim().replace('_', "-");
    let (code, descriptive) = match code.strip_suffix(".desc") {
        Some(code) => (code.to_string(), true),
        None => (code, false),
    };
    let tags: Vec<&str> = code.split('-').filter(|tag| !tag.is_empty()).collect();
    let Some((first, rest)) = tags.split_first() else {
        return String::new();
    };
    // The longest start of the code with a name of its own stands for it
    // (`zh-Hans-CN` is Simplified Chinese in China).
    let mut own = None;
    for len in (2..=tags.len()).rev() {
        let start = tags[..len].join("-");
        if let Some((_, found)) = data::COMBINATIONS
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(&start))
        {
            own = Some((found.to_string(), &tags[len..]));
            break;
        }
    }
    let (mut name, rest) = match own {
        Some(own) => own,
        None => {
            let key = first.to_ascii_lowercase();
            let Some(base) = find(data::LANGUAGES, &key) else {
                return code;
            };
            (base.to_string(), rest)
        }
    };
    // From a one-letter tag on (`u-ca-gregory`, `x-…`) the code only says how
    // it is written, not what the language is.
    let end = rest
        .iter()
        .position(|tag| tag.len() == 1 && tag.is_ascii())
        .unwrap_or(rest.len());
    let mut parts: Vec<String> = rest[..end]
        .iter()
        .filter_map(|tag| qualifier(tag, &name))
        .collect();
    if descriptive {
        parts.push("descriptive".into());
    }
    if !parts.is_empty() {
        name = format!("{name} ({})", parts.join(", "));
    }
    name
}

fn find<'a>(table: &[(&'a str, &'a str)], code: &str) -> Option<&'a str> {
    table
        .binary_search_by(|(key, _)| (*key).cmp(code))
        .ok()
        .map(|index| table[index].1)
}

/// What one tag after the language stands for: a script, a territory or
/// another language. What has no name stays as it is.
fn qualifier(tag: &str, base: &str) -> Option<String> {
    if !tag.is_ascii() {
        return Some(tag.to_string());
    }
    let letters = tag.bytes().all(|b| b.is_ascii_alphabetic());
    let digits = tag.bytes().all(|b| b.is_ascii_digit());
    if tag.len() == 4 && letters {
        // `hans`, `HANT` → `Hans`
        let mut key = tag.to_ascii_lowercase();
        key[..1].make_ascii_uppercase();
        // `Mongolian` alone says nothing of a script: `Mongolian script` does.
        let script = find(data::SCRIPTS, &key).unwrap_or(tag);
        return Some(
            if script
                .to_ascii_lowercase()
                .starts_with(&base.to_ascii_lowercase())
            {
                format!("{script} script")
            } else {
                script.to_string()
            },
        );
    }
    if tag.len() == 3 && digits {
        return Some(find(data::TERRITORIES, tag).unwrap_or(tag).to_string());
    }
    if tag.len() == 2 && letters {
        return Some(
            find(data::TERRITORIES, &tag.to_ascii_uppercase())
                .unwrap_or(tag)
                .to_string(),
        );
    }
    if tag.len() == 3 && letters {
        return Some(
            find(data::LANGUAGES, &tag.to_ascii_lowercase())
                .unwrap_or(tag)
                .to_string(),
        );
    }
    // A variant (`1996`, `fonupa`) or what else may come.
    Some(tag.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_reads_as_its_name() {
        assert_eq!(name("en"), "English");
        assert_eq!(name("ru"), "Russian");
        assert_eq!(name(" en "), "English");
        assert_eq!(name("YUE"), "Cantonese");
        assert_eq!(
            name("rus"),
            "Russian",
            "the three-letter spelling of a two-letter code"
        );
        assert_eq!(name("srp"), "Serbian");
        assert_eq!(name("iw"), "Hebrew", "a spelling older sites use");
        assert_eq!(name("zxx"), "No linguistic content");
        assert_eq!(name("und"), "Unknown language");
    }

    #[test]
    fn a_region_or_script_is_said_in_brackets() {
        assert_eq!(name("pt-AO"), "Portuguese (Angola)");
        assert_eq!(name("pt_BR"), "Brazilian Portuguese");
        assert_eq!(name("en-gb"), "British English");
        assert_eq!(name("zh-Hans"), "Simplified Chinese");
        assert_eq!(name("zh-hant-tw"), "Traditional Chinese (Taiwan)");
        assert_eq!(name("zh-Hans-CN"), "Simplified Chinese (China)");
        assert_eq!(name("es-419"), "Latin American Spanish");
        assert_eq!(name("en-IN"), "English (India)");
        assert_eq!(name("sr-Cyrl"), "Serbian (Cyrillic)");
        assert_eq!(name("sr-Latn-RS"), "Serbian (Latin, Serbia)");
        assert_eq!(name("uz-Latn-UZ"), "Uzbek (Latin, Uzbekistan)");
        assert_eq!(name("mn-Mong"), "Mongolian (Mongolian script)");
        assert_eq!(
            name("yue-Hant-HK"),
            "Cantonese (Traditional, Hong Kong SAR China)"
        );
        assert_eq!(name("en.desc"), "English (descriptive)");
        assert_eq!(name("en-US.desc"), "American English (descriptive)");
    }

    #[test]
    fn what_has_no_name_is_not_hidden() {
        assert_eq!(name("qtx"), "qtx");
        assert_eq!(
            name("xx-Latn"),
            "xx-Latn",
            "an unknown language leaves the code as it is"
        );
        assert_eq!(name("en-QQ"), "English (QQ)");
        assert_eq!(name("en-1996"), "English (1996)");
        assert_eq!(
            name("en-x-foo"),
            "English",
            "a private-use part says nothing of the language"
        );
        assert_eq!(
            name("en-u-ca-gregory"),
            "English",
            "and neither does an extension"
        );
        assert_eq!(name("en--US"), "American English");
        assert_eq!(name(""), "");
        assert_eq!(name("  "), "");
        assert_eq!(name("-"), "");
        assert_eq!(name(".desc"), "");
    }

    #[test]
    fn the_tables_stay_sorted() {
        for table in [
            data::LANGUAGES,
            data::COMBINATIONS,
            data::TERRITORIES,
            data::SCRIPTS,
        ] {
            for pair in table.windows(2) {
                assert!(pair[0].0 < pair[1].0, "{} after {}", pair[1].0, pair[0].0);
            }
            assert!(table
                .iter()
                .all(|(code, name)| !code.is_empty() && !name.is_empty()));
        }
    }
}
