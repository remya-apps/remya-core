//! AI providers: CodexBar usage and credentials, custom endpoints and the
//! Bar quota preferences, described with models.dev metadata.
mod codexbar;
mod models_dev;
mod prefs;
mod rows;
mod secrets;
#[cfg(test)]
mod tests;

use models_dev::Status;
use prefs::{Custom, Prefs};
use rows::{
    Inputs, build, credential_configured, short_error, source_modes, strip_email, summarize_usage,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant, SystemTime},
};

pub const PROVIDERS: &str = "ai.providers";
pub const PROVIDER_PREFIX: &str = "ai.provider/";
pub const CREDENTIAL: &str = "ai.credential";
pub const CUSTOM: &str = "ai.custom";
/// Settable ids; each Set emits Changed for its own id and for `ai.providers`.
pub const SET_IDS: [&str; 3] = [PROVIDERS, CREDENTIAL, CUSTOM];

const TTL: Duration = Duration::from_secs(5 * 60);
const SOURCES: &[&str] = &["auto", "web", "cli", "oauth", "api"];
const MAX_SECRET: usize = 16 << 10;

fn invalid(message: &str) -> String {
    format!("InvalidArgument:{message}")
}

struct Probe {
    updated_at: String,
    usage: Vec<Value>,
}

#[derive(Default)]
struct ProbeCache {
    generation: u64,
    value: Option<Probe>,
    refreshing: bool,
    attempted: Option<Instant>,
    failed: bool,
    full_attempted: Option<Instant>,
}

impl ProbeCache {
    fn invalidate(&mut self) {
        self.generation += 1;
        self.attempted = None;
        self.failed = false;
    }

    fn state(&self) -> Value {
        json!({"status":if self.refreshing { "refreshing" } else if self.failed {
            "failed"
        } else { "ready" }, "error":if self.failed { Some("AI usage could not be read.") } else { None }})
    }
}

struct Snapshot {
    value: Value,
    visible: Vec<Value>,
    catalog: Vec<Value>,
    /// Sanitized probe rows.
    usage: Vec<Value>,
}

type Models = (Instant, Status, Option<Arc<Value>>);

#[derive(Default)]
struct ModelsCache {
    value: Option<Models>,
    refreshing: bool,
}

type RunProbe = dyn Fn(&Path, &str) -> Result<Vec<Value>, String> + Send + Sync;

pub struct Ai {
    prefs: PathBuf,
    cache: PathBuf,
    // The generation prevents an old in-flight probe from undoing a Set invalidation.
    probe: Mutex<ProbeCache>,
    models: Mutex<ModelsCache>,
    codexbar_writes: Mutex<()>,
    custom_writes: Mutex<()>,
    secret_bus: std::sync::OnceLock<gio::DBusConnection>,
    notifier: Mutex<Option<mpsc::Sender<()>>>,
    run_probe: Box<RunProbe>,
}

fn now_iso() -> String {
    let seconds = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    gio::glib::DateTime::from_unix_utc(seconds)
        .and_then(|time| time.format("%Y-%m-%dT%H:%M:%SZ"))
        .map(|text| text.to_string())
        .unwrap_or_default()
}

fn check_secret(secret: &str) -> Result<(), String> {
    if secret.is_empty() || secret.len() > MAX_SECRET || secret.chars().any(char::is_control) {
        return Err(invalid(
            "Credentials must be non-empty, at most 16 KiB, without control characters",
        ));
    }
    Ok(())
}

impl Ai {
    pub fn new(prefs: PathBuf, cache: PathBuf) -> Self {
        Self {
            prefs,
            cache,
            probe: Mutex::new(ProbeCache::default()),
            models: Mutex::new(ModelsCache::default()),
            codexbar_writes: Mutex::new(()),
            custom_writes: Mutex::new(()),
            secret_bus: std::sync::OnceLock::new(),
            notifier: Mutex::new(None),
            run_probe: Box::new(codexbar::provider_usage),
        }
    }

    pub fn set_secret_bus(&self, bus: gio::DBusConnection) {
        let _ = self.secret_bus.set(bus);
    }

