use super::*;

/// ELF magic plus the type 2 AppImage marker at offset 8.
pub(super) fn is_appimage(path: &Path) -> bool {
    let mut head = [0u8; 11];
    fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && head[..4] == *b"\x7fELF"
        && head[8..11] == *b"AI\x02"
}
/// Recognize launchers for images in the same library the AppImages feature manages.
pub(crate) fn managed_launcher(exec: &str, directory: &Path) -> Option<PathBuf> {
    let args = gio::glib::shell_parse_argv(exec).ok()?;
    let mut args = args.iter();
    let first = args.next()?;
    let executable = if Path::new(first).file_name()? == "env" {
        args.find(|arg| !arg.to_string_lossy().contains('='))?
    } else {
        first
    };
    let path = PathBuf::from(executable);
    (path.is_absolute()
        && path.parent() == Some(directory)
        && path.file_name()?.to_str().is_some_and(valid_id)
        && path.is_file()
        && is_appimage(&path))
    .then_some(path)
}

/// Section headers of a 64-bit little-endian ELF runtime, and where the runtime ends.
pub(super) type Sections = Vec<(Vec<u8>, u64, u64)>;
pub(super) fn elf_sections(file: &mut fs::File) -> Option<(Sections, u64)> {
    let length = file.metadata().ok()?.len();
    let mut head = [0u8; 64];
    file.seek(SeekFrom::Start(0)).ok()?;
    file.read_exact(&mut head).ok()?;
    if head[..4] != *b"\x7fELF" || head[4] != 2 || head[5] != 1 {
        return None;
    }
    let u64_at = |b: &[u8], at: usize| u64::from_le_bytes(b[at..at + 8].try_into().unwrap());
    let u16_at = |at: usize| u16::from_le_bytes(head[at..at + 2].try_into().unwrap()) as usize;
    let (offset, count, names) = (u64_at(&head, 40), u16_at(60), u16_at(62));
    if count == 0 || names >= count || u16_at(58) != 64 {
        return None;
    }
    let mut read = |at: u64, size: u64| -> Option<Vec<u8>> {
        if size > 1 << 20 || at.checked_add(size)? > length {
            return None;
        }
        let mut data = vec![0; size as usize];
        file.seek(SeekFrom::Start(at)).ok()?;
        file.read_exact(&mut data).ok()?;
        Some(data)
    };
    let table = read(offset, count as u64 * 64)?;
    let strings = read(
        u64_at(&table, names * 64 + 24),
        u64_at(&table, names * 64 + 32),
    )?;
    let mut end = offset + count as u64 * 64;
    let mut sections = vec![];
    for section in table.as_chunks::<64>().0 {
        let name = u32::from_le_bytes(section[..4].try_into().unwrap()) as usize;
        let name = strings.get(name..)?.split(|b| *b == 0).next()?.to_vec();
        let (at, size) = (u64_at(section, 24), u64_at(section, 32));
        // SHT_NOBITS occupies no file space.
        if u32::from_le_bytes(section[4..8].try_into().unwrap()) != 8 {
            end = end.max(at.checked_add(size)?);
        }
        sections.push((name, at, size));
    }
    Some((sections, end))
}
pub(super) fn embedded_update_info(path: &Path) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let (sections, _) = elf_sections(&mut file)?;
    let (_, at, size) = sections.into_iter().find(|(n, ..)| n == b".upd_info")?;
    if size > 4096 {
        return None;
    }
    let mut data = vec![0; size as usize];
    file.seek(SeekFrom::Start(at)).ok()?;
    file.read_exact(&mut data).ok()?;
    let text = std::str::from_utf8(data.split(|b| *b == 0).next()?)
        .ok()?
        .trim();
    (!text.is_empty()).then(|| text.to_string())
}

pub(super) struct Extracted {
    pub(super) fields: Vec<(String, String)>,
    pub(super) desktop_name: Option<String>,
    pub(super) icon: Option<(Vec<u8>, &'static str)>,
}
/// Lexical resolution inside the payload; links can never leave its root.
pub(super) fn payload_path(base: &Path, link: &Path) -> PathBuf {
    let mut path = if link.is_absolute() {
        PathBuf::from("/")
    } else {
        base.parent().unwrap_or(Path::new("/")).to_path_buf()
    };
    for part in link.components() {
        match part {
            std::path::Component::Normal(part) => path.push(part),
            std::path::Component::ParentDir => {
                path.pop();
            }
            _ => {}
        }
    }
    path
}
pub(super) fn extract(image: &Path) -> Result<Extracted, String> {
    let unreadable = |e: &dyn std::fmt::Display| format!("Cannot read the AppImage: {e}");
    let mut file = fs::File::open(image).map_err(|e| unreadable(&e))?;
    let (_, offset) = elf_sections(&mut file).ok_or("Not a 64-bit little-endian AppImage")?;
    let mut magic = [0u8; 4];
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| unreadable(&e))?;
    // shortcut: SquashFS payloads only; DwarFS images need a reader if one is ever installed.
    if file.read_exact(&mut magic).is_err() || magic != *b"hsqs" {
        return Err("Only SquashFS AppImages are supported".into());
    }
    let reader = FilesystemReader::from_reader_with_offset(BufReader::new(file), offset)
        .map_err(|e| unreadable(&e))?;
    let nodes = reader
        .files()
        .map(|n| (n.fullpath.clone(), n))
        .collect::<BTreeMap<_, &Node<SquashfsFileReader>>>();
    let read = |path: &str, limit: usize| -> Option<Vec<u8>> {
        let mut path = PathBuf::from(path);
        for _ in 0..8 {
            match &nodes.get(&path)?.inner {
                InnerNode::Symlink(link) => path = payload_path(&path, &link.link),
                InnerNode::File(file) if file.file_len() <= limit => {
                    let mut data = Vec::with_capacity(file.file_len());
                    reader.file(file).reader().read_to_end(&mut data).ok()?;
                    return Some(data);
                }
                _ => return None,
            }
        }
        None
    };
    let desktop_name = nodes
        .keys()
        .filter(|p| p.parent() == Some(Path::new("/")))
        .filter_map(|p| p.file_name()?.to_str())
        .find(|n| n.ends_with(".desktop"))
        .map(str::to_string);
    let fields = desktop_name
        .as_ref()
        .and_then(|n| read(&format!("/{n}"), 1 << 20))
        .map_or(vec![], |d| desktop_fields(&String::from_utf8_lossy(&d)));
    const ICON_LIMIT: usize = 16 << 20;
    let named = field(&fields, "Icon").filter(|n| slug(n)).and_then(|name| {
        ["svg", "png"]
            .into_iter()
            .find_map(|ext| Some((read(&format!("/{name}.{ext}"), ICON_LIMIT)?, ext)))
    });
    let icon = named.or_else(|| {
        read("/.DirIcon", ICON_LIMIT)
            .filter(|d| d.starts_with(b"\x89PNG"))
            .map(|d| (d, "png"))
    });
    Ok(Extracted {
        fields,
        desktop_name,
        icon,
    })
}
