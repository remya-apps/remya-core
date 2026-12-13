//! Writing the owned Lua file and saved copy, confirmed against live Hyprland state.
use super::*;

impl<H: Hypr> Input<H> {
    /// Store verified live preferences without editing either Hyprland file.
    pub(crate) fn adopt_observed(&mut self, approximate: &BTreeSet<&str>) -> Result<(), String> {
        let Some(saved) = &self.saved else {
            return Ok(());
        };
        let mut next = saved.clone();
        for opt in self.group.options {
            let value = &self.observed.options[opt.id];
            if next.options.get(opt.id).is_none_or(|old| !same(old, value))
                && !approximate.contains(opt.id)
                && opt.accepts_readback(value)
            {
                next.options.insert(opt.id.to_owned(), value.clone());
            }
        }
        if let Some(file) = &self.observed.file
            && file.rules != saved.rules
            && rules::verifies_workspace_rules(
                &file.rules,
                &saved.rules,
                &self.observed.workspace_rules,
            )
        {
            next.rules.clone_from(&file.rules);
        }
        if next != *saved {
            self.save(&next)?;
            self.saved = Some(next);
        }
        Ok(())
    }

    pub(crate) fn current(&mut self) -> Result<(Saved, File), String> {
        self.refresh()?;
        if let Some(reason) = &self.write_blocked {
            return Err(reason.clone());
        }
        if !self.conflicts().is_empty() {
            return Err(format!(
                "Resolve the {} settings conflict first",
                self.group.name
            ));
        }
        let saved = self
            .saved
            .clone()
            .ok_or(format!("{} settings are not initialized", self.group.name))?;
        Ok((saved, self.observed.file.clone().unwrap_or_default()))
    }

    fn wait<T>(&self, mut check: impl FnMut() -> Result<Option<T>, String>) -> Result<T, String> {
        let started = Instant::now();
        loop {
            if let Some(value) = check()? {
                return Ok(value);
            }
            if started.elapsed() > Duration::from_secs(3) {
                return Err(format!(
                    "Hyprland did not load the changed {} configuration",
                    self.group.name
                ));
            }
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// Persists `next`, applying option changes live first so Hyprland validates them.
    pub(crate) fn write(&mut self, next: Saved, mut owned: File) -> Result<(), String> {
        let live = self.observed.options.clone();
        let changed: Vec<_> = self
            .group
            .options
            .iter()
            .filter(|o| match (next.options.get(o.id), live.get(o.id)) {
                (Some(a), Some(b)) => !same(a, b),
                _ => false,
            })
            .collect();
        for opt in &changed {
            self.hypr
                .eval(&config::option_line(opt, &next.options[opt.id]))?;
            owned
                .options
                .insert(opt.id.into(), next.options[opt.id].clone());
        }
        // Binds and rules load only through a configuration reload.
        let explicit = owned.env != next.env || owned.window_rules != next.window_rules;
        let reload = (owned.disabled != next.disabled
            || owned.shortcuts != next.shortcuts
            || owned.rules != next.rules
            || explicit)
            .then(|| owned.rules.clone());
        owned.disabled = next.disabled.clone();
        owned.shortcuts = next.shortcuts.clone();
        owned.rules = next.rules.clone();
        owned.env = next.env.clone();
        owned.window_rules = next.window_rules.clone();
        let result = (|| {
            let options = self.read_options()?;
            for opt in &changed {
                if !same(&options.values[opt.id], &next.options[opt.id]) {
                    return Err(format!("Hyprland did not apply {}", opt.name));
                }
            }
            self.write_files(&owned, reload.as_deref(), &next, explicit)
        })();
        if let Err(message) = result {
            // Leave the compositor as it was; the files were restored by `write_files`.
            for opt in &changed {
                let _ = self.hypr.eval(&config::option_line(opt, &live[opt.id]));
            }
            return Err(message);
        }
        self.save(&next)?;
        self.saved = Some(next);
        Ok(())
    }

    /// `reload` holds the rules the file had before, when binds or rules changed.
    /// `explicit` reloads even with autoreload on, so configuration errors from
    /// window rules and environment lines are reported before the write is kept.
    pub(crate) fn write_files(
        &self,
        owned: &File,
        reload: Option<&[WorkspaceRule]>,
        next: &Saved,
        explicit: bool,
    ) -> Result<(), String> {
        let main = fs::read_to_string(self.main_path())
            .map_err(|e| format!("{}: {e}", self.main_path().display()))?;
        let block = config::with_block(self.group, &main)?;
        let text = config::render(self.group, owned);
        if config::parse(self.group, &text).as_ref() != Ok(owned) {
            return Err("Refusing to write settings that do not read back".into());
        }
        let path = self.file_path();
        let before = fs::read(&path).ok();
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        atomic_write(&path, text.as_bytes())?;
        let applied = (|| {
            // The require must exist before Hyprland reloads, or the file is ignored.
            if let Some(main) = &block {
                atomic_write(&self.main_path(), main.as_bytes())?;
            }
            if let Some(before) = reload {
                if !self.observed.autoreload || explicit {
                    self.hypr.request(&["reload"])?;
                }
                let list = |what| {
                    self.hypr
                        .json(what)
                        .map(|v| v.as_array().cloned().unwrap_or_default())
                };
                self.wait(|| {
                    let binds = !self.group.shortcuts || self.binds_match(next, &list("binds")?);
                    let rules = !self.group.rules
                        || rules_match(&next.rules, before, &list("workspacerules")?);
                    Ok((binds && rules).then_some(()))
                })?;
                if explicit {
                    self.config_errors()?;
                }
            }
            Ok(())
        })();
        if let Err(message) = applied {
            match before {
                Some(bytes) => atomic_write(&path, &bytes)?,
                None => fs::remove_file(&path).map_err(|e| e.to_string())?,
            }
            if block.is_some() {
                atomic_write(&self.main_path(), main.as_bytes())?;
            }
            return Err(message);
        }
        Ok(())
    }

    /// Fails when Hyprland reports an error in a Settings-owned file.
    /// shortcut: matched by file name in the message; check the line numbers if Hyprland
    /// ever reports errors for Settings files without naming them.
    fn config_errors(&self) -> Result<(), String> {
        let errors = self.hypr.json("configerrors")?;
        let own: Vec<&str> = errors
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|e| e.contains("remya-settings"))
            .collect();
        match own.is_empty() {
            true => Ok(()),
            false => Err(format!("Hyprland rejected the change: {}", own.join("; "))),
        }
    }
}
