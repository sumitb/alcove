#[path = "integration.rs"]
pub mod integration;
use chrono::{DateTime, Local};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};
#[derive(Default, Clone, PartialEq)]
pub struct View {
    pub group: Group,
    pub recents: bool,
    pub hidden: bool,
    pub column: usize,
    pub reverse: bool,
    pub filter: String,
    pub folders: bool,
}
#[derive(Clone)]
pub struct Item {
    pub path: PathBuf,
    pub name: String,
    pub dir: bool,
    pub kind: String,
    pub size: u64,
    pub date: String,
    pub opened: Option<i64>,
    pub tags: Vec<String>,
    extra: Option<(Group, Option<String>)>,
    pub(crate) key: String,
    time: Option<std::time::SystemTime>,
}
pub fn label(p: &Path) -> String {
    p.file_name()
        .unwrap_or(p.as_os_str())
        .to_string_lossy()
        .into_owned()
}
pub fn folded_name(name: &str) -> String {
    if name.is_ascii() {
        return name.to_ascii_lowercase();
    }
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::{NSString, NSStringCompareOptions};
        let flags = NSStringCompareOptions::CaseInsensitiveSearch
            | NSStringCompareOptions::DiacriticInsensitiveSearch;
        let folded = NSString::from_str(name)
            .stringByFoldingWithOptions_locale(flags, None)
            .to_string();
        if !folded.is_empty() {
            return folded;
        }
    }
    name.to_lowercase()
}
pub fn list(path: &Path, v: &View) -> io::Result<Vec<Item>> {
    let mut items = vec![];
    let needle = folded_name(v.query());
    for entry in fs::read_dir(path)? {
        let e = entry?;
        let p = e.path();
        let name = label(&p);
        let key = name.to_lowercase();
        if (!needle.is_empty() && !matches_name(&key, &needle))
            || (!v.hidden && name.starts_with('.'))
        {
            continue;
        }
        let m = match e.metadata() {
            Ok(x) => x,
            Err(x) if x.kind() == io::ErrorKind::NotFound => continue,
            Err(x) => return Err(x),
        };
        if v.hidden || !invisible(&m) {
            items.push(make_item(p, name, key, m));
        }
    }
    Ok(sort_items(items, v))
}
pub fn invisible(m: &fs::Metadata) -> bool {
    #[cfg(target_os = "macos")]
    {
        std::os::macos::fs::MetadataExt::st_flags(m) & 0x8000 != 0
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = m;
        false
    }
}
pub fn make_item(p: PathBuf, name: String, key: String, m: fs::Metadata) -> Item {
    let app = key.ends_with(".app");
    let dir = !app && (m.is_dir() || (m.is_symlink() && p.is_dir()));
    let kind = if app {
        "Application".into()
    } else if dir {
        "Folder".into()
    } else {
        p.extension()
            .map(|s| s.to_string_lossy().to_uppercase())
            .unwrap_or("File".into())
    };
    let time = m.modified().ok();
    let tags = integration::tags(&p).unwrap_or_else(|err| {
        if err.kind() != io::ErrorKind::Unsupported {
            eprintln!("Cannot read tags for {}: {err}", p.display());
        }
        Vec::new()
    });
    Item {
        tags,
        extra: None,
        path: p,
        name,
        key,
        dir,
        kind,
        time,
        date: String::new(),
        opened: None,
        size: if dir { 0 } else { m.len() },
    }
}
pub fn matches_name(key: &str, needle: &str) -> bool {
    if key.is_ascii() {
        key.contains(needle)
    } else {
        folded_name(key).contains(needle)
    }
}
impl View {
    pub fn query(&self) -> &str {
        self.filter.trim()
    }
    fn folders_first(&self) -> bool {
        self.recents || self.group == Group::Kind || (self.column == 0 && self.folders)
    }
    pub fn needs_scan(&self, old: &Self) -> bool {
        self.hidden != old.hidden
    }
    pub fn same_order(&self, old: &Self) -> bool {
        self.group == old.group
            && self.column == old.column
            && self.reverse == old.reverse
            && self.folders_first() == old.folders_first()
    }
}
#[derive(Default, Clone, Copy, Hash, PartialEq, Eq)]
pub enum Group {
    #[default]
    None = 10,
    Name = 1,
    Kind = 2,
    Application = 3,
    Opened = 4,
    Added = 5,
    Modified = 6,
    Created = 7,
    Size = 8,
    Tags = 9,
}

