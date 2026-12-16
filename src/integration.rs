use super::*;
use std::{
    ffi::{CStr, CString},
    os::unix::ffi::{OsStrExt, OsStringExt},
};
const TAGS: &str = "com.apple.metadata:_kMDItemUserTags";
extern "C" {
    fn alcove_tab_target() -> *mut libc::c_char;
    fn alcove_search_scope(last: bool) -> u32;
    fn alcove_airdrop(paths: *const *const libc::c_char, count: usize) -> bool;
    fn alcove_group(path: *const libc::c_char, mode: i32) -> *mut libc::c_char;
    fn alcove_preview(path: *const libc::c_char, edge: usize, len: *mut usize) -> *mut u8;
}
pub fn search_folder_only(session: Option<bool>) -> bool {
    resolve_scope(session, |last| {
        unsafe { alcove_search_scope(last) }.to_be_bytes()
    })
}
fn resolve_scope(session: Option<bool>, read: impl Fn(bool) -> [u8; 4]) -> bool {
    match &read(false) {
        b"SCcf" => true,
        b"SCsp" => session.unwrap_or_else(|| &read(true) != b"SCev"),
        _ => false,
    }
}
#[test]
fn previous_scope_only_applies_when_requested() {
    assert!(!resolve_scope(Some(true), |_| *b"SCev"));
    assert!(resolve_scope(Some(false), |_| *b"SCcf"));
    assert!(resolve_scope(None, |last| if last {
        [0; 4]
    } else {
        *b"SCsp"
    }));
    assert!(!resolve_scope(None, |last| if last {
        *b"SCev"
    } else {
        *b"SCsp"
    }));
    assert!(resolve_scope(Some(true), |last| if last {
        *b"SCev"
    } else {
        *b"SCsp"
    }));
}
pub fn tab_target(home: &Path) -> PathBuf {
    // Copy the file-system bytes before releasing the bridge's strdup allocation.
    let path = unsafe {
        let raw = alcove_tab_target();
        if raw.is_null() {
            None
        } else {
            let bytes = CStr::from_ptr(raw).to_bytes().to_vec();
            libc::free(raw.cast());
            Some(PathBuf::from(std::ffi::OsString::from_vec(bytes)))
        }
    };
    path.filter(|p| p.is_absolute() && p.is_dir())
        .unwrap_or_else(|| {
            if home.is_dir() {
                home.to_owned()
            } else {
                PathBuf::from("/")
            }
        })
}
pub fn share(paths: Vec<PathBuf>) -> io::Result<()> {
    let names = paths
        .iter()
        .map(|p| CString::new(p.as_os_str().as_bytes()))
        .collect::<Result<Vec<_>, _>>()?;
    let ptrs = names.iter().map(|s| s.as_ptr()).collect::<Vec<_>>();
    // The main-thread service copies URLs before returning.
    if unsafe { alcove_airdrop(ptrs.as_ptr(), ptrs.len()) } {
        Ok(())
    } else {
        Err(io::Error::other(
            "AirDrop is unavailable for this selection",
        ))
    }
}
pub(super) fn metadata(path: &Path, group: Group) -> Option<String> {
    let p = CString::new(path.as_os_str().as_bytes()).ok()?;
    // The bridge returns a strdup-owned string, or null for missing metadata.
    unsafe {
        let s = alcove_group(p.as_ptr(), group as i32);
        if s.is_null() {
            return None;
        }
        let result = CStr::from_ptr(s).to_string_lossy().into_owned();
        libc::free(s.cast());
        Some(result)
    }
}
pub fn preview(path: &Path, edge: usize) -> Option<image::RgbaImage> {
    let p = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut len = 0;
    // The bridge allocates exactly len bytes and transfers ownership here.
    unsafe {
        let bytes = alcove_preview(p.as_ptr(), edge, &mut len);
        if bytes.is_null() {
            return None;
        }
        let decoded = image::load_from_memory(std::slice::from_raw_parts(bytes, len));
        libc::free(bytes.cast());
        decoded.ok().map(|i| i.into_rgba8())
    }
}
pub fn tags(path: &Path) -> io::Result<Vec<String>> {
    match xattr::get(path, TAGS)? {
        None => Ok(Vec::new()),
        Some(bytes) => plist::from_bytes(&bytes).map_err(io::Error::other),
    }
}
pub fn tag_name(s: &str) -> &str {
    s.rsplit_once('\n').map_or(s, |(name, _)| name)
}
pub fn tag_files(paths: Vec<PathBuf>, tag: String, remove: bool) -> io::Result<()> {
    for p in paths {
        let mut current = tags(&p)?;
        let old = current.len();
        current.retain(|s| tag_name(s) != tag_name(&tag));
        if !remove {
            current.push(tag.clone())
        } else if old == current.len() {
            continue;
        }
        if current.is_empty() {
            xattr::remove(&p, TAGS)?;
        } else {
            let mut data = Vec::new();
            plist::to_writer_binary(&mut data, &current).map_err(io::Error::other)?;
            xattr::set(&p, TAGS, &data)?;
        }
    }
    Ok(())
}
pub fn recent_items(
    home: &Path,
    view: &View,
    visited: Vec<(PathBuf, i64)>,
) -> io::Result<Vec<Item>> {
    let query = concat!(
        r#"kMDItemLastUsedDate == "*" && (kMDItemContentType == "public.folder""#,
        r#" || kMDItemContentTypeTree == "public.content""#,
        r#" || kMDItemContentTypeTree == "public.archive""#,
        r#" || kMDItemContentTypeTree == "com.microsoft.*"cdw)"#,
    );
    let results = Command::new("/usr/bin/mdfind")
        .arg("-0")
        .arg("-onlyin")
        .arg(home)
        .arg(query)
        .output()?;
    if !results.status.success() {
        return Err(io::Error::other(format!(
            "Recents: {}",
            String::from_utf8_lossy(&results.stderr)
        )));
    }
    let mut candidates = visited
        .into_iter()
        .collect::<std::collections::HashMap<_, _>>();
    for raw in results.stdout.split(|b| *b == 0).filter(|b| !b.is_empty()) {
        let path = PathBuf::from(std::ffi::OsString::from_vec(raw.to_vec()));
        if let Some(t) = metadata(&path, Group::Opened).and_then(|v| v.parse::<i64>().ok()) {
            candidates
                .entry(path)
                .and_modify(|old| *old = (*old).max(t))
                .or_insert(t);
        }
    }
    let mut rows = Vec::new();
    for (path, opened) in candidates {
        if !view.hidden
            && path
                .components()
                .any(|c| c.as_os_str().as_bytes().starts_with(b"."))
        {
            continue;
        }
        let m = match path.symlink_metadata() {
            Ok(m) => m,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied
                ) =>
            {
                continue
            }
            Err(e) => return Err(e),
        };
        if !view.hidden && invisible(&m) {
            continue;
        }
        let name = label(&path);
        let key = name.to_lowercase();
        let mut item = make_item(path, name, key, m);
        item.opened = Some(opened);
        rows.push(item);
    }
    Ok(sort_items(rows, view))
}

pub fn tagged(folder: &Path, view: &View, name: &str) -> io::Result<Vec<Item>> {
    let mut rows = list(folder, view)?;
    rows.retain(|e| e.tags.iter().any(|s| tag_name(s) == name));
    let escaped = name
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('*', "\\*")
        .replace('?', "\\?");
    let out = Command::new("/usr/bin/mdfind")
        .arg("-0")
        .arg(format!("kMDItemUserTags == \"{escaped}\"c"))
        .output()?;
    if !out.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ));
    }
    for raw in out.stdout.split(|b| *b == 0).filter(|r| !r.is_empty()) {
        let p = PathBuf::from(std::ffi::OsString::from_vec(raw.to_vec()));
        if p.parent() == Some(folder)
            || (!view.hidden
                && p.components()
                    .any(|c| c.as_os_str().as_bytes().starts_with(b".")))
        {
            continue;
        }
        let m = match p.symlink_metadata() {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        if !view.hidden && invisible(&m) {
            continue;
        }
        let n = label(&p);
        let item = make_item(p, n.clone(), n.to_lowercase(), m);
        if item.tags.iter().any(|s| tag_name(s) == name) {
            rows.push(item);
        }
    }
    Ok(sort_items(rows, view))
}