    fn clear_secret(&self, id: &str) -> Result<(), String> {
        let bus = self
            .secret_bus
            .get()
            .ok_or("Unavailable:The Secret Service is unavailable.")?;
        secrets::clear(bus, id)
    }

    pub fn set_notifier(&self, notifier: mpsc::Sender<()>) {
        *self.notifier.lock().unwrap() = Some(notifier);
    }

    fn notify(&self) {
        if let Some(notifier) = &*self.notifier.lock().unwrap() {
            let _ = notifier.send(());
        }
    }

    fn probe(
        self: &Arc<Self>,
        path: &Path,
        providers: &[Value],
        dump: &[Value],
        automatic: bool,
    ) -> (Option<String>, Vec<Value>, Value) {
        let mut cache = self.probe.lock().unwrap();
        if !cache.refreshing && cache.attempted.is_none_or(|at| at.elapsed() >= TTL) {
            cache.refreshing = true;
            let generation = cache.generation;
            let mut relevant = Vec::new();
            let mut discovery = Vec::new();
            let full = automatic && cache.full_attempted.is_none_or(|at| at.elapsed() >= TTL);
            for provider in providers.iter().filter(|row| row["enabled"] == true) {
                let id = provider["provider"].as_str().unwrap();
                let configured = dump.iter().find(|entry| entry["id"] == id);
                let previous = cache
                    .value
                    .as_ref()
                    .and_then(|probe| probe.usage.iter().find(|row| row["provider"] == id));
                if credential_configured(configured)
                    || configured.is_some_and(|entry| entry["enabled"] == true)
                    || previous.is_some_and(|row| row["usage"].is_object())
                {
                    relevant.push(id.to_owned());
                } else if full {
                    discovery.push(id.to_owned());
                }
            }
            let phases = if discovery.is_empty() {
                vec![relevant]
            } else {
                vec![relevant, discovery]
            };
            let ai = self.clone();
            let path = path.to_owned();
            std::thread::spawn(move || {
                let mut succeeded = false;
                let last = phases.len() - 1;
                for (index, ids) in phases.into_iter().enumerate() {
                    if index == last {
                        let mut cache = ai.probe.lock().unwrap();
                        if cache.generation != generation {
                            cache.refreshing = false;
                            drop(cache);
                            ai.notify();
                            return;
                        }
                        if full {
                            cache.full_attempted = Some(Instant::now());
                        }
                    }
                    let mut rows = codexbar::probe(&path, &ids, &*ai.run_probe);
                    for row in &mut rows {
                        strip_email(row);
                        if row["error"].is_object() {
                            row["error"]["message"] = json!(short_error(&row["error"]));
                        }
                    }
                    let successful = rows.iter().any(|row| row["usage"].is_object());
                    succeeded |= successful;
                    let mut cache = ai.probe.lock().unwrap();
                    if cache.generation != generation {
                        cache.refreshing = false;
                        drop(cache);
                        ai.notify();
                        return;
                    }
                    let probe = cache.value.get_or_insert_with(|| Probe {
                        updated_at: String::new(),
                        usage: Vec::new(),
                    });
                    for mut row in rows {
                        if let Some(old) = probe
                            .usage
                            .iter_mut()
                            .find(|old| old["provider"] == row["provider"])
                        {
                            // Keep the last quota on failure, along with the new failure.
                            if !row["usage"].is_object() && old["usage"].is_object() {
                                let error = row["error"].clone();
                                row = old.clone();
                                row["error"] = error;
                            }
                            *old = row;
                        } else {
                            probe.usage.push(row);
                        }
                    }
                    if successful {
                        probe.updated_at = now_iso();
                    }
                    cache.failed = !succeeded;
                    if index == last {
                        cache.refreshing = false;
                        cache.attempted = Some(Instant::now());
                    }
                    drop(cache);
                    if !ids.is_empty() || index == last {
                        ai.notify();
                    }
                }
            });
        }
        (
            cache
                .value
                .as_ref()
                .map(|probe| probe.updated_at.clone())
                .filter(|at| !at.is_empty()),
            cache
                .value
                .as_ref()
                .map(|probe| probe.usage.clone())
                .unwrap_or_default(),
            cache.state(),
        )
    }