pub struct Section {
    pub title: String,
    pub range: std::ops::Range<usize>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Bucket {
    Folders,
    Text(String),
    Month(std::cmp::Reverse<chrono::NaiveDate>),
    Band(usize),
    Unknown,
}
impl Group {
    fn bucket(self, item: &Item) -> Bucket {
        use chrono::Datelike;
        match self {
            Group::None => Bucket::Text(String::new()),
            Group::Name => Bucket::Text(
                item.key
                    .chars()
                    .next()
                    .unwrap_or('#')
                    .to_uppercase()
                    .collect(),
            ),
            Group::Kind if item.dir => Bucket::Folders,
            Group::Kind => Bucket::Text(item.kind.clone()),
            Group::Application if item.dir => Bucket::Folders,
            Group::Application => item
                .extra
                .as_ref()
                .and_then(|(_, v)| v.clone())
                .map(Bucket::Text)
                .unwrap_or(Bucket::Unknown),
            Group::Tags if item.tags.is_empty() => Bucket::Unknown,
            Group::Tags => {
                let mut names = item
                    .tags
                    .iter()
                    .map(|s| integration::tag_name(s))
                    .collect::<Vec<_>>();
                names.sort();
                Bucket::Text(names.join(", "))
            }
            Group::Modified | Group::Created | Group::Added | Group::Opened => {
                (if self == Group::Modified {
                    item.time
                } else {
                    item.extra
                        .as_ref()
                        .and_then(|(_, s)| s.as_ref()?.parse::<i64>().ok())
                        .and_then(|s| DateTime::from_timestamp(s, 0))
                        .map(std::time::SystemTime::from)
                })
                .and_then(|t| DateTime::<Local>::from(t).date_naive().with_day(1))
                .map(|d| Bucket::Month(std::cmp::Reverse(d)))
                .unwrap_or(Bucket::Unknown)
            }
            Group::Size if item.dir => Bucket::Unknown,
            Group::Size => Bucket::Band(
                [1_000_000, 10_000_000, 100_000_000, 1_000_000_000]
                    .partition_point(|&limit| item.size >= limit),
            ),
        }
    }
}

pub fn sections(items: &[Item], group: Group) -> Vec<Section> {
    if group == Group::None {
        return vec![Section {
            title: String::new(),
            range: 0..items.len(),
        }];
    }
    let mut out = Vec::new();
    let mut start = 0;
    while start < items.len() {
        let bucket = group.bucket(&items[start]);
        let end = start + 1 + items[start + 1..].partition_point(|e| group.bucket(e) == bucket);
        let title = match bucket {
            Bucket::Folders => "Folders".into(),
            Bucket::Text(s) => s,
            Bucket::Month(d) => d.0.format("%B %Y").to_string(),
            Bucket::Band(i) => [
                "Under 1 MB",
                "1 to <10 MB",
                "10 to <100 MB",
                "100 MB to <1 GB",
                "1 GB or more",
            ][i]
                .into(),
            Bucket::Unknown if group == Group::Size => "Unknown Size".into(),
            Bucket::Unknown if group == Group::Application => "Other".into(),
            Bucket::Unknown if group == Group::Tags => "Untagged".into(),
            Bucket::Unknown => "Unknown Date".into(),
        };
        out.push(Section {
            title,
            range: start..end,
        });
        start = end;
    }
    out
}

pub fn sort_items(mut items: Vec<Item>, v: &View) -> Vec<Item> {
    if matches!(
        v.group,
        Group::Application | Group::Opened | Group::Added | Group::Created
    ) {
        for item in &mut items {
            if item.extra.as_ref().map(|x| x.0) != Some(v.group) {
                let value = if v.group == Group::Opened && v.recents {
                    item.opened.map(|t| t.to_string())
                } else {
                    integration::metadata(&item.path, v.group)
                };
                item.extra = Some((v.group, value));
            }
        }
    }
    let folders_first = v.folders_first();
    items.sort_unstable_by(|a, b| {
        if folders_first && a.dir != b.dir {
            return b.dir.cmp(&a.dir);
        }
        let order = match v.column {
            1 => a.time.cmp(&b.time),
            2 => a.size.cmp(&b.size),
            3 => a.kind.cmp(&b.kind),
            4 => a.opened.cmp(&b.opened),
            _ => std::cmp::Ordering::Equal,
        }
        .then_with(|| a.key.cmp(&b.key));
        if v.reverse {
            order.reverse()
        } else {
            order
        }
    });
    if v.group != Group::None {
        // Stable grouping keeps the chosen sort direction inside each section.
        items.sort_by_cached_key(|item| v.group.bucket(item));
    }
    items
}
impl Item {
    pub fn modified(&mut self) -> &str {
        if self.date.is_empty() {
            self.date = self
                .time
                .map(|t| {
                    DateTime::<Local>::from(t)
                        .format("%b %d, %Y  %H:%M")
                        .to_string()
                })
                .unwrap_or_else(|| "-".into())
        }
        &self.date
    }
}
pub fn child(base: &Path, name: &str) -> io::Result<PathBuf> {
    if name.trim().is_empty() || name == "." || name == ".." || name.contains(['/', '\0']) {
        return Err(io::Error::other(
            "Choose a single file name without slashes",
        ));
    }
    Ok(base.join(name))
}
#[cfg(target_os = "macos")]
pub fn relocate(src: &Path, dst: &Path) -> io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let a = CString::new(src.as_os_str().as_bytes())?;
    let b = CString::new(dst.as_os_str().as_bytes())?;
    // RENAME_EXCL prevents a concurrent change from overwriting a destination.
    if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_EXCL) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
