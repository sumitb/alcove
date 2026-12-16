use crate::files::{
    folded_name, invisible, label, make_item, matches_name, sort_items, Item, View,
};
use eframe::egui::Context;
use std::{
    collections::HashSet,
    fs,
    io::{self, BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc,
    },
    thread,
    time::Duration,
};

const LIMIT: usize = 500;
struct Pending {
    rx: Receiver<io::Result<Batch>>,
    cancel: Arc<AtomicBool>,
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed)
    }
}
enum Batch {
    Quick(Vec<Item>),
    More(Vec<Item>, bool),
}
#[derive(Default)]
pub struct Search {
    folder: Option<Arc<Vec<Item>>>,
    recent: Vec<Item>,
    pending: Option<Pending>,
    waiting_for_rows: bool,
    pub folder_only: bool,
    pub limited: bool,
    pub warning: String,
}
impl Search {
    pub fn replacing(&self) -> bool {
        self.busy() && self.waiting_for_rows
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn reset(&mut self) {
        self.pending = None;
        self.folder = None;
        self.recent.clear();
        self.warning.clear();
        self.limited = false;
    }
    pub fn restore(&mut self) -> Vec<Item> {
        self.pending = None;
        let rows = self
            .folder
            .take()
            .map(Arc::unwrap_or_clone)
            .unwrap_or_default();
        *self = Self::default();
        rows
    }
    pub fn start(&mut self, c: &Context, path: &Path, view: &View, items: &mut Vec<Item>) {
        self.pending = None;
        self.limited = false;
        self.warning.clear();
        let folder = self
            .folder
            .get_or_insert_with(|| Arc::new(std::mem::take(items)))
            .clone();
        self.waiting_for_rows = true;
        let recent = self.recent.clone();
        let local = self.folder_only;
        let v = view.clone();
        let root = path.to_owned();
        let ctx = c.clone();
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.pending = Some(Pending {
            rx,
            cancel: cancel.clone(),
        });
        thread::spawn(move || {
            let query = folded_name(v.query());
            let mut rows = Vec::new();
            for item in folder.iter() {
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                if matches_name(&item.key, &query) {
                    rows.push(item.clone())
                }
            }
            drop(folder);
            let mut seen = HashSet::new();
            if !local {
                for item in recent {
                    if item.path.parent() != Some(root.as_path()) && matches_name(&item.key, &query)
                    {
                        seen.insert(item.path.clone());
                        rows.push(item)
                    }
                }
            }
            if tx.send(Ok(Batch::Quick(sort_items(rows, &v)))).is_err() {
                return;
            }
            ctx.request_repaint();
            if local {
                return;
            }
            thread::sleep(Duration::from_millis(120));
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let result = spotlight(&root, &query, v.hidden, &cancel, seen)
                .map(|(hits, limited)| Batch::More(sort_items(hits, &v), limited));
            if tx.send(result).is_ok() {
                ctx.request_repaint()
            }
        });
    }
    pub fn poll(&mut self, items: &mut Vec<Item>) -> bool {
        let Some(job) = &self.pending else {
            return false;
        };
        let mut changed = false;
        let mut done = false;
        loop {
            match job.rx.try_recv() {
                Ok(Ok(Batch::Quick(rows))) => {
                    self.waiting_for_rows = false;
                    changed = true;
                    *items = rows;
                    if self.folder_only {
                        done = true;
                        break;
                    }
                }
                Ok(Ok(Batch::More(rows, limited))) => {
                    self.limited = limited;
                    self.recent.extend(rows.iter().cloned());
                    if self.recent.len() > LIMIT {
                        self.recent.drain(..self.recent.len() - LIMIT);
                    }
                    changed |= !rows.is_empty();
                    items.extend(rows);
                    done = true;
                    break;
                }
                Ok(Err(e)) => {
                    self.warning = format!("Spotlight: {e}");
                    done = true;
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.warning = "Search stopped unexpectedly".into();
                    done = true;
                    break;
                }
            }
        }
        if done {
            self.pending = None
        }
        changed
    }
}
fn predicate(query: &str) -> String {
    let escaped = query
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('*', "\\*")
        .replace('?', "\\?");
    format!("(kMDItemDisplayName == \"*{escaped}*\"cd) || (kMDItemFSName == \"*{escaped}*\"cd)")
}
fn spotlight(
    root: &Path,
    query: &str,
    hidden: bool,
    cancel: &AtomicBool,
    mut seen: HashSet<PathBuf>,
) -> io::Result<(Vec<Item>, bool)> {
    let mut child = Command::new("/usr/bin/mdfind")
        .arg("-0")
        .arg(predicate(query))
        .stdout(Stdio::piped())
        .spawn()?;
    let reader = BufReader::new(child.stdout.take().expect("piped Spotlight output"));
    let mut hits = vec![];
    let mut checked = HashSet::new();
    let mut excluded = HashSet::new();
    let result = (|| -> io::Result<bool> {
        for line in reader.split(0) {
            if cancel.load(Ordering::Relaxed) {
                return Ok(true);
            }
            let bytes = line?;
            #[cfg(unix)]
            let p = PathBuf::from(
                <std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(bytes),
            );
            #[cfg(not(unix))]
            let p = PathBuf::from(String::from_utf8_lossy(&bytes).as_ref());
            if !p.is_absolute() || p == root || seen.contains(&p) {
                continue;
            }
            let name = label(&p);
            let key = name.to_lowercase();
            // Spotlight may match a localized display name rather than the filename.
            if p.parent() == Some(root) && matches_name(&key, query) {
                continue;
            }
            if !hidden
                && p.components()
                    .any(|part| part.as_os_str().as_encoded_bytes().starts_with(b"."))
            {
                continue;
            }
            if !hidden {
                let mut skip = false;
                for dir in p.ancestors().skip(1) {
                    if excluded.contains(dir) {
                        skip = true;
                        break;
                    }
                    if !checked.contains(dir) {
                        match fs::symlink_metadata(dir) {
                            Ok(m) if !invisible(&m) => {
                                checked.insert(dir.to_owned());
                            }
                            Ok(_) => {
                                excluded.insert(dir.to_owned());
                                skip = true;
                                break;
                            }
                            Err(e)
                                if matches!(
                                    e.kind(),
                                    io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied
                                ) =>
                            {
                                excluded.insert(dir.to_owned());
                                skip = true;
                                break;
                            }
                            Err(e) => return Err(e),
                        }
                    }
                }
                if skip {
                    continue;
                }
            }
            let m = match fs::symlink_metadata(&p) {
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
            if !hidden && invisible(&m) {
                continue;
            }
            if seen.len() >= LIMIT {
                return Ok(true);
            }
            seen.insert(p.clone());
            hits.push(make_item(p, name, key, m));
        }
        Ok(false)
    })();
    if !matches!(result, Ok(false)) && child.try_wait()?.is_none() {
        child.kill()?;
    }
    let status = child.wait()?;
    let limited = result?;
    if !limited && !status.success() {
        return Err(io::Error::other(format!("Index lookup failed ({status})")));
    }
    Ok((hits, limited))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::list;
    #[test]
    fn cached_partial_names_cancel_and_restore() -> io::Result<()> {
        let ctx = Context::default();
        let folder = Path::new("src");
        let mut view = View::default();
        let mut rows = list(folder, &view)?;
        let count = rows.len();
        let mut search = Search::default();
        view.filter = "main".into();
        search.start(&ctx, folder, &view, &mut rows);
        search.folder_only = true;
        view.filter = " \tEaRcH.r \n".into();
        search.start(&ctx, folder, &view, &mut rows);
        let start = std::time::Instant::now();
        while search.busy() {
            assert!(start.elapsed() < Duration::from_secs(2));
            search.poll(&mut rows);
            thread::yield_now();
        }
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "search.rs");
        view.filter = "main".into();
        search.start(&ctx, folder, &view, &mut rows);
        assert!(search.replacing());
        assert_eq!(rows[0].name, "search.rs");
        assert_eq!(search.restore().len(), count);
        assert!(!view.needs_scan(&View::default()));
        Ok(())
    }
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires a live Spotlight index with system applications"]
    fn indexed_partial_name() -> io::Result<()> {
        let root = std::env::current_dir()?;
        let (hits, limited) = spotlight(
            &root,
            "inder.ap",
            true,
            &AtomicBool::new(false),
            HashSet::new(),
        )?;
        assert!(!limited);
        assert!(hits.iter().any(|x| x.name == "Finder.app"));
        let seen = hits.into_iter().map(|x| x.path).collect();
        let (duplicates, _) = spotlight(&root, "inder.ap", true, &AtomicBool::new(false), seen)?;
        assert!(duplicates.is_empty());
        Ok(())
    }
}
