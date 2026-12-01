use super::*;
use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

mod cleanup_tests;
mod disk_tests;
mod packages_tests;
mod scan_tests;
mod service_tests;

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "remya-storage-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn roots(&self) -> scan::Roots {
        scan::Roots {
            home: self.0.clone(),
            cache: self.0.join(".cache"),
            trash: self.0.join(".local/share/Trash"),
            folders: vec![
                ("documents", "Documents", self.0.join("Documents")),
                ("downloads", "Downloads", self.0.join("Downloads")),
            ],
        }
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn file(path: &Path, text: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}
#[derive(Default)]
struct FakeTrash {
    items: Mutex<Vec<cleanup::TrashEntry>>,
    moved: Mutex<Vec<PathBuf>>,
    lists: AtomicU64,
    purges: Mutex<Vec<Vec<String>>>,
    fail_purge: bool,
    broken: u64,
    fail_list: bool,
}
impl Trash for FakeTrash {
    fn list(&self) -> Result<cleanup::TrashListing, String> {
        self.lists.fetch_add(1, Ordering::Relaxed);
        if self.fail_list {
            return Err("Cannot list trash".into());
        }
        Ok(cleanup::TrashListing {
            items: self.items.lock().unwrap().clone(),
            broken: self.broken,
        })
    }
    fn purge(&self, entries: &[cleanup::TrashEntry]) -> Result<(), String> {
        self.purges.lock().unwrap().push(
            entries
                .iter()
                .map(|entry| entry.item.id.to_string_lossy().into_owned())
                .collect(),
        );
        if self.fail_purge {
            return Err("Cannot purge trash".into());
        }
        let ids = entries
            .iter()
            .map(|entry| &entry.item.id)
            .collect::<std::collections::HashSet<_>>();
        self.items
            .lock()
            .unwrap()
            .retain(|entry| !ids.contains(&entry.item.id));
        Ok(())
    }
    fn move_files(&self, paths: &[PathBuf]) -> Result<(), String> {
        for path in paths {
            self.moved.lock().unwrap().push(path.clone());
            let target = path.with_extension("trashed");
            fs::rename(path, target).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}
fn trash_entry(id: &str, deleted: i64, bytes: u64) -> cleanup::TrashEntry {
    cleanup::TrashEntry {
        item: trash::TrashItem {
            id: id.into(),
            name: id.into(),
            original_parent: PathBuf::from("/fake-trash"),
            time_deleted: deleted,
        },
        bytes,
    }
}
#[derive(Default)]
struct FakeDisks {
    objects: Mutex<disks::Objects>,
    calls: Mutex<Vec<String>>,
}
impl Disks for FakeDisks {
    fn objects(&self) -> Result<disks::Objects, String> {
        Ok(self.objects.lock().unwrap().clone())
    }
    fn call(
        &self,
        path: &str,
        interface: &str,
        method: &str,
        label: Option<&str>,
    ) -> Result<(), String> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("{interface}.{method}"));
        if method == "Mount" || method == "Unmount" {
            self.objects
                .lock()
                .unwrap()
                .get_mut(path)
                .unwrap()
                .get_mut("org.freedesktop.UDisks2.Filesystem")
                .unwrap()
                .insert(
                    "MountPoints".into(),
                    if method == "Mount" {
                        json!(["/remya-test-unmounted-path"])
                    } else {
                        json!([])
                    },
                );
        }
        if method == "SetLabel" {
            self.objects
                .lock()
                .unwrap()
                .get_mut(path)
                .unwrap()
                .get_mut("org.freedesktop.UDisks2.Block")
                .unwrap()
                .insert("IdLabel".into(), json!(label.unwrap()));
        }
        Ok(())
    }
    fn open(&self, _: &Path) -> Result<(), String> {
        Ok(())
    }
}
fn objects() -> disks::Objects {
    serde_json::from_value(json!({
    "/drive":{"org.freedesktop.UDisks2.Drive":{"Model":"Test SSD","Size":1000,"ConnectionBus":"usb","Ejectable":true,"CanPowerOff":true}},
    "/part":{"org.freedesktop.UDisks2.Block":{"Drive":"/drive","IdType":"crypto_LUKS","Size":500},"org.freedesktop.UDisks2.Encrypted":{"CleartextDevice":"/clear"},"org.freedesktop.UDisks2.Partition":{"Offset":100,"Number":1}},
    "/clear":{"org.freedesktop.UDisks2.Block":{"CryptoBackingDevice":"/part","IdType":"ext4","IdLabel":"Data","Device":[47,100,101,118,47,100,109,45,48,0]},"org.freedesktop.UDisks2.Filesystem":{"MountPoints":[[47,0]]}},
    "/ignored":{"org.freedesktop.UDisks2.Block":{"Drive":"/drive","HintIgnore":true,"Size":1},"org.freedesktop.UDisks2.Filesystem":{}},
    "/swap":{"org.freedesktop.UDisks2.Block":{"Drive":"/drive","IdType":"swap","Size":10}},
    "/zram":{"org.freedesktop.UDisks2.Block":{"Drive":"/drive","IdType":"ext4","Device":[47,100,101,118,47,122,114,97,109,48,0]},"org.freedesktop.UDisks2.Filesystem":{}}
})).unwrap()
}
#[derive(Default)]
struct FakeProcess {
    calls: Mutex<Vec<(String, Vec<String>)>>,
    locked: bool,
    removed: Mutex<bool>,
    cache_dir: Option<PathBuf>,
    orphan_names: Option<&'static str>,
    remaining_orphan_names: String,
}
impl Process for FakeProcess {
    fn run(&self, program: &str, args: &[&str]) -> Result<String, String> {
        self.calls
            .lock()
            .unwrap()
            .push((program.into(), args.iter().map(|s| s.to_string()).collect()));
        if program == "/usr/bin/paccache" {
            return Ok("finished dry run: 1 candidates (disk space saved: 1 KiB)".into());
        }
        match args {
            ["CacheDir"] => Ok(self.cache_dir.as_ref().unwrap().to_string_lossy().into()),
            ["-R", "--noconfirm", "--", "orphan"] => {
                *self.removed.lock().unwrap() = true;
                Ok(String::new())
            }
            ["-Qdtq"] if *self.removed.lock().unwrap() => Ok(self.remaining_orphan_names.clone()),
            ["-Qdtq"] => Ok(self.orphan_names.unwrap_or("orphan\n").into()),
            ["-Qi", "--", "orphan"] => {
                Ok("Name : orphan\nVersion : 1.0-1\nInstalled Size : 1.5 MiB\n".into())
            }
            ["-Qi", "--", names @ ..] => Ok(names
                .iter()
                .map(|name| format!("Name : {name}\nVersion : 1.0-1\nInstalled Size : 1.5 MiB\n"))
                .collect::<Vec<_>>()
                .join("\n")),
            _ => Ok(String::new()),
        }
    }
    fn exists(&self, _: &str) -> bool {
        self.cache_dir.is_some()
    }
    fn locked(&self) -> bool {
        self.locked
    }
}
