use super::*;

/// Reported once for the library instead of as a failure of every application.
pub(super) const LIMITED: &str = "GitHub request limit reached";
const GH: &str = "/usr/bin/gh";
const CACHE: u64 = 300;

#[derive(Clone, Deserialize)]
pub(super) struct Asset {
    pub(super) name: String,
    pub(super) size: u64,
    pub(super) browser_download_url: String,
    pub(super) digest: Option<String>,
}
#[derive(Clone, Deserialize)]
pub(super) struct Release {
    pub(super) tag_name: String,
    #[serde(default)]
    pub(super) draft: bool,
    #[serde(default)]
    pub(super) prerelease: bool,
    pub(super) assets: Vec<Asset>,
}

/// Which releases an application accepts.
#[derive(Clone, Default)]
pub(super) struct Filter {
    pub(super) prereleases: bool,
    /// Matched anywhere in the release tag.
    pub(super) pattern: Option<regex::Regex>,
}
impl Filter {
    fn accepts(&self, release: &Release) -> bool {
        !release.draft
            && (self.prereleases || !release.prerelease)
            && self
                .pattern
                .as_ref()
                .is_none_or(|p| p.is_match(&release.tag_name))
    }
}
pub(super) fn parse_pattern(text: &str) -> Result<regex::Regex, String> {
    regex::Regex::new(text).map_err(|e| {
        let detail = e.to_string();
        let detail = detail.lines().last().unwrap_or_default().trim();
        invalid(&format!("Invalid version pattern: {detail}"))
    })
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(u64),
    Text(String),
}
/// Semantic Versioning order: a pre-release sorts below its final version.
type Version = (Vec<u64>, bool, Vec<Part>);
fn version(text: &str) -> Option<Version> {
    let text = &text[text.find(|c: char| c.is_ascii_digit())?..];
    let text = text.split('+').next()?;
    let (core, pre) = text.split_once('-').unwrap_or((text, ""));
    let mut core = core
        .split('.')
        .map(|n| n.parse().ok())
        .collect::<Option<Vec<u64>>>()?;
    while core.last() == Some(&0) {
        core.pop();
    }
    let parts = pre
        .split('.')
        .filter(|p| !p.is_empty())
        .map(|p| {
            p.parse()
                .map_or_else(|_| Part::Text(p.into()), Part::Number)
        })
        .collect();
    Some((core, pre.is_empty(), parts))
}
/// False when either side is not a comparable version.
pub(super) fn older(a: &str, b: &str) -> bool {
    matches!((version(a), version(b)), (Some(a), Some(b)) if a < b)
}
/// The highest accepted version; releases without one keep GitHub's newest-first order.
pub(super) fn pick_release<'a>(
    releases: &'a [Release],
    filter: &Filter,
    glob: Option<&str>,
) -> Option<&'a Release> {
    releases
        .iter()
        .filter(|r| filter.accepts(r) && pick_asset(&r.assets, glob).is_some())
        .reduce(|best, next| {
            if older(&best.tag_name, &next.tag_name) {
                next
            } else {
                best
            }
        })
}

