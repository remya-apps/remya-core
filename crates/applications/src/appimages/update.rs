use super::*;

impl AppImages {
    pub(super) fn start(&self, value: &str, mode: Mode, automatic: bool) -> Result<Value, String> {
        let rows = self.rows();
        let all = value == "all";
        if !all {
            let row = self.row(value)?;
            if row.source.is_none() {
                return Err(format!("Unavailable:{value} has no update source"));
            }
        }
        let ids = {
            let outcomes = self.0.outcomes.lock().unwrap();
            // A retry after a partial failure only repeats what failed.
            let fresh = |id: &str| {
                automatic
                    && outcomes.get(id).is_some_and(|o| {
                        o.error.is_none() && o.latest.is_none() && now() < o.checked_at + DAY
                    })
            };
            let mut jobs = self.0.jobs.lock().unwrap();
            let ids = rows
                .into_iter()
                .filter(|r| {
                    r.source.is_some()
                        && !jobs.contains_key(&r.id)
                        && if all {
                            !r.prefs.updates_disabled && !fresh(&r.id)
                        } else {
                            r.id == value
                        }
                })
                .map(|r| r.id)
                .collect::<Vec<_>>();
            for id in &ids {
                jobs.insert(
                    id.clone(),
                    Job {
                        status: "queued".into(),
                        ..Job::default()
                    },
                );
            }
            ids
        };
        self.touch();
        let quick = automatic || (all && mode == Mode::Check);
        let worker = self.clone();
        let started = ids.clone();
        std::thread::spawn(move || {
            let mut clean = true;
            for id in &ids {
                clean &= worker.process(id, mode, quick);
            }
            if all && (clean || (!automatic && worker.limited_until().is_none())) {
                let _ = worker.save(|p| p.last_check = now());
            }
        });
        Ok(json!({"started": started}))
    }
    pub(super) fn set_job(&self, id: &str, change: impl FnOnce(&mut Job)) {
        if let Some(job) = self.0.jobs.lock().unwrap().get_mut(id) {
            change(job);
        }
        self.touch();
    }
    pub(super) fn cancel_flag(&self, id: &str) -> Arc<AtomicBool> {
        self.0
            .jobs
            .lock()
            .unwrap()
            .get(id)
            .map(|j| j.cancel.clone())
            .unwrap_or_default()
    }
    /// Returns false when the attempt failed, so automatic checks retry sooner.
    pub(super) fn process(&self, id: &str, mode: Mode, quick: bool) -> bool {
        let result = self.check_and_update(id, mode, quick);
        self.0.jobs.lock().unwrap().remove(id);
        let ok = result.is_ok();
        let mut outcomes = self.0.outcomes.lock().unwrap();
        let outcome = outcomes.entry(id.into()).or_default();
        match result {
            Ok(latest) => {
                *outcome = Outcome {
                    latest,
                    checked_at: now(),
                    error: None,
                };
            }
            Err(error) if error == "Cancelled" || error == LIMITED => outcome.error = None,
            Err(error) => outcome.error = Some(error),
        }
        drop(outcomes);
        self.touch();
        ok
    }
    /// `quick` trusts a matching release tag instead of comparing checksums, which spares API quota.
    pub(super) fn check_and_update(
        &self,
        id: &str,
        mode: Mode,
        quick: bool,
    ) -> Result<Option<Remote>, String> {
        if self.cancel_flag(id).load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let plain = |e: String| e.replace("InvalidArgument:", "");
        let row = self.row(id).map_err(plain)?;
        let source = row.source.as_ref().ok_or("No update source")?;
        self.set_job(id, |j| j.status = "checking".into());
        let filter = row.filter().map_err(plain)?;
        let source = parse_source(&source.0).map_err(plain)?;
        if let Source::Github {
            owner, repo, tag, ..
        } = &source
            && quick
            && rolling(tag)
            && !filter.prereleases
            && filter.pattern.is_none()
            && let Some(installed) = row.version()
            && latest_tag(owner, repo).is_some_and(|t| t.trim_start_matches('v') == installed)
        {
            return Ok(None);
        }
        let remote = resolve(self, &source, &filter)?;
        if is_current(&remote, &row.path)? || would_downgrade(&remote, &filter, row.version()) {
            return Ok(None);
        }
        if mode == Mode::Check {
            return Ok(Some(remote));
        }
        let part = self.0.paths.dir.join(format!(".{id}.part"));
        let result = self.download(id, &remote, &row.path, &part).and_then(|_| {
            if !is_appimage(&part) {
                return Err(
                    "The download is not an AppImage; the installed version was kept".into(),
                );
            }
            if let Some((tool, digest)) = &remote.digest
                && hash(tool, &part)? != *digest
            {
                return Err(
                    "The download failed checksum verification; the installed version was kept"
                        .into(),
                );
            }
            fs::set_permissions(&part, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())
        });
        if let Err(error) = result {
            let _ = fs::remove_file(&part);
            return Err(error);
        }
        self.set_job(id, |j| j.status = "installing".into());
        // Rename keeps the path stable: launchers, command links and running copies stay valid.
        fs::rename(&part, &row.path).map_err(|e| e.to_string())?;
        self.integrate(&row.path, remote.version.as_deref())
            .map_err(|e| format!("Updated, but the launcher was not refreshed: {e}"))?;
        Ok(None)
    }
    /// A delta when the release publishes one; a damaged delta falls back to the whole file.
    pub(super) fn download(
        &self,
        id: &str,
        remote: &Remote,
        seed: &Path,
        part: &Path,
    ) -> Result<(), String> {
        self.set_job(id, |j| j.total = remote.size);
        let cancel = self.cancel_flag(id);
        let delta = remote
            .zsync
            .as_ref()
            .map(|url| self.delta(id, url, seed, part, &cancel));
        match (delta, &remote.url) {
            (Some(Ok(())), _) => Ok(()),
            (Some(Err(e)), None) => Err(e),
            (Some(Err(e)), _) if e == "Cancelled" => Err(e),
            (_, Some(url)) => self.whole(id, url, remote.size, part, &cancel),
            (None, None) => Err("The release has no download".into()),
        }
    }
    pub(super) fn delta(
        &self,
        id: &str,
        url: &str,
        seed: &Path,
        part: &Path,
        cancel: &Arc<AtomicBool>,
    ) -> Result<(), String> {
        let failed = |e: zsync_rs::assembly::AssemblyError| {
            if cancel.load(Ordering::Relaxed) {
                "Cancelled".to_string()
            } else {
                format!("Delta update failed: {e}")
            }
        };
        let mut assembly = zsync_rs::ZsyncAssembly::from_url_with_client(
            url,
            part,
            zsync_rs::http::HttpClient::with_agent(agent()),
        )
        .map_err(failed)?;
        assembly.set_abort_flag(cancel.clone());
        let worker = self.clone();
        let job = id.to_string();
        assembly.set_scan_progress_callback(move |done, total| {
            worker.set_job(&job, |j| {
                j.status = "comparing".into();
                (j.bytes, j.total) = (done, total);
            });
        });
        let worker = self.clone();
        let job = id.to_string();
        let meter = Mutex::new(Meter::new());
        assembly.set_progress_callback(move |done, total| {
            let speed = meter.lock().unwrap().sample(done);
            worker.set_job(&job, |j| {
                j.status = "downloading".into();
                (j.bytes, j.total) = (done, total);
                j.speed = speed.unwrap_or(j.speed);
            });
        });
        assembly.submit_source_file(seed).map_err(failed)?;
        assembly.submit_self_referential().map_err(failed)?;
        while assembly.download_missing_blocks().map_err(failed)? > 0 {}
        assembly.complete().map_err(failed)
    }
    pub(super) fn whole(
        &self,
        id: &str,
        url: &str,
        size: u64,
        part: &Path,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        let response = agent()
            .get(url)
            .call()
            .map_err(|e| format!("Download failed: {e}"))?;
        let mut reader = response.into_body().into_reader().take(size + 1);
        let mut file = fs::File::create(part).map_err(|e| e.to_string())?;
        let mut buffer = vec![0; 1 << 18];
        let mut bytes = 0;
        let mut meter = Meter::new();
        self.set_job(id, |j| j.status = "downloading".into());
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err("Cancelled".into());
            }
            let read = reader
                .read(&mut buffer)
                .map_err(|e| format!("Download failed: {e}"))?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read]).map_err(|e| e.to_string())?;
            bytes += read as u64;
            let speed = meter.sample(bytes);
            self.set_job(id, |j| {
                j.bytes = bytes;
                j.speed = speed.unwrap_or(j.speed);
            });
        }
        if bytes != size {
            return Err(format!("Download ended at {bytes} of {size} bytes"));
        }
        file.sync_all().map_err(|e| e.to_string())
    }
    pub(super) fn cancel(&self, id: &str) -> Result<Value, String> {
        let mut jobs = self.0.jobs.lock().unwrap();
        let job = jobs
            .get_mut(id)
            .ok_or_else(|| invalid("Nothing to cancel"))?;
        job.cancel.store(true, Ordering::Relaxed);
        drop(jobs);
        self.touch();
        Ok(json!({"cancelling": id}))
    }
}
/// Keeps a newer build, such as a manually installed pre-release, until a release catches up.
/// A version pattern is an explicit choice and may move to an older release.
pub(super) fn would_downgrade(remote: &Remote, filter: &Filter, installed: Option<&str>) -> bool {
    filter.pattern.is_none()
        && matches!((&remote.version, installed), (Some(r), Some(i)) if older(r, i))
}
/// Bytes per second, refreshed about once a second.
pub(super) struct Meter {
    mark: Instant,
    bytes: u64,
}
impl Meter {
    pub(super) fn new() -> Self {
        Self {
            mark: Instant::now(),
            bytes: 0,
        }
    }
    pub(super) fn sample(&mut self, bytes: u64) -> Option<u64> {
        let elapsed = self.mark.elapsed().as_secs_f64();
        if elapsed < 1.0 {
            return None;
        }
        let speed = (bytes.saturating_sub(self.bytes) as f64 / elapsed) as u64;
        (self.mark, self.bytes) = (Instant::now(), bytes);
        Some(speed)
    }
}