    fn models_dev(self: &Arc<Self>) -> (Status, Option<Arc<Value>>) {
        let mut cache = self.models.lock().unwrap();
        if cache.value.is_none() {
            let (status, value) = models_dev::resolve(Some(&self.cache), SystemTime::now(), || {
                Err("Background refresh required".into())
            });
            cache.value = Some((Instant::now(), status, value.map(Arc::new)));
            // A fresh disk cache needs no network refresh yet.
            if status != Status::Fresh {
                cache.value.as_mut().unwrap().0 = Instant::now() - TTL;
            }
        }
        let (at, status, value) = cache.value.as_ref().unwrap();
        let result = (*status, value.clone());
        if at.elapsed() >= TTL && !cache.refreshing {
            cache.refreshing = true;
            let ai = self.clone();
            std::thread::spawn(move || {
                let (status, value) =
                    models_dev::resolve(Some(&ai.cache), SystemTime::now(), models_dev::fetch);
                let mut cache = ai.models.lock().unwrap();
                cache.value = Some((Instant::now(), status, value.map(Arc::new)));
                cache.refreshing = false;
                drop(cache);
                ai.notify();
            });
        }
        result
    }

    fn snapshot(self: &Arc<Self>) -> Result<Snapshot, String> {
        let prefs = Prefs::load(&self.prefs)?;
        let path = codexbar::config_path()?;
        let version = codexbar::version()?;
        let automatic = !codexbar::configured(&path)?;
        let (providers, dump) = if version.is_some() {
            let dump = if automatic {
                Vec::new()
            } else {
                codexbar::cli(&path, &["config", "validate"])?;
                codexbar::dump(&path)?
            };
            (codexbar::providers(&path)?, dump)
        } else {
            (Vec::new(), Vec::new())
        };
        let (updated_at, mut usage, usage_state) = self.probe(&path, &providers, &dump, automatic);
        let custom: Vec<(Custom, bool)> = prefs
            .custom
            .iter()
            .map(|custom| (custom.clone(), secrets::exists(&custom.id)))
            .collect();
        let (_, models_dev) = self.models_dev();
        let (visible, catalog) = build(&Inputs {
            providers: &providers,
            dump: &dump,
            usage: &usage,
            custom: &custom,
            models_dev: models_dev.as_deref(),
        });
        let usage_state = summarize_usage(usage_state, &visible);
        usage.retain(|row| {
            visible
                .iter()
                .any(|provider| provider["id"] == row["provider"])
        });
        let value = json!({
            "codexbar":{"available":version.is_some(),"version":version},
            "updatedAt":updated_at,
            "usage":usage_state,
            "providers":visible,
            "catalog":catalog,
        });
        Ok(Snapshot {
            value,
            visible,
            catalog,
            usage,
        })
    }

    fn reply(self: &Arc<Self>) -> Result<Value, String> {
        let value = self.snapshot()?.value;
        Ok(json!({"id":PROVIDERS,"availability":"available","value":value}))
    }

    pub fn is_get(key: &str) -> bool {
        key == PROVIDERS || key.starts_with(PROVIDER_PREFIX)
    }

    pub fn get(self: &Arc<Self>, key: &str) -> Result<Value, String> {
        let Some(id) = key.strip_prefix(PROVIDER_PREFIX) else {
            return self.reply();
        };
        let Snapshot {
            visible,
            catalog,
            usage,
            ..
        } = self.snapshot()?;
        let provider = visible
            .into_iter()
            .chain(catalog)
            .find(|row| row["id"] == id)
            .ok_or_else(|| invalid("Unknown AI provider"))?;
        let usage = usage.into_iter().find(|row| row["provider"] == id);
        let models_dev_id = provider["modelsDev"].as_str().map(str::to_owned);
        let (status, catalog) = self.models_dev();
        let entry = models_dev_id
            .as_deref()
            .and_then(|id| catalog.as_deref().map(|catalog| &catalog[id]))
            .filter(|entry| entry.is_object());
        Ok(json!({"id":key,"availability":"available","value":{
            "provider":provider,"usage":usage,
            "modelsDev":{"status":status.name(),
                "provider":entry.map(models_dev::provider_summary),
                "models":entry.map(models_dev::models).unwrap_or_default()},
        }}))
    }