pub(super) struct Reply {
    pub(super) status: u16,
    pub(super) headers: BTreeMap<String, String>,
    pub(super) body: Vec<u8>,
}
/// When GitHub allows the next request, or `None` when the reply is not a rate limit.
pub(super) fn retry_at(
    status: u16,
    headers: &BTreeMap<String, String>,
    body: &[u8],
    now: u64,
) -> Option<u64> {
    if !matches!(status, 403 | 429) {
        return None;
    }
    let number = |name: &str| headers.get(name)?.parse::<u64>().ok();
    if let Some(seconds) = number("retry-after") {
        return Some(now.saturating_add(seconds));
    }
    if number("x-ratelimit-remaining") == Some(0) {
        return Some(number("x-ratelimit-reset").unwrap_or(0).max(now + 60));
    }
    (status == 429 || String::from_utf8_lossy(body).contains("rate limit")).then_some(now + 60)
}
fn anonymous(path: &str) -> Result<Reply, String> {
    let failed = |e: ureq::Error| format!("Cannot reach GitHub: {e}");
    let mut response = agent()
        .get(format!("https://api.github.com/{path}"))
        .config()
        .http_status_as_error(false)
        .build()
        .call()
        .map_err(failed)?;
    Ok(Reply {
        status: response.status().as_u16(),
        headers: response
            .headers()
            .iter()
            .filter_map(|(k, v)| Some((k.as_str().to_string(), v.to_str().ok()?.to_string())))
            .collect(),
        body: response
            .body_mut()
            .with_config()
            .limit(32 << 20)
            .read_to_vec()
            .map_err(failed)?,
    })
}
/// `gh` makes the request itself, so its token never reaches this process.
fn signed_in(path: &str) -> Result<Reply, String> {
    let out = Command::new("/usr/bin/timeout")
        .args(["60", GH, "api", "--include", "--hostname", "github.com"])
        .args(["--method", "GET", path])
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Cannot run the GitHub CLI: {e}"))?;
    parse_gh(&out.stdout).ok_or_else(|| {
        let text = String::from_utf8_lossy(&out.stderr);
        let detail = text.lines().next().unwrap_or("no response").trim();
        format!("GitHub CLI: {detail}")
    })
}
pub(super) fn parse_gh(output: &[u8]) -> Option<Reply> {
    let mut rest = output;
    let mut line = || {
        let end = rest.iter().position(|b| *b == b'\n')?;
        let text = String::from_utf8_lossy(&rest[..end]).trim().to_string();
        rest = &rest[end + 1..];
        Some(text)
    };
    let status = line()?
        .strip_prefix("HTTP/")?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()?;
    let mut headers = BTreeMap::new();
    loop {
        let text = line()?;
        if text.is_empty() {
            break;
        }
        if let Some((name, value)) = text.split_once(':') {
            headers.insert(name.to_lowercase(), value.trim().to_string());
        }
    }
    Some(Reply {
        status,
        headers,
        body: rest.to_vec(),
    })
}
/// The tag behind `releases/latest`, from a web redirect that uses no API quota.
pub(super) fn latest_tag(owner: &str, repo: &str) -> Option<String> {
    let response = agent()
        .head(format!("https://github.com/{owner}/{repo}/releases/latest"))
        .config()
        .max_redirects(0)
        .max_redirects_will_error(false)
        .build()
        .call()
        .ok()?;
    let location = response.headers().get("location")?.to_str().ok()?;
    Some(location.split_once("/releases/tag/")?.1.to_string())
}

#[derive(Default)]
pub(super) struct Github {
    pub(super) limited_until: u64,
    cache: BTreeMap<String, (u64, Vec<u8>)>,
}

impl AppImages {
    pub(super) fn gh_available(&self) -> bool {
        Path::new(GH).is_file()
    }
    /// Epoch seconds until which no API request is sent.
    pub(super) fn limited_until(&self) -> Option<u64> {
        let until = self.0.github.lock().unwrap().limited_until;
        (until > now()).then_some(until)
    }
    /// Another account has another quota.
    pub(super) fn reset_limit(&self) {
        self.0.github.lock().unwrap().limited_until = 0;
    }
    fn api(&self, path: &str) -> Result<Vec<u8>, String> {
        {
            let mut github = self.0.github.lock().unwrap();
            let now = now();
            github.cache.retain(|_, (at, _)| now < *at + CACHE);
            if let Some((_, body)) = github.cache.get(path) {
                return Ok(body.clone());
            }
            if github.limited_until > now {
                return Err(LIMITED.into());
            }
        }
        let cli = self.0.prefs.lock().unwrap().github_cli && self.gh_available();
        let reply = if cli { signed_in } else { anonymous }(path)?;
        let mut github = self.0.github.lock().unwrap();
        if let Some(until) = retry_at(reply.status, &reply.headers, &reply.body, now()) {
            github.limited_until = until;
            drop(github);
            self.touch();
            return Err(LIMITED.into());
        }
        match reply.status {
            200 => {
                github
                    .cache
                    .insert(path.into(), (now(), reply.body.clone()));
                Ok(reply.body)
            }
            404 => Err("GitHub has no matching published release".into()),
            status => Err(format!("GitHub answered with HTTP status {status}")),
        }
    }
    pub(super) fn github_release(
        &self,
        base: &str,
        tag: &str,
        filter: &Filter,
        glob: Option<&str>,
    ) -> Result<Release, String> {
        fn parse<T: serde::de::DeserializeOwned>(body: &[u8]) -> Result<T, String> {
            serde_json::from_slice(body).map_err(|e| format!("Invalid release data: {e}"))
        }
        if !rolling(tag) {
            return parse(&self.api(&format!("{base}/tags/{tag}"))?);
        }
        if !filter.prereleases && filter.pattern.is_none() {
            return parse(&self.api(&format!("{base}/latest"))?);
        }
        // shortcut: the newest 100 releases, page further if a pattern must reach past them.
        let releases: Vec<Release> = parse(&self.api(&format!("{base}?per_page=100"))?)?;
        pick_release(&releases, filter, glob)
            .cloned()
            .ok_or("No release with an AppImage matches the version rules".into())
    }
}
/// Whether the source follows new releases instead of one fixed tag.
pub(super) fn rolling(tag: &str) -> bool {
    matches!(tag, "latest" | "latest-pre" | "latest-all")
}
