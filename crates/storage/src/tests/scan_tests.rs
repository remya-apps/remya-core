use super::*;

#[test]
fn scan_counts_allocated_blocks_hardlinks_hidden_files_and_categories() {
    let t = Temp::new();
    let roots = t.roots();
    file(&roots.home.join("Documents/a"), &vec![1; 8192]);
    fs::hard_link(
        roots.home.join("Documents/a"),
        roots.home.join("Documents/b"),
    )
    .unwrap();
    file(&roots.cache.join("app/a"), &vec![1; 4096]);
    file(&roots.home.join(".secret"), b"hidden");
    symlink("/", roots.home.join("outside")).unwrap();
    let result = scan::scan(&roots, |_| {});
    let docs = result
        .categories
        .iter()
        .find(|c| c.id == "documents")
        .unwrap();
    let allocated = fs::metadata(roots.home.join("Documents/a"))
        .unwrap()
        .blocks()
        * 512;
    assert_eq!(
        docs.bytes,
        allocated + fs::metadata(roots.home.join("Documents")).unwrap().blocks() * 512
    );
    assert_eq!(result.progress.files, 3);
    assert_eq!(result.cache.len(), 1);
    assert_eq!(result.cache[0].name, "app");
    assert!(result.error.is_none());
    assert!(result.scanned_at.is_some());
}
#[test]
fn large_files_keep_only_the_largest_thirty() {
    let mut scan = scan::Scan::default();
    for n in 0..33 {
        scan.add_large(scan::LargeFile {
            path: PathBuf::from(format!("/home/large-{n:02}")),
            bytes: 100_000_000 + n,
            modified: 0,
        });
    }
    assert_eq!(scan.large.len(), 30);
    assert_eq!(scan.large[0].bytes, 100_000_032);
    assert_eq!(scan.large.last().unwrap().bytes, 100_000_003);
}
#[test]
fn unreadable_directory_is_skipped() {
    let t = Temp::new();
    let dir = t.0.join("denied");
    fs::create_dir(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o0)).unwrap();
    let result = scan::scan(&t.roots(), |_| {});
    // Root bypasses mode bits; the same walk error path is exercised on missing HOME below.
    if fs::read_dir(&dir).is_err() {
        assert!(result.skipped > 0);
    }
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    let mut roots = t.roots();
    roots.home = t.0.join("missing");
    let result = scan::scan(&roots, |_| {});
    assert!(result.skipped > 0);
    assert!(result.error.is_some());
}

#[test]
fn external_cache_is_measured_without_adding_it_to_home_usage() {
    let home = Temp::new();
    let external = Temp::new();
    let mut roots = home.roots();
    roots.cache = external.0.join("cache");
    file(&roots.cache.join("app/data"), &vec![1; 4096]);
    let result = scan::scan(&roots, |_| {});
    assert_eq!(result.cache.len(), 1);
    assert!(result.cache[0].bytes >= 4096);
    assert_eq!(
        result
            .categories
            .iter()
            .find(|c| c.id == "cache")
            .unwrap()
            .bytes,
        0
    );
}

#[test]
fn large_files_use_allocated_size_and_hide_internal_directories_without_losing_usage() {
    let t = Temp::new();
    let mut roots = t.roots();
    roots.cache.push("");
    roots.folders[0].2.push("");
    file(&roots.cache.join("app/data"), b"cache");
    let sparse = fs::File::create(t.0.join("Docker.raw")).unwrap();
    sparse.set_len(412_000_000_000).unwrap();
    for name in [
        "Downloads/visible",
        ".docker/internal",
        "Documents/.nested/internal",
    ] {
        let path = t.0.join(name);
        file(&path, b"");
        let file = fs::File::options().write(true).open(path).unwrap();
        rustix::fs::fallocate(&file, rustix::fs::FallocateFlags::empty(), 0, 100_000_000).unwrap();
    }
    symlink(t.0.join("Downloads/visible"), t.0.join("linked-large")).unwrap();
    let result = scan::scan(&roots, |_| {});
    assert_eq!(result.large.len(), 1);
    assert_eq!(result.large[0].path, t.0.join("Downloads/visible"));
    assert_eq!(
        result.large[0].bytes,
        fs::metadata(&result.large[0].path).unwrap().blocks() * 512
    );
    assert!(
        result
            .categories
            .iter()
            .find(|c| c.id == "home-other")
            .unwrap()
            .bytes
            >= 100_000_000
    );
    assert!(
        result
            .categories
            .iter()
            .find(|c| c.id == "documents")
            .unwrap()
            .bytes
            >= 100_000_000
    );
    for category in result.categories {
        if let Some(path) = category.path {
            assert!(path.is_absolute());
            assert!(!path.as_os_str().as_encoded_bytes().ends_with(b"/"));
        }
    }
}