    pub fn set(self: &Arc<Self>, key: &str, request: &str) -> Result<Value, String> {
        match key {
            PROVIDERS => self.set_provider(request),
            CREDENTIAL => self.set_credential(request),
            CUSTOM => self.set_custom(request),
            _ => return Err(invalid("Unknown setting")),
        }?;
        self.probe.lock().unwrap().invalidate();
        self.reply()
    }

    fn codexbar_provider(path: &Path, id: &str) -> Result<(bool, Vec<Value>, Value), String> {
        let automatic = !codexbar::configured(path)?;
        if !automatic {
            codexbar::cli(path, &["config", "validate"])?;
        }
        let rows = codexbar::providers(path)?;
        let row = rows
            .iter()
            .find(|row| row["provider"] == id && codexbar::editable(row))
            .cloned()
            .ok_or_else(|| invalid("Unknown or unsupported AI provider"))?;
        Ok((automatic, rows, row))
    }

    fn set_provider(&self, request: &str) -> Result<(), String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Change {
            id: String,
            enabled: Option<bool>,
            source: Option<String>,
        }
        let change: Change = serde_json::from_str(request)
            .ok()
            .filter(|c: &Change| c.enabled.is_some() || c.source.is_some())
            .ok_or_else(|| invalid("Expected a provider id with enabled and/or source"))?;
        let path = codexbar::config_path()?;
        let _write = self.codexbar_writes.lock().unwrap();
        let (automatic, rows, row) = Self::codexbar_provider(&path, &change.id)?;
        if let Some(source) = &change.source
            && (!SOURCES.contains(&source.as_str())
                || !source_modes(&row)
                    .as_array()
                    .is_some_and(|modes| modes.iter().any(|mode| mode == source)))
        {
            return Err(invalid("Unsupported source for this provider"));
        }
        if automatic {
            codexbar::initialize(&path, &rows, &change.id, change.enabled.unwrap_or(true))?;
        } else if let Some(enabled) = change.enabled {
            let action = if enabled { "enable" } else { "disable" };
            codexbar::cli(&path, &["config", action, "--provider", &change.id])?;
        }
        if let Some(source) = &change.source {
            codexbar::cli(
                &path,
                &[
                    "config",
                    "set-source",
                    "--provider",
                    &change.id,
                    "--source",
                    source,
                ],
            )?;
        }
        let enabled_kept = change.enabled.is_none_or(|enabled| {
            codexbar::providers(&path).is_ok_and(|rows| {
                rows.iter()
                    .any(|row| row["provider"] == change.id.as_str() && row["enabled"] == enabled)
            })
        });
        let source_kept = change.source.as_deref().is_none_or(|source| {
            codexbar::dump(&path).is_ok_and(|dump| {
                dump.iter().any(|entry| {
                    entry["id"] == change.id.as_str()
                        && entry["source"].as_str().unwrap_or("auto") == source
                })
            })
        });
        if !enabled_kept || !source_kept {
            return Err("Unavailable:CodexBar did not retain the requested provider state.".into());
        }
        Ok(())
    }

    fn set_credential(&self, request: &str) -> Result<(), String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields, rename_all = "camelCase")]
        struct Change {
            id: String,
            api_key: Option<String>,
            cookie: Option<String>,
            #[serde(default)]
            clear: bool,
        }
        let change: Change = serde_json::from_str(request)
            .ok()
            .filter(|c: &Change| {
                [c.api_key.is_some(), c.cookie.is_some(), c.clear]
                    .iter()
                    .filter(|set| **set)
                    .count()
                    == 1
            })
            .ok_or_else(|| {
                invalid("Expected a provider id with exactly one of apiKey, cookie or clear")
            })?;
        for secret in [&change.api_key, &change.cookie].into_iter().flatten() {
            check_secret(secret)?;
        }
        if change.id.starts_with("custom-") {
            let _write = self.custom_writes.lock().unwrap();
            if !Prefs::load(&self.prefs)?
                .custom
                .iter()
                .any(|c| c.id == change.id)
            {
                return Err(invalid("Unknown AI provider"));
            }
            return match (&change.api_key, change.cookie.is_some()) {
                (Some(key), _) => secrets::store(&change.id, key),
                (None, true) => Err(invalid("Custom endpoints accept only an API key")),
                (None, false) => self.clear_secret(&change.id),
            };
        }
        let path = codexbar::config_path()?;
        let _write = self.codexbar_writes.lock().unwrap();
        let (automatic, rows, row) = Self::codexbar_provider(&path, &change.id)?;
        let auth = &row["authentication"];
        if (change.api_key.is_some() && auth["supportsConfigAPIKey"] != true)
            || (change.cookie.is_some() && auth["supportsConfigCookieHeader"] != true)
        {
            return Err(invalid("This provider does not accept that credential"));
        }
        if automatic {
            codexbar::initialize(&path, &rows, &change.id, true)?;
        }
        let id = change.id.as_str();
        match (&change.api_key, &change.cookie) {
            (Some(key), _) => codexbar::cli_stdin(
                &path,
                &["config", "set-api-key", "--provider", id, "--stdin"],
                key,
            )?,
            (None, Some(cookie)) => codexbar::cli_stdin(
                &path,
                &["config", "set-cookie", "--provider", id, "--stdin"],
                cookie,
            )?,
            (None, None) => {
                codexbar::cli(&path, &["config", "clear-credential", "--provider", id])?
            }
        };
        let dump = codexbar::dump(&path)?;
        let entry = dump.iter().find(|entry| entry["id"] == id);
        let has = |key: &str| entry.is_some_and(|entry| entry[key].is_string());
        let kept = match (&change.api_key, &change.cookie) {
            (Some(_), _) => has("apiKey"),
            (None, Some(_)) => has("cookieHeader"),
            (None, None) => !has("apiKey") && !has("cookieHeader"),
        };
        if !kept {
            return Err("Unavailable:CodexBar did not retain the credential change.".into());
        }
        Ok(())
    }

    fn set_custom(&self, request: &str) -> Result<(), String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields, rename_all = "camelCase")]
        struct Add {
            name: String,
            base_url: String,
            models_dev: Option<String>,
            api_key: Option<String>,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Change {
            add: Option<Add>,
            remove: Option<String>,
        }
        let change: Change = serde_json::from_str(request)
            .ok()
            .filter(|c: &Change| c.add.is_some() != c.remove.is_some())
            .ok_or_else(|| invalid("Expected exactly one of add or remove"))?;
        // Serialize keyring and preference changes together for custom endpoints.
        let _write = self.custom_writes.lock().unwrap();
        let mut prefs = Prefs::load(&self.prefs)?;
        if let Some(id) = change.remove {
            let before = prefs.custom.len();
            prefs.custom.retain(|custom| custom.id != id);
            if prefs.custom.len() == before {
                return Err(invalid("Unknown custom provider"));
            }
            self.clear_secret(&id)?;
            return prefs.save(&self.prefs);
        }
        let add = change.add.expect("add or remove");
        let name = prefs::validate_name(&add.name).map_err(|e| invalid(&e))?;
        let id =
            prefs::custom_id(name).ok_or_else(|| invalid("The name needs letters or digits"))?;
        prefs::validate_base_url(&add.base_url).map_err(|e| invalid(&e))?;
        if add
            .models_dev
            .as_deref()
            .is_some_and(|id| !prefs::valid_models_dev_id(id))
        {
            return Err(invalid("Invalid models.dev provider id"));
        }
        if prefs.custom.iter().any(|custom| custom.id == id) {
            return Err(invalid("A custom provider with this name already exists"));
        }
        if let Some(key) = &add.api_key {
            check_secret(key)?;
        }
        prefs.custom.push(Custom {
            id: id.clone(),
            name: name.to_owned(),
            base_url: add.base_url,
            models_dev: add.models_dev,
        });
        if let Some(key) = &add.api_key {
            secrets::store(&id, key)?;
        }
        prefs.save(&self.prefs).inspect_err(|_| {
            if add.api_key.is_some() {
                let _ = self.clear_secret(&id);
            }
        })
    }
}
