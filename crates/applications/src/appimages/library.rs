use super::*;
use std::io::ErrorKind;

const ICON_PREFIX: &str = "remya-appimage-";

impl AppImages {
    pub(super) fn install(&self, value: &str) -> Result<Value, String> {
        let source = PathBuf::from(value.trim());
        if !source.is_absolute() {
            return Err(invalid("Use an absolute AppImage path"));
        }
        if !source.is_file() || !is_appimage(&source) {
            return Err(invalid("The file is not an AppImage"));
        }
        if source.parent() == Some(&*self.0.paths.dir) {
            return Err(invalid("This file is already in the AppImage folder"));
        }
        let label = source
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.0.installing.lock().unwrap().push(label.clone());
        *self.0.error.lock().unwrap() = None;
        self.touch();
        let worker = self.clone();
        let name = label.clone();
        std::thread::spawn(move || {
            let result = worker.install_now(&source);
            worker.0.installing.lock().unwrap().retain(|n| *n != name);
            *worker.0.error.lock().unwrap() = result.err().map(|e| format!("{name}: {e}"));
            worker.touch();
        });
        Ok(json!({"installing": label}))
    }
    pub(super) fn install_now(&self, source: &Path) -> Result<(), String> {
        let dir = &self.0.paths.dir;
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        // The original stays where the user left it; only the managed copy is ever executed.
        let part = tempfile::Builder::new()
            .prefix(".install-")
            .suffix(".part")
            .tempfile_in(dir)
            .map_err(|e| e.to_string())?;
        fs::copy(source, part.path()).map_err(|e| format!("Cannot copy the AppImage: {e}"))?;
        fs::set_permissions(part.path(), fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
        let extracted = extract(part.path())?;
        let stem = source
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let stem = safe_name(field(&extracted.fields, "Name").unwrap_or(&stem));
        if stem.is_empty() {
            return Err("The application has no usable name".into());
        }
        let target = dir.join(format!("{stem}.AppImage"));
        part.persist_noclobber(&target).map_err(|error| {
            if error.error.kind() == ErrorKind::AlreadyExists {
                format!("{stem} is already installed; update it or move it to Trash first")
            } else {
                error.to_string()
            }
        })?;
        self.write_entry(&target, &extracted, None)
            .map_err(|error| {
                format!(
                    "The AppImage was copied to {}. Launcher integration failed: {error}",
                    target.display()
                )
            })
    }
    pub(super) fn integrate_now(&self, id: &str) -> Result<Value, String> {
        self.idle(id)?;
        let row = self.row(id)?;
        self.integrate(&row.path, None)?;
        self.touch();
        Ok(json!({"integrated": id}))
    }
    pub(super) fn integrate(&self, path: &Path, version: Option<&str>) -> Result<(), String> {
        let extracted = extract(path)?;
        self.write_entry(path, &extracted, version)
    }
    pub(super) fn write_entry(
        &self,
        path: &Path,
        extracted: &Extracted,
        version: Option<&str>,
    ) -> Result<(), String> {
        let _integration = self.0.desktop_integration.lock().unwrap();
        if !path.is_file() {
            return Err("The AppImage is no longer installed".into());
        }
        if !path
            .to_str()
            .is_some_and(|path| !path.contains('=') && !path.contains(char::is_control))
        {
            return Err("The AppImage path cannot be represented by a desktop launcher".into());
        }
        let paths = &self.0.paths;
        let entries = self.entries();
        let previous = launcher(&entries, path);
        let old = previous.map_or(&[][..], |entry| entry.fields.as_slice());
        let old_icon = field(old, "Icon");
        let new_icon = match &extracted.icon {
            Some((data, ext)) => {
                fs::create_dir_all(&paths.icons).map_err(|error| error.to_string())?;
                let file = tempfile::Builder::new()
                    .prefix(ICON_PREFIX)
                    .suffix(&format!(".{ext}"))
                    .tempfile_in(&paths.icons)
                    .map_err(|error| error.to_string())?;
                Some(write_temp_file(file, data, 0o644).map_err(|error| error.to_string())?)
            }
            None => None,
        };
        let icon = new_icon.as_ref().map(|file| file.path().to_string_lossy());
        let mut fields = extracted.fields.clone();
        if let Some(version) = version {
            fields.retain(|(k, _)| k != "X-AppImage-Version");
            fields.push(("X-AppImage-Version".into(), version.into()));
        }
        let text = render_entry(&fields, old, path, icon.as_deref().or(old_icon));
        if let Some(entry) = previous {
            let updated = prepare_write(&paths.applications, text.as_bytes(), 0o644)
                .map_err(|error| error.to_string())?;
            if !DesktopEntry::read(entry.file.clone())
                .is_some_and(|entry| entry.is_launcher_for(path))
            {
                return Err(format!(
                    "Launcher {} changed during integration",
                    entry.file.display()
                ));
            }
            updated
                .persist(&entry.file)
                .map_err(|error| error.to_string())?;
        } else {
            self.write_new_launcher(path, extracted.desktop_name.as_deref(), &text)?;
        }
        if let Some(mut icon) = new_icon {
            icon.disable_cleanup(true);
            if let Some(old_icon) = old_icon.filter(|path| {
                Path::new(path)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with(ICON_PREFIX))
            }) {
                self.remove_unused_icon(old_icon);
            }
        }
        refresh_desktop_database(&paths.applications);
        Ok(())
    }
    fn write_new_launcher(
        &self,
        path: &Path,
        wanted: Option<&str>,
        text: &str,
    ) -> Result<(), String> {
        let paths = &self.0.paths;
        let stem = safe_name(&path.file_stem().unwrap_or_default().to_string_lossy());
        let stem = if stem.is_empty() { "app" } else { &stem };
        let fallback = (1u64..).map(|number| {
            let suffix = if number == 1 {
                ".desktop".into()
            } else {
                format!("-{number}.desktop")
            };
            let available = 255 - "appimage-".len() - suffix.len();
            format!("appimage-{}{suffix}", &stem[..stem.len().min(available)])
        });
        let wanted = wanted.filter(|name| embedded_desktop_id(name));
        let names = wanted.into_iter().map(str::to_owned).chain(fallback);
        let mut launcher = prepare_write(&paths.applications, text.as_bytes(), 0o644)
            .map_err(|error| error.to_string())?;
        'candidate: for name in names {
            for dir in std::iter::once(&paths.applications).chain(&paths.other_applications) {
                if desktop_id_taken(dir, &name).map_err(|error| {
                    format!("Cannot check desktop IDs in {}: {error}", dir.display())
                })? {
                    continue 'candidate;
                }
            }
            match launcher.persist_noclobber(paths.applications.join(name)) {
                Ok(_) => return Ok(()),
                Err(error) if error.error.kind() == ErrorKind::AlreadyExists => {
                    launcher = error.file
                }
                Err(error) => return Err(error.to_string()),
            }
        }
        Err("No AppImage launcher ID is available".into())
    }
    pub(super) fn set_source(&self, value: &str) -> Result<Value, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Request {
            id: String,
            source: Option<String>,
            updates: bool,
        }
        let request: Request = serde_json::from_str(value)
            .map_err(|e| invalid(&format!("Invalid source request: {e}")))?;
        self.row(&request.id)?;
        self.idle(&request.id)?;
        let source = request
            .source
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let Some(source) = &source {
            parse_source(source)?;
        }
        self.save(|p| {
            let app = p.apps.entry(request.id.clone()).or_default();
            app.source = source;
            app.updates_disabled = !request.updates;
        })?;
        self.0.outcomes.lock().unwrap().remove(&request.id);
        Ok(json!({"id": request.id}))
    }
    pub(super) fn set_release_filter(&self, value: &str) -> Result<Value, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Request {
            id: String,
            prereleases: Option<bool>,
            version_pattern: Option<String>,
        }
        let request: Request = serde_json::from_str(value)
            .map_err(|e| invalid(&format!("Invalid release filter: {e}")))?;
        self.row(&request.id)?;
        let pattern = request
            .version_pattern
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let Some(pattern) = &pattern {
            parse_pattern(pattern)?;
        }
        self.idle(&request.id)?;
        self.save(|p| {
            let app = p.apps.entry(request.id.clone()).or_default();
            app.prereleases = request.prereleases;
            app.version_pattern = pattern;
        })?;
        self.0.outcomes.lock().unwrap().remove(&request.id);
        Ok(json!({"id": request.id}))
    }
    pub(super) fn open(&self, id: &str) -> Result<Value, String> {
        let row = self.row(id)?;
        let mut child = Command::new(&row.path)
            .env("DESKTOPINTEGRATION", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Cannot open {id}: {e}"))?;
        let pid = child.id();
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(json!({"opened": id, "pid": pid}))
    }
    pub(super) fn uninstall(&self, id: &str) -> Result<Value, String> {
        let _integration = self.0.desktop_integration.lock().unwrap();
        self.idle(id)?;
        let row = self.row(id)?;
        gio::File::for_path(&row.path)
            .trash(gio::Cancellable::NONE)
            .map_err(|e| format!("Cannot move {id} to Trash: {e}"))?;
        let mut leftovers = self.remove_desktop_entries(&row.path);
        if let Some(entry) = &row.desktop {
            if let Some(icon) = field(&entry.fields, "Icon") {
                self.remove_unused_icon(icon);
            }
            refresh_desktop_database(&self.0.paths.applications);
        }
        for link in fs::read_dir(&self.0.paths.bin)
            .into_iter()
            .flatten()
            .flatten()
        {
            if fs::read_link(link.path()).is_ok_and(|target| target == row.path)
                && let Err(e) = fs::remove_file(link.path())
            {
                leftovers.push(format!("{}: {e}", link.path().display()));
            }
        }
        self.0.outcomes.lock().unwrap().remove(id);
        if self.0.prefs.lock().unwrap().apps.contains_key(id) {
            self.save(|p| {
                p.apps.remove(id);
            })?;
        }
        self.touch();
        if !leftovers.is_empty() {
            return Err(format!(
                "Moved to Trash, but could not remove: {}",
                leftovers.join(", ")
            ));
        }
        Ok(json!({"removed": id}))
    }

    pub(super) fn remove_desktop_entries(&self, path: &Path) -> Vec<String> {
        self.entries()
            .into_iter()
            .filter(|entry| entry.refers_to(path))
            .filter(|entry| {
                DesktopEntry::read(entry.file.clone()).is_some_and(|entry| entry.refers_to(path))
            })
            .filter_map(|entry| {
                fs::remove_file(&entry.file)
                    .err()
                    .map(|error| format!("{}: {error}", entry.file.display()))
            })
            .collect()
    }
    fn remove_unused_icon(&self, icon: &str) {
        if !self
            .entries()
            .iter()
            .any(|entry| field(&entry.fields, "Icon") == Some(icon))
        {
            self.remove_icon(icon);
        }
    }
    /// Only icons inside the private user folder: entries may name a system icon.
    pub(super) fn remove_icon(&self, icon: &str) {
        let icons = &self.0.paths.icons;
        let candidates = if Path::new(icon).is_absolute() {
            vec![PathBuf::from(icon)]
        } else if slug(icon) {
            ["png", "svg"]
                .iter()
                .map(|e| icons.join(format!("{icon}.{e}")))
                .collect()
        } else {
            vec![]
        };
        for path in candidates {
            if path.parent() == Some(icons) {
                let _ = fs::remove_file(path);
            }
        }
    }
}
pub(super) fn refresh_desktop_database(applications: &Path) {
    let _ = Command::new("update-desktop-database")
        .arg(applications)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}
