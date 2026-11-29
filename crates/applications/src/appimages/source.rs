use super::*;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Source {
    Github {
        owner: String,
        repo: String,
        tag: String,
        glob: Option<String>,
    },
    Zsync(String),
}
pub(super) fn slug(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with('.')
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}
pub(super) fn parse_source(text: &str) -> Result<Source, String> {
    let text = text.trim();
    let parts = text.split('|').collect::<Vec<_>>();
    if let ["gh-releases-zsync", owner, repo, tag, glob] = parts[..]
        && slug(owner)
        && slug(repo)
        && !tag.contains(['/', '?', '#'])
        && !glob.contains('/')
    {
        return Ok(Source::Github {
            owner: owner.into(),
            repo: repo.into(),
            tag: tag.into(),
            glob: Some(glob.into()),
        });
    }
    if let ["zsync", url] = parts[..] {
        return https(url).map(|url| Source::Zsync(url.into()));
    }
    if let Some(path) = text.strip_prefix("https://github.com/") {
        let path = path.trim_end_matches('/').trim_end_matches(".git");
        if let [owner, repo] = path.split('/').collect::<Vec<_>>()[..]
            && slug(owner)
            && slug(repo)
        {
            return Ok(Source::Github {
                owner: owner.into(),
                repo: repo.into(),
                tag: "latest".into(),
                glob: None,
            });
        }
    }
    if text.ends_with(".zsync") {
        return https(text).map(|url| Source::Zsync(url.into()));
    }
    Err(invalid(
        "Use https://github.com/owner/repo, an https .zsync URL or AppImage update information",
    ))
}
pub(super) fn https(url: &str) -> Result<&str, String> {
    if url.starts_with("https://") && !url.contains(|c: char| c.is_whitespace() || c.is_control()) {
        Ok(url)
    } else {
        Err(invalid("Update sources must use https"))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Remote {
    pub(super) version: Option<String>,
    /// The whole file; absent when only a zsync control file is published.
    pub(super) url: Option<String>,
    pub(super) zsync: Option<String>,
    pub(super) size: u64,
    /// ("sha256sum" or "sha1sum", lowercase hex).
    pub(super) digest: Option<(&'static str, String)>,
}
#[derive(Deserialize)]
pub(super) struct Asset {
    pub(super) name: String,
    pub(super) size: u64,
    pub(super) browser_download_url: String,
    pub(super) digest: Option<String>,
}
#[derive(Deserialize)]
pub(super) struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}
pub(super) fn glob_match(glob: &str, name: &str) -> bool {
    let parts = glob.split('*').collect::<Vec<_>>();
    if parts.len() == 1 {
        return glob == name;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !name.starts_with(first) || !name[first.len()..].ends_with(last) {
        return false;
    }
    let mut rest = &name[first.len()..name.len() - last.len()];
    for part in &parts[1..parts.len() - 1] {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    true
}
pub(super) fn arch_matches(name: &str) -> bool {
    const ALL: [(&str, &[&str]); 5] = [
        ("x86_64", &["x86_64", "x86-64", "amd64"]),
        ("aarch64", &["aarch64", "arm64"]),
        ("arm", &["armhf", "armv7"]),
        ("x86", &["i386", "i686"]),
        ("riscv64", &["riscv64"]),
    ];
    let name = name.to_lowercase();
    ALL.iter().all(|(arch, tags)| {
        *arch == std::env::consts::ARCH || !tags.iter().any(|t| name.contains(t))
    })
}
pub(super) fn pick_asset<'a>(assets: &'a [Asset], glob: Option<&str>) -> Option<&'a Asset> {
    let image = |a: &&Asset| a.name.to_lowercase().ends_with(".appimage") && arch_matches(&a.name);
    match glob {
        Some(glob) => assets
            .iter()
            .filter(|a| glob_match(glob, &a.name))
            .filter_map(|z| z.name.strip_suffix(".zsync"))
            .find_map(|name| assets.iter().find(|a| a.name == name))
            .filter(|a| image(a)),
        None => assets.iter().find(image),
    }
}
/// Plain http is refused here, including on redirects and in zsync control files.
pub(super) fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .build()
        .new_agent()
}
pub(super) fn fetch(url: &str) -> Result<Vec<u8>, String> {
    agent()
        .get(url)
        .call()
        .and_then(|mut response| {
            response
                .body_mut()
                .with_config()
                .limit(32 << 20)
                .read_to_vec()
        })
        .map_err(|e| format!("{url}: {e}"))
}
pub(super) fn resolve(source: &Source) -> Result<Remote, String> {
    match source {
        Source::Zsync(url) => {
            let control = zsync_rs::http::HttpClient::with_agent(agent())
                .fetch_control_file(url)
                .map_err(|e| format!("{url}: {e}"))?;
            Ok(Remote {
                version: None,
                url: None,
                zsync: Some(url.clone()),
                size: control.length,
                digest: control.sha1.map(|d| ("sha1sum", d.to_lowercase())),
            })
        }
        Source::Github {
            owner,
            repo,
            tag,
            glob,
        } => {
            let base = format!("https://api.github.com/repos/{owner}/{repo}/releases");
            let release: Release = match tag.as_str() {
                "latest" => serde_json::from_slice(&fetch(&format!("{base}/latest"))?),
                "latest-pre" | "latest-all" => {
                    let list: Vec<Release> = serde_json::from_slice(&fetch(&base)?)
                        .map_err(|e| format!("Invalid release list: {e}"))?;
                    Ok(list.into_iter().next().ok_or("No releases found")?)
                }
                tag => serde_json::from_slice(&fetch(&format!("{base}/tags/{tag}"))?),
            }
            .map_err(|e| format!("Invalid release data: {e}"))?;
            let asset = pick_asset(&release.assets, glob.as_deref()).ok_or(format!(
                "Release {} has no AppImage for this architecture",
                release.tag_name
            ))?;
            https(&asset.browser_download_url)?;
            let control = format!("{}.zsync", asset.name);
            Ok(Remote {
                version: Some(release.tag_name.trim_start_matches('v').to_string()),
                url: Some(asset.browser_download_url.clone()),
                zsync: release
                    .assets
                    .iter()
                    .find(|a| a.name == control)
                    .map(|a| a.browser_download_url.clone()),
                size: asset.size,
                digest: asset
                    .digest
                    .as_deref()
                    .and_then(|d| d.strip_prefix("sha256:"))
                    .map(|d| ("sha256sum", d.to_lowercase())),
            })
        }
    }
}
pub(super) fn hash(tool: &str, path: &Path) -> Result<String, String> {
    let out = Command::new(format!("/usr/bin/{tool}"))
        .arg("--")
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .map(str::to_lowercase)
        .ok_or("Checksum tool returned nothing".into())
}
/// A published checksum decides; without one, a size change means a new build.
pub(super) fn is_current(remote: &Remote, path: &Path) -> Result<bool, String> {
    match &remote.digest {
        Some((tool, digest)) => Ok(hash(tool, path)? == *digest),
        None => Ok(fs::metadata(path).map_err(|e| e.to_string())?.len() == remote.size),
    }
}