#[cfg(not(target_os = "macos"))]
pub fn relocate(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::other("Exclusive moves require macOS"))
}
pub fn transfer(src: &Path, folder: &Path, moving: bool) -> io::Result<()> {
    let dst = folder.join(
        src.file_name()
            .ok_or_else(|| io::Error::other("Cannot transfer the root"))?,
    );
    if moving {
        return relocate(src, &dst);
    }
    if dst.try_exists()? {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Destination already exists",
        ));
    }
    if folder.canonicalize()?.starts_with(src.canonicalize()?) {
        return Err(io::Error::other("Cannot copy a folder inside itself"));
    }
    #[cfg(target_os = "macos")]
    {
        use std::{ffi::CString, os::unix::ffi::OsStrExt};
        let a = CString::new(src.as_os_str().as_bytes())?;
        let b = CString::new(dst.as_os_str().as_bytes())?;
        // Native copy preserves extended attributes and does not follow links.
        extern "C" {
            fn copyfile(
                from: *const libc::c_char,
                to: *const libc::c_char,
                state: *mut libc::c_void,
                flags: u32,
            ) -> i32;
        }
        let flags = 0xf | (1 << 15) | (1 << 17) | (1 << 18) | (1 << 19);
        if unsafe { copyfile(a.as_ptr(), b.as_ptr(), std::ptr::null_mut(), flags) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err(io::Error::other("Native file copy requires macOS"))
    }
}
pub fn launch(p: &Path) -> io::Result<()> {
    let output = Command::new("open").arg(p).output()?;
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    Ok(())
}
