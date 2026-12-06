//! Downloaded code theme files under `$XDG_DATA_HOME/remya/core/code-themes`.
use crate::{catalog, theme};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

/// The built-in choice that follows the app's Material color scheme.
pub const MATERIAL: &str = "material";
const URL_MAX_CHARS: usize = 2048;
const EXTENSIONS: [&str; 2] = ["tmTheme", "json"];

pub type Write = fn(&Path, &[u8]) -> Result<(), String>;

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Ready,
    Missing,
    Invalid(String),
}

/// `material`, a curated theme id, or an `https://` theme URL.
pub fn validate_choice(choice: &str) -> Result<(), String> {
    if choice == MATERIAL || catalog::find(choice).is_some() {
        return Ok(());
    }
    if !choice.starts_with("https://") {
        return Err("Use material, a listed theme or an https:// theme URL".into());
    }
    if choice.chars().count() > URL_MAX_CHARS {
        return Err(format!(
            "Theme URLs are limited to {URL_MAX_CHARS} characters"
        ));
    }
    if choice == "https://" || choice.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Invalid theme URL".into());
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The file name without extension, or `None` for choices available without a file.
fn stem(choice: &str) -> Option<String> {
    if choice == MATERIAL || catalog::bundled(choice).is_some() {
        return None;
    }
    match catalog::find(choice) {
        Some(curated) => Some(curated.id.to_owned()),
        None => Some(format!("url-{}", &hex(&Sha256::digest(choice))[..16])),
    }
}

/// Fetches one theme over HTTPS only, with the same limits as other remyad downloads.
pub fn download(url: &str) -> Result<Vec<u8>, String> {
    ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .new_agent()
        .get(url)
        .call()
        .and_then(|mut response| {
            response
                .body_mut()
                .with_config()
                .limit(theme::MAX_BYTES as u64)
                .read_to_vec()
        })
        .map_err(|error| format!("Could not download the theme: {error}"))
}

#[derive(Clone)]
pub struct Store {
    dir: PathBuf,
    write: Write,
}

impl Store {
    pub fn new(dir: PathBuf, write: Write) -> Self {
        Self { dir, write }
    }

    /// The saved file for a choice, whichever format it was stored in.
    pub fn path(&self, choice: &str) -> Option<PathBuf> {
        let stem = stem(choice)?;
        EXTENSIONS
            .iter()
            .map(|ext| self.dir.join(format!("{stem}.{ext}")))
            .find(|path| path.is_file())
    }

    /// Checks built-in and saved themes without downloading.
    pub fn status(&self, choice: &str) -> Status {
        if choice == MATERIAL || catalog::bundled(choice).is_some() {
            return Status::Ready;
        }
        match self.path(choice) {
            None => Status::Missing,
            Some(path) => match std::fs::read(&path)
                .map_err(|error| error.to_string())
                .and_then(|bytes| theme::parse(&bytes))
            {
                Ok(_) => Status::Ready,
                Err(message) => Status::Invalid(message),
            },
        }
    }

    /// Returns no file for built-in themes, otherwise reuses or downloads a saved theme.
    pub fn ensure(&self, choice: &str) -> Result<Option<PathBuf>, String> {
        validate_choice(choice)?;
        if choice == MATERIAL || catalog::bundled(choice).is_some() {
            return Ok(None);
        }
        if self.status(choice) == Status::Ready {
            return Ok(self.path(choice));
        }
        let url = catalog::find(choice).map_or(choice, |curated| curated.url);
        self.save(choice, &download(url)?).map(Some)
    }

    /// Verifies downloaded bytes and replaces the saved file atomically.
    pub fn save(&self, choice: &str, bytes: &[u8]) -> Result<PathBuf, String> {
        let stem = stem(choice).ok_or("Built-in themes need no theme file")?;
        if let Some(curated) = catalog::find(choice)
            && hex(&Sha256::digest(bytes)) != curated.sha256
        {
            return Err(format!(
                "{} does not match its pinned checksum",
                curated.name
            ));
        }
        theme::parse(bytes)?;
        let ext = if theme::is_tm_theme(bytes) {
            "tmTheme"
        } else {
            "json"
        };
        let path = self.dir.join(format!("{stem}.{ext}"));
        (self.write)(&path, bytes)?;
        for other in EXTENSIONS.iter().filter(|other| **other != ext) {
            let _ = std::fs::remove_file(self.dir.join(format!("{stem}.{other}")));
        }
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(path, bytes).map_err(|e| e.to_string())
    }

    const THEME: &[u8] =
        br##"{"colors":{"editor.foreground":"#ffffff","editor.background":"#000000"}}"##;

    #[test]
    fn validates_choices() {
        for ok in ["material", "tokyo-night", "https://example.com/t.json"] {
            assert!(validate_choice(ok).is_ok(), "{ok}");
        }
        let long = format!("https://e.com/{}", "a".repeat(URL_MAX_CHARS));
        for bad in [
            "",
            "Material",
            "http://example.com/t.json",
            "file:///etc/passwd",
            "https://",
            "https://example.com/a b",
            "https://example.com/\u{7}",
            &long,
        ] {
            assert!(validate_choice(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn saves_urls_by_hash_and_reports_status_from_disk() {
        let root = tempfile::tempdir().unwrap();
        let store = Store::new(root.path().join("code-themes"), write);
        let url = "https://example.com/theme.json";
        assert_eq!(store.status(MATERIAL), Status::Ready);
        assert_eq!(store.status(url), Status::Missing);
        assert!(!root.path().join("code-themes").exists());
        let path = store.save(url, THEME).unwrap();
        assert!(
            path.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("url-")
        );
        assert_eq!(path.extension().unwrap(), "json");
        assert_eq!(store.status(url), Status::Ready);
        assert_eq!(store.ensure(url).unwrap(), Some(path.clone()));
        std::fs::write(&path, "{").unwrap();
        assert!(matches!(store.status(url), Status::Invalid(_)));
        assert!(store.save(url, b"not a theme").is_err());
    }

    #[test]
    fn curated_downloads_must_match_their_checksum() {
        let root = tempfile::tempdir().unwrap();
        let store = Store::new(root.path().to_owned(), write);
        let error = store.save("dracula", THEME).unwrap_err();
        assert!(error.contains("pinned checksum"), "{error}");
        assert_eq!(store.status("dracula"), Status::Missing);
        assert!(store.save(MATERIAL, THEME).is_err());
    }

    #[test]
    fn bundled_themes_match_their_checksums_and_need_no_cache() {
        let root = tempfile::tempdir().unwrap();
        let cache = root.path().join("code-themes");
        let store = Store::new(cache.clone(), write);
        for choice in [catalog::DEFAULT_LIGHT, catalog::DEFAULT_DARK] {
            let bytes = catalog::bundled(choice).unwrap();
            assert_eq!(
                hex(&Sha256::digest(bytes)),
                catalog::find(choice).unwrap().sha256
            );
            assert_eq!(store.status(choice), Status::Ready);
            assert_eq!(store.ensure(choice).unwrap(), None);
            assert!(!cache.exists());
        }

        let stale = cache.join(format!("{}.json", catalog::DEFAULT_LIGHT));
        write(&stale, b"{").unwrap();
        assert_eq!(store.status(catalog::DEFAULT_LIGHT), Status::Ready);
        assert_eq!(store.ensure(catalog::DEFAULT_LIGHT).unwrap(), None);
        assert_eq!(store.path(catalog::DEFAULT_LIGHT), None);
        assert_eq!(std::fs::read(stale).unwrap(), b"{");
    }
}
