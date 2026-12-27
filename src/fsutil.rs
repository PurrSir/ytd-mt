//! Small filesystem helpers: atomic writes and filename cleanup.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context, Result};

static FILES: Mutex<()> = Mutex::new(());

fn tmp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    path.with_file_name(name)
}

/// Write `<path>.<pid>.tmp`, sync it, then rename it over `path`, so a crash
/// never leaves a torn settings or jobs file. `std::fs::rename` replaces an
/// existing file on every platform we ship.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let _guard = FILES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    let tmp = tmp_path(path);
    {
        let mut file = std::fs::File::create(&tmp)
            .with_context(|| format!("failed to write {}", tmp.display()))?;
        file.write_all(bytes)
            .and_then(|()| file.sync_all())
            .with_context(|| format!("failed to write {}", tmp.display()))?;
    }
    std::fs::rename(&tmp, path).with_context(|| format!("failed to replace {}", path.display()))
}

/// How many bytes of a file name the title may take. Linux and macOS take 255
/// per name, and the date, the stream and yt-dlp's `.part` and `-Frag12`
/// additions to it take about 60 more.
const TITLE_MAX_BYTES: usize = 190;

/// The default-name rule, from the Node CLI: every character that is not a
/// letter or a digit becomes `-`. The Node CLI counted ASCII only, so a
/// Russian title came out as `--------------60-------`; any script counts
/// here, and a title too long for a name is cut at the end of a letter.
pub fn title_slug(title: &str) -> String {
    let mut slug = String::new();
    let mut cut = false;
    for ch in title.chars() {
        if slug.len() + ch.len_utf8() > TITLE_MAX_BYTES {
            cut = true;
            break;
        }
        slug.push(if ch.is_alphanumeric() { ch } else { '-' });
    }
    // No dash is left hanging where the title was cut.
    if cut {
        slug.truncate(slug.trim_end_matches('-').len());
    }
    if slug.is_empty() {
        "video".to_string()
    } else {
        slug
    }
}

/// Make a user-typed file name safe on every OS: no path separators, no
/// reserved characters, no trailing dots or spaces (Windows), never empty.
pub fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|ch| match ch {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '-',
            ch if ch.is_control() => '-',
            ch => ch,
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']);
    let trimmed = trimmed.trim_start_matches('.');
    if trimmed.is_empty() {
        "video".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_matches_node_cli_rule() {
        assert_eq!(title_slug("Me at the zoo"), "Me-at-the-zoo");
        assert_eq!(title_slug("A/B: c!"), "A-B--c-");
        assert_eq!(title_slug(""), "video");
    }

    #[test]
    fn slug_keeps_the_letters_of_every_script() {
        assert_eq!(
            title_slug("Как заваривать чай — 60 секунд"),
            "Как-заваривать-чай---60-секунд"
        );
        assert_eq!(title_slug("Обзор №5: что нового?"), "Обзор--5--что-нового-");
        assert_eq!(title_slug("日本語 123"), "日本語-123");
        // Not a letter, whatever else it is.
        assert_eq!(title_slug("👋"), "-");
    }

    #[test]
    fn slug_is_cut_to_what_a_name_can_hold() {
        // A hundred such letters are 300 bytes, and yt-dlp could not create
        // the file: Linux takes 255 per name, before the date is added.
        let cats = "猫".repeat(100);
        assert_eq!(title_slug(&cats), "猫".repeat(63));
        assert_eq!(title_slug(&format!("{cats}犬")), "猫".repeat(63));
        assert_eq!(title_slug(&"Дуб".repeat(34)), "Дуб".repeat(31) + "Ду");
        // The cut lands on a dash: none is left hanging.
        assert_eq!(
            title_slug(&format!("{}!!!!猫", "猫".repeat(62))),
            "猫".repeat(62)
        );
        // A title that fits is not touched.
        assert_eq!(
            title_slug("Как заваривать чай — 60 секунд"),
            "Как-заваривать-чай---60-секунд"
        );
    }

    #[test]
    fn sanitize_keeps_a_typed_name_as_typed() {
        assert_eq!(sanitize_file_name("Суп: с грибами. "), "Суп- с грибами");
        assert_eq!(sanitize_file_name("Ёжик\\Выжик"), "Ёжик-Выжик");
    }

    #[test]
    fn sanitize_strips_separators_and_dots() {
        assert_eq!(sanitize_file_name("../evil"), "-evil");
        assert_eq!(sanitize_file_name("a\\b/c"), "a-b-c");
        assert_eq!(sanitize_file_name("name. "), "name");
        assert_eq!(sanitize_file_name("   "), "video");
        assert_eq!(sanitize_file_name("..."), "video");
    }

    #[test]
    fn atomic_write_replaces_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.json");
        atomic_write(&path, b"one").unwrap();
        atomic_write(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        let leftovers = std::fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(leftovers, 1, "no temp files left behind");
    }
}
