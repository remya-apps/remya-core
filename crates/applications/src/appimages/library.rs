use super::*;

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
        if target.exists() {
            return Err(format!(
                "{stem} is already installed; update it or move it to Trash first"
            ));
        }
        part.persist(&target).map_err(|e| e.to_string())?;
        self.write_entry(&target, &extracted, None)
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
        let paths = &self.0.paths;
        let entries = self.entries();
        let previous = launcher(&entries, path);
        let file = match previous {
            Some((file, _)) => file.clone(),
            None => {
                let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                let wanted = extracted
                    .desktop_name
                    .as_deref()
                    .map(safe_name)
                    .filter(|n| !n.is_empty() && n.ends_with(".desktop"))
                    .unwrap_or_else(|| format!("appimage-{}.desktop", safe_name(&stem)));
                // Never shadow a package launcher or another application's entry.
                let taken = |n: &str| {
                    paths.applications.join(n).exists()
                        || paths.system_applications.join(n).exists()
                };
                let name = if taken(&wanted) {
                    format!("appimage-{}.desktop", safe_name(&stem))
                } else {
                    wanted
                };
                if taken(&name) {
                    return Err(format!(
                        "Launcher {name} already belongs to another application"
                    ));
                }
                paths.applications.join(name)
            }
        };
        let empty = vec![];
        let old = previous.map_or(&empty, |(_, f)| f);
        let icon = match &extracted.icon {
            Some((data, ext)) => {
                let stem = field(&extracted.fields, "Icon")
                    .filter(|n| slug(n))
                    .map(str::to_string)
                    .unwrap_or_else(|| {
                        safe_name(&path.file_stem().unwrap_or_default().to_string_lossy())
                    });
                let target = paths.icons.join(format!("{stem}.{ext}"));
                atomic_write(&target, data, 0o644)?;
                Some(target.to_string_lossy().into_owned())
            }
            None => field(old, "Icon").map(str::to_string),
        };
        let mut fields = extracted.fields.clone();
        if let Some(version) = version {
            fields.retain(|(k, _)| k != "X-AppImage-Version");
            fields.push(("X-AppImage-Version".into(), version.into()));
        }
        let text = render_entry(&fields, old, path, icon.as_deref());
        atomic_write(&file, text.as_bytes(), 0o644)?;
        refresh_desktop_database(&paths.applications);
        Ok(())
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
        self.idle(id)?;
        let row = self.row(id)?;
        gio::File::for_path(&row.path)
            .trash(gio::Cancellable::NONE)
            .map_err(|e| format!("Cannot move {id} to Trash: {e}"))?;
        let mut leftovers = vec![];
        // The application's own handlers would point at a file that no longer exists.
        for (file, fields) in self.entries() {
            if desktop_refers(&fields, &row.path)
                && let Err(e) = fs::remove_file(&file)
            {
                leftovers.push(format!("{}: {e}", file.display()));
            }
        }
        if let Some((_, fields)) = &row.desktop {
            if let Some(icon) = field(fields, "Icon") {
                let in_use = self
                    .entries()
                    .iter()
                    .any(|(_, f)| field(f, "Icon") == Some(icon));
                if !in_use {
                    self.remove_icon(icon);
                }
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
