use crate::files::*;
use eframe::egui::*;
use egui_phosphor::regular as i;
use std::{collections::BTreeSet, io, path::PathBuf, sync::mpsc::*, thread};
struct Palette {
    accent: Color32,
    ink: Color32,
    muted: Color32,
    line: Color32,
    selection: Color32,
    canvas: Color32,
    sidebar: Color32,
    active: Color32,
    status: Color32,
    hover: Color32,
    stripe: Color32,
    error: Color32,
    paper: Color32,
}
fn palette(c: &Context) -> Palette {
    let rgb = Color32::from_rgb;
    if c.style().visuals.dark_mode {
        Palette {
            accent: rgb(130, 193, 255),
            ink: rgb(237, 241, 248),
            muted: rgb(167, 181, 202),
            line: rgb(48, 56, 69),
            selection: rgb(35, 64, 99),
            canvas: rgb(27, 31, 39),
            sidebar: rgb(21, 25, 32),
            active: rgb(34, 62, 96),
            status: rgb(24, 28, 35),
            hover: rgb(46, 54, 68),
            stripe: rgb(33, 38, 48),
            error: rgb(255, 148, 145),
            paper: rgb(47, 57, 73),
        }
    } else {
        Palette {
            accent: rgb(23, 116, 228),
            ink: rgb(35, 44, 59),
            muted: rgb(100, 112, 130),
            line: rgb(226, 231, 238),
            selection: rgb(225, 239, 255),
            canvas: Color32::WHITE,
            sidebar: rgb(243, 246, 251),
            active: rgb(215, 232, 253),
            status: Color32::from_gray(249),
            hover: Color32::from_gray(241),
            stripe: Color32::from_gray(248),
            error: Color32::DARK_RED,
            paper: rgb(230, 237, 248),
        }
    }
}
const PLACES: [(&str, &str); 11] = [
    ("Home", i::HOUSE),
    ("Desktop", i::DESKTOP),
    ("Documents", i::FILE_TEXT),
    ("Downloads", i::DOWNLOAD_SIMPLE),
    ("Applications", i::SQUARES_FOUR),
    ("Pictures", i::IMAGE),
    ("Music", i::MUSIC_NOTES),
    ("Movies", i::FILM_STRIP),
    ("Computer", i::HARD_DRIVE),
    ("Volumes", i::STACK),
    ("Trash", i::TRASH),
];
fn draw(ui: &Ui, at: Pos2, align: Align2, s: &str, size: f32, color: Color32) {
    ui.painter()
        .text(at, align, s, FontId::proportional(size), color);
}
fn icon(ui: &Ui, p: Pos2, w: f32, e: &Item) {
    let colors = palette(ui.ctx());
    let paint = ui.painter();
    let k = w / 80.;
    let r =
        |x: f32, y: f32, a: f32, b: f32| Rect::from_min_size(p + vec2(x, y) * k, vec2(a, b) * k);
    if e.dir {
        for n in 1..5 {
            paint.rect_filled(
                r(2., 10. + n as f32, 76., 49.),
                6. * k,
                Color32::from_black_alpha(9),
            );
        }
        paint.rect_filled(r(0., 0., 34., 24.), 5. * k, Color32::from_rgb(42, 152, 231));
        paint.rect_filled(r(0., 6., 80., 53.), 5. * k, Color32::from_rgb(42, 152, 231));
        paint.rect_filled(
            r(3., 10., 74., 20.),
            3. * k,
            Color32::from_rgb(218, 247, 255),
        );
        for n in 0..=18 {
            let t = n as f32 / 18.;
            paint.rect_filled(
                r(0., 13. + t * 34., 80., 12.),
                5. * k,
                Color32::from_rgb((116. - t * 56.) as u8, (215. - t * 40.) as u8, 250),
            );
        }
        if w > 30. {
            if let Some((_, sym)) = PLACES.iter().find(|x| x.0 == e.name) {
                draw(
                    ui,
                    p + vec2(40., 36.) * k,
                    Align2::CENTER_CENTER,
                    sym,
                    27. * k,
                    Color32::from_rgb(35, 139, 207),
                );
            }
        }
    } else {
        paint.rect_filled(r(16., 0., 48., 59.), 5. * k, colors.paper);
        let (sym, c) = match e.kind.as_str() {
            "Application" => (i::SQUARES_FOUR, colors.accent),
            "PNG" | "JPG" | "JPEG" | "HEIC" => (i::IMAGE, Color32::from_rgb(23, 162, 134)),
            "PDF" => (i::FILE_TEXT, Color32::from_rgb(223, 85, 83)),
            "MP3" | "WAV" => (i::MUSIC_NOTES, Color32::from_rgb(159, 93, 213)),
            _ => (i::FILE, colors.muted),
        };
        draw(
            ui,
            p + vec2(40., 30.) * k,
            Align2::CENTER_CENTER,
            sym,
            40. * k,
            c,
        );
    }
}
fn tool(ui: &mut Ui, g: &str, tip: &str, on: bool) -> bool {
    let colors = palette(ui.ctx());
    ui.add_sized(
        [32., 30.],
        Button::new(
            RichText::new(g)
                .size(20.)
                .color(if on { colors.accent } else { colors.ink }),
        )
        .fill(if on {
            colors.selection
        } else {
            Color32::TRANSPARENT
        })
        .corner_radius(7),
    )
    .on_hover_text(tip)
    .clicked()
}
fn worker<T: Send + 'static>(
    ctx: &Context,
    job: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> Receiver<io::Result<T>> {
    let (tx, rx) = channel();
    let c = ctx.clone();
    thread::spawn(move || {
        let _ = tx.send(job());
        c.request_repaint();
    });
    rx
}
#[derive(Clone, Copy, PartialEq)]
enum Action {
    Open,
    Reveal,
    Folder,
    Rename,
    Trash,
    Copy,
    Move,
    Paste,
    Refresh,
    Path,
    AirDrop,
    Tag(usize),
    NewTag,
    NewTab,
    FolderTab,
    ShowTabs,
    ToggleTabs,
    CloseTab(usize),
    SwitchTab(usize),
}
use Action::*;
#[path = "views.rs"]
mod views;
use views::*;
#[path = "places.rs"]
mod places;
use places::*;
#[path = "tabs.rs"]
mod tabs;
use tabs::*;
pub struct Browser {
    home: PathBuf,
    tab: Tab,
    tabs: Tabs,
    tags: Vec<String>,
    tag_color: usize,
    locations: Vec<PathBuf>,
    visited: Vec<(PathBuf, i64)>,
    mounts: Option<Receiver<io::Result<Vec<PathBuf>>>>,
    last_mounts: Option<std::time::Instant>,
    job: Option<Receiver<io::Result<()>>>,
    clip: Vec<PathBuf>,
    moving: bool,
    dialog: Option<Action>,
    input: String,
    focus: bool,
    shot: Option<PathBuf>,
    frames: u32,
    #[cfg(target_os = "macos")]
    icons: crate::icons::Cache,
    sidebar: bool,
    last_folder_only: Option<bool>,
}
impl Browser {
    pub fn new(ctx: &Context, shot: Option<PathBuf>) -> Self {
        let home = std::env::home_dir().expect("Home directory unavailable");
        let mut b = Self {
            tab: Tab {
                path: home.clone(),
                ..Default::default()
            },
            tabs: Tabs::default(),
            home,
            tags: default_tags(),
            tag_color: 0,
            locations: vec![],
            visited: vec![],
            mounts: None,
            last_mounts: None,
            job: None,
            clip: vec![],
            moving: false,
            dialog: None,
            input: String::new(),
            focus: false,
            shot,
            frames: 0,
            #[cfg(target_os = "macos")]
            icons: crate::icons::Cache::new(ctx.clone()),
            sidebar: true,
            last_folder_only: None,
        };
        b.load(ctx);
        b
    }
    fn load(&mut self, c: &Context) {
        let p = self.tab.path.clone();
        let mut v = self.tab.view.clone();
        v.filter.clear();
        self.tab.search.reset();
        self.tab.selected.clear();
        self.tab.anchor = 0;
        self.tab.items.clear();
        self.tab.generation += 1;
        self.tab.extra.reset();
        if v.recents {
            let home = self.home.clone();
            let visited = self.visited.clone();
            self.tab.read = Some(worker(c, move || {
                integration::recent_items(&home, &v, visited)
            }));
            return;
        }
        let tag = self.tab.tag.clone();
        self.tab.read = Some(worker(c, move || match tag {
            Some(name) => integration::tagged(&p, &v, &name),
            None => list(&p, &v),
        }));
    }
    fn go(&mut self, c: &Context, p: PathBuf, history: bool) {
        self.navigate(c, p, false, history)
    }
    fn remember(&mut self, path: PathBuf) {
        self.visited.retain(|(p, _)| p != &path);
        self.visited.push((path, chrono::Utc::now().timestamp()));
        if self.visited.len() > 200 {
            self.visited.remove(0);
        }
        for tab in &mut self.tabs.others {
            if tab.view.recents {
                tab.dirty = true;
            }
        }
    }
    fn navigate(&mut self, c: &Context, p: PathBuf, recents: bool, history: bool) {
        if history && (p != self.tab.path || recents != self.tab.view.recents) {
            self.tab
                .back
                .push((self.tab.path.clone(), self.tab.view.recents));
            self.tab.forward.clear()
        }
        self.tab.set_recents(recents);
        self.tab.tag = None;
        self.tab.path = p;
        self.tab.search.folder_only = false;
        self.tab.view.filter.clear();
        self.tab.error.clear();
        self.load(c)
    }
    fn paths(&self) -> Vec<PathBuf> {
        self.tab
            .selected
            .iter()
            .map(|&n| self.tab.items[n].path.clone())
            .collect()
    }
    fn act(&mut self, c: &Context, a: Action) {
        if self.tab.view.recents && matches!(a, Folder | Paste) {
            self.tab.error = "Open a folder first to create or paste items".into();
            return;
        }
        let first = self.tab.selected.first().copied();
        if self.job.is_some() && !matches!(a, Refresh | Path) {
            self.tab.error = "Wait for the current operation to finish".into();
            return;
        }
        match a {
            NewTab | FolderTab | SwitchTab(_) | CloseTab(_) | ToggleTabs | ShowTabs => {
                self.tab_action(c, a)
            }
            Refresh => {
                self.last_mounts = None;
                self.load(c)
            }
            AirDrop => {
                if let Err(err) = integration::share(self.paths()) {
                    self.tab.error = err.to_string();
                }
            }
            Tag(index) => {
                let tag = self.tags[index].clone();
                let remove = self.tab.selected.iter().all(|&n| {
                    self.tab.items[n]
                        .tags
                        .iter()
                        .any(|s| integration::tag_name(s) == integration::tag_name(&tag))
                });
                let paths = self.paths();
                self.job = Some(worker(c, move || {
                    integration::tag_files(paths, tag, remove)
                }));
            }
            Reveal => {
                if let Some(dir) = first.and_then(|n| self.tab.items[n].path.parent()) {
                    self.go(c, dir.to_owned(), true)
                }
            }
            Open => {
                if let Some(n) = first {
                    let e = &self.tab.items[n];
                    let p = e.path.clone();
                    if e.dir {
                        self.go(c, p, true)
                    } else {
                        self.remember(p.clone());
                        self.job = Some(worker(c, move || launch(&p)))
                    }
                }
            }
            Copy | Move => {
                if first.is_some() {
                    self.clip = self.paths();
                    self.moving = a == Move
                }
            }
            Paste => {
                if !self.clip.is_empty() {
                    let files = self.clip.clone();
                    let dir = self.tab.path.clone();
                    let mv = self.moving;
                    self.job = Some(worker(c, move || {
                        for f in files {
                            transfer(&f, &dir, mv)
                                .map_err(|e| io::Error::other(format!("{}: {e}", label(&f))))?
                        }
                        Ok(())
                    }));
                    if mv {
                        for other in &mut self.tabs.others {
                            other.dirty |= self
                                .clip
                                .iter()
                                .any(|p| p.parent() == Some(other.path.as_path()));
                        }
                        self.clip.clear()
                    }
                }
            }
            _ => {
                self.input = match a {
                    NewTag if first.is_some() => String::new(),
                    Folder => "Untitled Folder".into(),
                    Path => self.tab.path.display().to_string(),
                    Rename if self.tab.selected.len() == 1 => {
                        self.tab.items[first.unwrap()].name.clone()
                    }
                    Trash if first.is_some() => String::new(),
                    _ => return,
                };
                self.focus = true;
                self.dialog = Some(a)
            }
        }
    }
    fn prompt(&mut self, c: &Context, a: Action) {
        let title = match a {
            Folder => "New Folder",
            Rename => "Rename",
            Trash => "Move to Trash",
            NewTag => "Add Tag",
            _ => "Go to Folder",
        };
        let mut ok = false;
        let mut cancel = false;
        Modal::new(Id::new("prompt")).show(c, |ui| {
            ui.set_width(340.);
            ui.heading(title);
            ui.add_space(10.);
            if a == Trash {
                ui.label(format!(
                    "Move {} selected item(s) to the Trash?",
                    self.tab.selected.len()
                ));
            } else {
                let mut out = TextEdit::singleline(&mut self.input)
                    .desired_width(340.)
                    .show(ui);
                if self.focus {
                    out.response.request_focus();
                    out.state
                        .cursor
                        .set_char_range(Some(text::CCursorRange::two(
                            text::CCursor::new(0),
                            text::CCursor::new(self.input.chars().count()),
                        )));
                    out.state.store(c, out.response.id);
                    self.focus = false;
                }
            }
            if a == Path && !self.tab.back.is_empty() {
                ui.label(RichText::new("Recents").weak());
                for (path, _) in self
                    .tab
                    .back
                    .iter()
                    .rev()
                    .filter(|(_, recent)| !*recent)
                    .take(4)
                {
                    let name = path.display().to_string();
                    if ui
                        .add(Button::new(&name).truncate().frame(false))
                        .on_hover_text(&name)
                        .clicked()
                    {
                        self.input = name;
                        ok = true;
                    }
                }
            }
            if a == NewTag {
                ui.horizontal(|ui| {
                    for (idx, tag) in self.tags.iter().take(7).enumerate() {
                        let color = tag_color(tag);
                        let response = ui
                            .add_sized([30., 26.], Button::new("").selected(self.tag_color == idx));
                        ui.painter()
                            .circle_filled(response.rect.center(), 7., color);
                        if response.on_hover_text(integration::tag_name(tag)).clicked() {
                            self.tag_color = idx;
                        }
                    }
                });
            }
            ui.add_space(12.);
            ui.horizontal(|ui| {
                cancel = ui.button("Cancel").clicked();
                ok |= ui.button(title).clicked();
            });
        });
        if cancel || c.input(|i| i.key_pressed(Key::Escape)) {
            self.dialog = None
        } else if ok || c.input(|i| i.key_pressed(Key::Enter)) {
            self.dialog = None;
            let dir = self.tab.path.clone();
            let name = self.input.clone();
            let files = self.paths();
            if a == NewTag {
                let text = name.trim();
                if text.is_empty()
                    || text.contains(['\n', '\r'])
                    || self
                        .tags
                        .iter()
                        .any(|s| integration::tag_name(s).eq_ignore_ascii_case(text))
                {
                    self.tab.error = "Choose a new, non-empty tag name".into();
                    return;
                }
                let tag = format!(
                    "{text}\n{}",
                    self.tags[self.tag_color].rsplit('\n').next().unwrap()
                );
                self.job = Some(worker(c, move || integration::tag_files(files, tag, false)));
            } else if a == Path {
                let p = if name == "~" {
                    self.home.clone()
                } else if let Some(t) = name.strip_prefix("~/") {
                    self.home.join(t)
                } else {
                    dir.join(name)
                };
                self.go(c, p, true)
            } else {
                self.job = Some(worker(c, move || match a {
                    Folder => std::fs::create_dir(child(&dir, &name)?),
                    Rename => {
                        let parent = files[0]
                            .parent()
                            .ok_or_else(|| io::Error::other("Cannot rename the root"))?;
                        relocate(&files[0], &child(parent, &name)?)
                    }
                    Trash => trash::delete_all(&files).map_err(io::Error::other),
                    _ => unreachable!(),
                }))
            }
        }
    }
    fn side(&mut self, c: &Context) {
        let colors = palette(c);
        self.update_mounts(c);
        SidePanel::left("places")
            .default_width(200.)
            .min_width(128. + style::ScrollStyle::solid().allocated_width())
            .max_width((c.available_rect().width() - 560.).max(200.))
            .resizable(true)
            .frame(Frame::NONE.fill(colors.sidebar).inner_margin(12))
            .show(c, |ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                ui.horizontal(|ui| {
                    ui.add_space(7.);
                    ui.label(RichText::new(i::STACK).size(27.).color(colors.accent));
                    ui.label(RichText::new("Alcove").strong().size(19.).color(colors.ink));
                });
                ui.add_space(17.);
                ui.spacing_mut().scroll = style::ScrollStyle::solid();
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for n in [4, 3, 0, 1, 2, 8, 9, 10] {
                            let (name, glyph) = PLACES[n];
                            if n == 8 {
                                heading(ui, "Locations");
                            }
                            if n == 4 {
                                heading(ui, "Favorites");
                                let tip = if self.tab.selected.is_empty() {
                                    "Choose files to share via AirDrop"
                                } else {
                                    "AirDrop selected items"
                                };
                                if place_row(ui, "AirDrop", i::PAPER_PLANE_TILT, false, None)
                                    .on_hover_text(tip)
                                    .clicked()
                                {
                                    self.act(c, AirDrop);
                                }
                                if place_row(ui, "Recents", i::CLOCK, self.tab.view.recents, None)
                                    .clicked()
                                {
                                    self.navigate(c, self.tab.path.clone(), true, true);
                                }
                            }
                            if n == 1 {
                                heading(ui, "iCloud");
                                self.system_place(ui, "iCloud Drive", i::CLOUD);
                            }
                            let p = match n {
                                0 => self.home.clone(),
                                4 => "/Applications".into(),
                                8 => "/".into(),
                                9 => "/Volumes".into(),
                                10 => self.home.join(".Trash"),
                                _ => self.home.join(name),
                            };
                            let active = !self.tab.view.recents
                                && self.tab.tag.is_none()
                                && p == self.tab.path;
                            if place_row(ui, name, glyph, active, None)
                                .on_hover_text(name)
                                .clicked()
                            {
                                self.go(c, p, true)
                            }
                        }
                        self.more_places(ui, c);
                        heading(ui, "Media");
                        for &(name, glyph) in &PLACES[5..8] {
                            let p = self.home.join(name);
                            if place_row(
                                ui,
                                name,
                                glyph,
                                !self.tab.view.recents
                                    && self.tab.tag.is_none()
                                    && self.tab.path == p,
                                None,
                            )
                            .clicked()
                            {
                                self.go(c, p, true);
                            }
                        }
                    });
            });
    }
    fn menu(&self, ui: &mut Ui, action: &mut Option<Action>) {
        if !self.tab.selected.is_empty() {
            ui.menu_button("Tags", |ui| {
                if ui.button("New Tag...").clicked() {
                    *action = Some(NewTag);
                    ui.close_menu();
                }
                ui.separator();
                ScrollArea::vertical().max_height(300.).show(ui, |ui| {
                    for (idx, tag) in self.tags.iter().enumerate() {
                        let name = integration::tag_name(tag);
                        let checked = self.tab.selected.iter().all(|&n| {
                            self.tab.items[n]
                                .tags
                                .iter()
                                .any(|s| integration::tag_name(s) == name)
                        });
                        if tag_button(ui, tag, checked) {
                            *action = Some(Tag(idx));
                            ui.close_menu();
                        }
                    }
                });
            });
        }
        for (a, s, enabled) in [
            (Open, "Open", self.tab.selected.len() == 1),
            (
                FolderTab,
                if self.tab.selected_folders().nth(1).is_some() {
                    "Open Folders in New Tabs"
                } else {
                    "Open in New Tab"
                },
                self.tab.selected_folders().next().is_some(),
            ),
            (AirDrop, "Share via AirDrop", !self.tab.selected.is_empty()),
            (
                Reveal,
                "Open enclosing folder",
                self.tab.selected.len() == 1
                    && (self.tab.view.recents
                        || self.tab.tag.is_some()
                        || !self.tab.view.query().is_empty()),
            ),
            (Rename, "Rename", self.tab.selected.len() == 1),
            (Copy, "Copy", !self.tab.selected.is_empty()),
            (Move, "Cut", !self.tab.selected.is_empty()),
            (
                Paste,
                "Paste",
                !self.clip.is_empty() && !self.tab.view.recents,
            ),
            (Folder, "New Folder", !self.tab.view.recents),
            (Path, "Go to Folder", true),
            (Trash, "Move to Trash", !self.tab.selected.is_empty()),
        ] {
            if ui
                .add_enabled(enabled, Button::new(s).frame(false))
                .clicked()
            {
                *action = Some(a);
                ui.close_menu()
            }
        }
    }
    fn header(&mut self, ui: &mut Ui, c: &Context, action: &mut Option<Action>) {
        let colors = palette(c);
        let old = self.tab.view.clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            if tool(ui, i::SIDEBAR_SIMPLE, "Toggle sidebar", false) {
                self.sidebar = !self.sidebar
            }
            if tool(ui, i::CARET_LEFT, "Back", false) {
                if let Some((p, recent)) = self.tab.back.pop() {
                    self.tab
                        .forward
                        .push((self.tab.path.clone(), self.tab.view.recents));
                    self.navigate(c, p, recent, false)
                }
            }
            if tool(ui, i::CARET_RIGHT, "Forward", false) {
                if let Some((p, recent)) = self.tab.forward.pop() {
                    self.tab
                        .back
                        .push((self.tab.path.clone(), self.tab.view.recents));
                    self.navigate(c, p, recent, false)
                }
            }
            if tool(ui, i::ARROW_UP, "Parent folder", false) {
                if let Some(p) = self.tab.path.parent() {
                    self.go(c, p.to_owned(), true)
                }
            }
            let title = if self.tab.view.recents {
                "Recents".into()
            } else if let Some(name) = &self.tab.tag {
                format!("Tag: {name}")
            } else if self.home == self.tab.path {
                "Home".into()
            } else {
                label(&self.tab.path)
            };
            ui.add_sized(
                [(ui.available_width() - 466.).max(20.), 32.],
                Label::new(RichText::new(title).size(19.).strong().color(colors.ink)).truncate(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let search = ui.add_sized(
                    [151., 28.],
                    TextEdit::singleline(&mut self.tab.view.filter)
                        .hint_text(format!("{}  Search names", i::MAGNIFYING_GLASS)),
                );
                if c.input(|s| s.modifiers.command && s.key_pressed(Key::F)) {
                    search.request_focus()
                }
                if (search.has_focus() || search.lost_focus())
                    && c.input(|s| s.key_pressed(Key::Escape))
                {
                    self.tab.view.filter.clear();
                    search.surrender_focus()
                }
                ui.add_space(6.);
                ui.menu_button(RichText::new(i::DOTS_THREE_CIRCLE).size(21.), |ui| {
                    for (a, name) in [
                        (NewTab, "New Tab"),
                        (ShowTabs, "Show All Tabs"),
                        (
                            ToggleTabs,
                            if self.tabs.pinned {
                                "Hide Tab Bar"
                            } else {
                                "Show Tab Bar"
                            },
                        ),
                    ] {
                        if a == ToggleTabs && !self.tabs.others.is_empty() {
                            continue;
                        }
                        if ui.button(name).clicked() {
                            *action = Some(a);
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    self.menu(ui, action);
                    ui.separator();
                    ui.menu_button("Appearance", |ui| {
                        let current = c.options(|o| o.theme_preference);
                        for (name, choice) in [
                            ("System", ThemePreference::System),
                            ("Light", ThemePreference::Light),
                            ("Dark", ThemePreference::Dark),
                        ] {
                            if ui.selectable_label(current == choice, name).clicked() {
                                c.set_theme(choice);
                                ui.close_menu();
                            }
                        }
                    });
                    ui.checkbox(&mut self.tab.view.hidden, "Show hidden files");
                    ui.checkbox(
                        &mut self.tab.view.folders,
                        "Folders first when sorting by name",
                    );
                });
                if self.tabs.others.is_empty()
                    && !self.tabs.pinned
                    && tool(ui, i::PLUS, "New tab (Cmd+T)", false)
                {
                    *action = Some(NewTab);
                }
                if !self.tab.view.recents && tool(ui, i::FOLDER_PLUS, "New folder", false) {
                    *action = Some(Folder)
                }
                if tool(ui, i::ARROW_CLOCKWISE, "Refresh", false) {
                    *action = Some(Refresh)
                }
                ui.separator();
                for (mode, glyph, hint) in [
                    (Mode::Gallery, i::IMAGE, "Gallery (Cmd+4)"),
                    (Mode::Columns, i::COLUMNS, "Columns (Cmd+3)"),
                    (Mode::List, i::LIST, "List (Cmd+2)"),
                    (Mode::Icons, i::SQUARES_FOUR, "Icons (Cmd+1)"),
                ] {
                    if tool(ui, glyph, hint, self.tab.mode == mode) {
                        self.tab.mode = mode;
                    }
                }
            });
        });
        ui.add_space(10.);
        ui.separator();
        ui.horizontal(|ui| {
            let mut to = None;
            let ancestors: Vec<_> = self
                .tab
                .path
                .ancestors()
                .take(if self.tab.view.recents {
                    0
                } else if ui.available_width() < 700. {
                    2
                } else {
                    3
                })
                .collect();
            if self.tab.view.recents {
                ui.label(RichText::new("Folders first · Last 30 days").color(colors.muted));
            }
            for p in ancestors.iter().rev() {
                if ui
                    .add(
                        Button::new(
                            RichText::new(if p.parent().is_none() {
                                "Computer".into()
                            } else {
                                label(p).chars().take(17).collect::<String>()
                            })
                            .color(if *p == self.tab.path {
                                colors.ink
                            } else {
                                colors.muted
                            }),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    to = Some(p.to_path_buf())
                }
                if *p != self.tab.path {
                    ui.label(RichText::new(i::CARET_RIGHT).color(colors.muted));
                }
            }
            if let Some(p) = to {
                self.go(c, p, true)
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("Group By", |ui| {
                    for (mode, label) in [
                        (Group::None, "None"),
                        (Group::Name, "Name"),
                        (Group::Kind, "Kind"),
                        (Group::Application, "Application"),
                        (Group::Opened, "Date Last Opened"),
                        (Group::Added, "Date Added"),
                        (Group::Modified, "Date Modified"),
                        (Group::Created, "Date Created"),
                        (Group::Size, "Size"),
                        (Group::Tags, "Tags"),
                    ] {
                        if ui
                            .radio_value(&mut self.tab.view.group, mode, label)
                            .clicked()
                        {
                            ui.close_menu();
                        }
                    }
                });
                let names = &["Name", "Modified", "Size", "Kind", "Last Opened"]
                    [..if self.tab.view.recents { 5 } else { 4 }];
                ui.menu_button(
                    format!(
                        "{}  {}",
                        if self.tab.view.reverse {
                            i::SORT_DESCENDING
                        } else {
                            i::SORT_ASCENDING
                        },
                        names[self.tab.view.column]
                    ),
                    |ui| {
                        for (n, s) in names.iter().enumerate() {
                            ui.radio_value(&mut self.tab.view.column, n, *s);
                        }
                        ui.checkbox(&mut self.tab.view.reverse, "Descending");
                    },
                );
            });
        });
        if old.query().is_empty() && !self.tab.view.query().is_empty() {
            self.tab.search.folder_only = self.tab.view.recents
                || self.tab.tag.is_some()
                || integration::search_folder_only(self.last_folder_only);
        }
        let scope = self.tab.search.folder_only;
        if !self.tab.view.query().is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Search:").color(colors.muted));
                if self.tab.view.recents {
                    ui.label("Recents");
                } else if self.tab.tag.is_some() {
                    ui.label("Tagged files");
                } else {
                    ui.selectable_value(&mut self.tab.search.folder_only, false, "This Mac");
                    ui.selectable_value(&mut self.tab.search.folder_only, true, "This folder");
                    if scope != self.tab.search.folder_only {
                        self.last_folder_only = Some(self.tab.search.folder_only);
                    }
                }
                if self.tab.search.busy() {
                    ui.spinner();
                }
                if self.tab.search.limited {
                    ui.label("500 indexed matches · refine your search");
                }
                if !self.tab.search.warning.is_empty() {
                    ui.colored_label(colors.error, &self.tab.search.warning);
                }
                if ui.button("Clear").clicked() {
                    self.tab.view.filter.clear();
                }
            });
        }
        if old == self.tab.view && scope != self.tab.search.folder_only && self.tab.read.is_none() {
            self.start_search(c)
        } else {
            self.apply_view(c, &old);
        }
        ui.add_space(12.);
    }
    fn start_search(&mut self, c: &Context) {
        self.tab.selected.clear();
        self.tab.anchor = 0;
        self.tab.generation += 1;
        if self.tab.view.recents || self.tab.tag.is_some() {
            self.tab.search.folder_only = true;
        }
        self.tab
            .search
            .start(c, &self.tab.path, &self.tab.view, &mut self.tab.items);
    }
    fn apply_view(&mut self, c: &Context, old: &View) {
        if !self.tab.view.needs_scan(old)
            && self.tab.view.same_order(old)
            && old.query() == self.tab.view.query()
        {
            return;
        }
        if self.tab.view.needs_scan(old)
            || (self.tab.read.is_some() && !self.tab.view.same_order(old))
        {
            self.load(c);
            return;
        }
        if self.tab.read.is_some() {
            return;
        }
        if !self.tab.view.query().is_empty() {
            self.start_search(c);
            return;
        }
        if !old.query().is_empty() {
            self.tab.selected.clear();
            self.tab.anchor = 0;
            self.tab.items = self.tab.search.restore();
        } else if self.tab.view.same_order(old) {
            return;
        }
        let items = std::mem::take(&mut self.tab.items);
        let view = self.tab.view.clone();
        self.tab.selected.clear();
        self.tab.anchor = 0;
        self.tab.generation += 1;
        self.tab.read = Some(worker(c, move || Ok(sort_items(items, &view))));
    }
    fn body(&mut self, ui: &mut Ui, c: &Context, action: &mut Option<Action>) {
        let colors = palette(c);
        if self.tab.items.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(75.);
                ui.label(RichText::new(i::FOLDER_OPEN).size(48.).color(colors.accent));
                ui.label(if self.tab.search.busy() {
                    "Searching filenames..."
                } else if self.tab.read.is_some() {
                    "Loading..."
                } else if !self.tab.error.is_empty() {
                    "No items to display"
                } else if self.tab.view.query().is_empty() {
                    if self.tab.view.recents {
                        "No recently opened items"
                    } else {
                        "Empty folder"
                    }
                } else {
                    "No matching names"
                });
            });
            return;
        }
        if self.tab.mode == Mode::Columns {
            self.columns(ui, c, action);
            return;
        }
        if self.tab.mode == Mode::Gallery {
            self.gallery(ui, c, action);
            return;
        }
        let grid = self.tab.mode == Mode::Icons;
        let cols = if grid {
            ((ui.available_width() - 12.) / 126.).floor().max(1.) as usize
        } else {
            1
        };
        let searching = self.tab.view.recents
            || (!self.tab.view.query().is_empty() && !self.tab.search.folder_only);
        let h = if grid {
            118.
        } else if searching {
            50.
        } else {
            33.
        };
        ui.spacing_mut().item_spacing.y = 0.;
        if !grid {
            let (r, _) =
                ui.allocate_exact_size(vec2(ui.available_width() - 12., 26.), Sense::hover());
            for (n, (s, x)) in [
                ("Name", 0.),
                ("Date Modified", 0.45),
                ("Size", 0.76),
                ("Kind", 0.89),
            ]
            .iter()
            .enumerate()
            {
                let pos = r.left_center() + vec2(r.width() * x + 6., 0.);
                draw(ui, pos, Align2::LEFT_CENTER, s, 12., colors.muted);
                if ui
                    .interact(
                        Rect::from_min_size(
                            pos - vec2(0., 12.),
                            vec2(if n == 1 { 90. } else { 50. }, 24.),
                        ),
                        Id::new(("sort", n)),
                        Sense::click(),
                    )
                    .clicked()
                {
                    let old = self.tab.view.clone();
                    self.tab.view.reverse = self.tab.view.column == n && !self.tab.view.reverse;
                    self.tab.view.column = n;
                    self.apply_view(c, &old);
                    return;
                }
            }
        }
        #[cfg(target_os = "macos")]
        let (selection, selected_text) =
            crate::appearance::selection(ui.visuals().dark_mode, c.input(|i| i.focused));
        #[cfg(not(target_os = "macos"))]
        let (selection, selected_text) = (colors.selection, colors.accent);
        ui.spacing_mut().scroll = style::ScrollStyle::solid();
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt((
                &self.tab.path,
                grid,
                if self.tab.view.query().is_empty() {
                    0
                } else {
                    self.tab.generation
                },
            ))
            .show_viewport(ui, |ui, viewport| {
                let origin = ui.cursor().min;
                let width = ui.available_width() - 12.;
                let mut y = 0.;
                for index in 0..self.tab.sections.len() {
                    let section = &self.tab.sections[index];
                    let span = section.range.clone();
                    if !section.title.is_empty() {
                        if y + 32. >= viewport.min.y && y <= viewport.max.y {
                            let at = origin + vec2(8., y + 16.);
                            draw(ui, at, Align2::LEFT_CENTER, &section.title, 15., colors.ink);
                            draw(
                                ui,
                                at + vec2(width - 16., 0.),
                                Align2::RIGHT_CENTER,
                                &span.len().to_string(),
                                13.,
                                colors.muted,
                            );
                            ui.painter().hline(
                                origin.x..=origin.x + width,
                                origin.y + y + 31.,
                                Stroke::new(1_f32, colors.line),
                            );
                        }
                        y += 32.;
                    }
                    let rows = span.len().div_ceil(cols);
                    let top = y;
                    y += h * rows as f32;
                    let start = ((viewport.min.y - top) / h).floor() as usize;
                    let end = ((viewport.max.y - top) / h).ceil() as usize;
                    for row in start..end.min(rows) {
                        let r = Rect::from_min_size(
                            origin + vec2(0., top + row as f32 * h),
                            vec2(width, h),
                        );
                        let w = r.width() / cols as f32;
                        for col in 0..cols {
                            let n = span.start + row * cols + col;
                            if n >= span.end {
                                break;
                            }
                            let cell =
                                Rect::from_min_size(r.min + vec2(col as f32 * w, 0.), vec2(w, h))
                                    .shrink(2.);
                            let resp = ui.interact(cell, ui.id().with(n), Sense::click());
                            let selected = self.tab.selected.contains(&n);
                            if selected || resp.hovered() || (!grid && row % 2 == 1) {
                                ui.painter().rect_filled(
                                    cell,
                                    7.,
                                    if selected {
                                        selection
                                    } else if resp.hovered() {
                                        colors.hover
                                    } else {
                                        colors.stripe
                                    },
                                );
                            }
                            self.pick(n, resp, action);
                            let e = &mut self.tab.items[n];
                            let pos = cell.left_center()
                                - vec2(0., if searching && !grid { 8. } else { 0. });
                            let text = if selected { selected_text } else { colors.ink };
                            let (origin, width) = if grid {
                                (cell.center_top() + vec2(-36., 12.), 72.)
                            } else {
                                (pos + vec2(6., -8.), 22.)
                            };
                            #[cfg(target_os = "macos")]
                            let native = e.kind == "Application"
                                && self.icons.paint(ui, &e.path, origin, grid);
                            #[cfg(not(target_os = "macos"))]
                            let native = false;
                            if !native {
                                icon(ui, origin, width, e);
                            }
                            if grid {
                                let s = if e.name.chars().count() > 17 {
                                    format!("{}…", e.name.chars().take(15).collect::<String>())
                                } else {
                                    e.name.clone()
                                };
                                ui.painter()
                                    .with_clip_rect(cell.intersect(ui.clip_rect()))
                                    .text(
                                        cell.center_top() + vec2(0., 83.),
                                        Align2::CENTER_CENTER,
                                        s,
                                        FontId::proportional(14.),
                                        text,
                                    );
                            } else {
                                let size = if e.dir {
                                    "—".into()
                                } else if e.size < 1000 {
                                    format!("{} B", e.size)
                                } else if e.size < 1000000 {
                                    format!("{} KB", e.size / 1000)
                                } else {
                                    format!("{:.1} MB", e.size as f64 / 1e6)
                                };
                                let date = e.modified().to_owned();
                                for (s, x, end) in [
                                    (&e.name, 32., 0.44),
                                    (&date, w * 0.45, 0.75),
                                    (&size, w * 0.76, 0.88),
                                    (&e.kind, w * 0.89, 1.),
                                ] {
                                    ui.painter()
                                        .with_clip_rect(
                                            Rect::from_min_max(
                                                cell.min,
                                                cell.max - vec2(w * (1. - end), 0.),
                                            )
                                            .intersect(ui.clip_rect()),
                                        )
                                        .text(
                                            pos + vec2(x, 0.),
                                            Align2::LEFT_CENTER,
                                            s,
                                            FontId::proportional(13.),
                                            if selected || x == 32. {
                                                text
                                            } else {
                                                colors.muted
                                            },
                                        );
                                }
                            }
                            if searching {
                                if let Some(parent) = e.path.parent() {
                                    let (at, align, caption) = if grid {
                                        (
                                            cell.center_top() + vec2(0., 101.),
                                            Align2::CENTER_CENTER,
                                            label(parent),
                                        )
                                    } else {
                                        (
                                            pos + vec2(32., 18.),
                                            Align2::LEFT_CENTER,
                                            parent.display().to_string(),
                                        )
                                    };
                                    ui.painter()
                                        .with_clip_rect(cell.intersect(ui.clip_rect()))
                                        .text(
                                            at,
                                            align,
                                            caption,
                                            FontId::proportional(11.),
                                            if selected {
                                                selected_text
                                            } else {
                                                colors.muted
                                            },
                                        );
                                }
                            }
                            tag_dots(ui, cell.right_top() + vec2(-10., 12.), &e.tags);
                        }
                    }
                }
                ui.set_min_height(y);
            });
    }
}
impl eframe::App for Browser {
    #[cfg(target_os = "macos")]
    fn raw_input_hook(&mut self, _: &Context, input: &mut RawInput) {
        input.system_theme = Some(crate::appearance::system_theme());
    }
    fn update(&mut self, c: &Context, _: &mut eframe::Frame) {
        self.draw_window(c);
    }
}
impl Browser {
    fn draw_window(&mut self, c: &Context) {
        let colors = palette(c);
        if let Some(rx) = &self.job {
            if let Ok(res) = rx.try_recv() {
                self.job = None;
                for other in &mut self.tabs.others {
                    if other.path == self.tab.path
                        || other.tag.is_some()
                        || !other.view.query().is_empty()
                    {
                        other.dirty = true;
                    }
                }
                if let Err(e) = res {
                    self.tab.error = e.to_string()
                }
                self.load(c)
            }
        }
        if let Some(rx) = &self.tab.read {
            if let Ok(res) = rx.try_recv() {
                self.tab.read = None;
                match res {
                    Ok(v) => {
                        if !self.tab.view.recents && self.tab.tag.is_none() {
                            self.remember(self.tab.path.clone());
                        }
                        for tag in v.iter().flat_map(|e| &e.tags) {
                            if !self
                                .tags
                                .iter()
                                .any(|t| integration::tag_name(t) == integration::tag_name(tag))
                            {
                                self.tags.push(tag.clone());
                            }
                        }
                        self.tab.sections = sections(&v, self.tab.view.group);
                        self.tab.items = v;
                        if !self.tab.view.query().is_empty() {
                            self.start_search(c)
                        }
                    }
                    Err(e) => self.tab.error = e.to_string(),
                }
            }
        }
        let replacing = self.tab.search.replacing();
        if self.tab.search.poll(&mut self.tab.items) {
            if replacing {
                self.tab.selected.clear();
                self.tab.anchor = 0;
            }
            if self.tab.view.group != Group::None
                && !self.tab.search.folder_only
                && !self.tab.search.busy()
            {
                // Spotlight can append to any section. Keep selection attached to paths.
                let selected: BTreeSet<_> = self.paths().into_iter().collect();
                let anchor = self.tab.items.get(self.tab.anchor).map(|e| e.path.clone());
                self.tab.items = sort_items(std::mem::take(&mut self.tab.items), &self.tab.view);
                self.tab.selected.clear();
                for (n, item) in self.tab.items.iter().enumerate() {
                    if selected.contains(&item.path) {
                        self.tab.selected.insert(n);
                    }
                    if Some(&item.path) == anchor.as_ref() {
                        self.tab.anchor = n;
                    }
                }
            }
            self.tab.sections = sections(&self.tab.items, self.tab.view.group);
        }
        let mut action = None;
        let dialog = self.dialog;
        if dialog.is_none() && !self.tabs.overview {
            if let Some(cmd) = self.tab_shortcut(c) {
                action = Some(cmd);
            }

            let shortcut = c.input_mut(|s| {
                let shift = Modifiers::COMMAND | Modifiers::SHIFT;
                if s.consume_key(shift, Key::H) {
                    return Some(Key::H);
                }
                if s.consume_key(shift, Key::G) {
                    return Some(Key::G);
                }
                [Key::Num1, Key::Num2, Key::Num3, Key::Num4]
                    .into_iter()
                    .find(|&k| s.consume_key(Modifiers::COMMAND, k))
            });
            match shortcut {
                Some(Key::H) => self.go(c, self.home.clone(), true),
                Some(Key::G) => action = Some(Path),
                Some(Key::Num1) => self.tab.mode = Mode::Icons,
                Some(Key::Num2) => self.tab.mode = Mode::List,
                Some(Key::Num3) => self.tab.mode = Mode::Columns,
                Some(Key::Num4) => self.tab.mode = Mode::Gallery,
                _ => {}
            }
        }
        if dialog.is_none()
            && !self.tabs.overview
            && !self.tab.search.replacing()
            && !c.wants_keyboard_input()
        {
            c.input(|s| {
                let key = |k| s.key_pressed(k);
                if s.modifiers.command {
                    if key(Key::A) && !self.tab.items.is_empty() {
                        self.tab.selected = (0..self.tab.items.len()).collect()
                    }
                    if key(Key::ArrowUp) {
                        if let Some(p) = self.tab.path.parent() {
                            self.go(c, p.to_owned(), true)
                        }
                    }
                    if key(Key::Period) && s.modifiers.shift {
                        self.tab.view.hidden = !self.tab.view.hidden;
                        action = Some(Refresh)
                    }
                    for (k, a) in [
                        (Key::R, Refresh),
                        (Key::N, Folder),
                        (Key::Backspace, Trash),
                        (Key::O, Open),
                        (Key::ArrowDown, Open),
                        (Key::G, Path),
                        (Key::C, Copy),
                        (Key::V, Paste),
                        (Key::X, Move),
                    ] {
                        if key(k) {
                            action = Some(a)
                        }
                    }
                } else if key(Key::Enter) {
                    action = Some(Rename)
                } else if key(Key::Escape) {
                    self.tab.selected.clear();
                    self.tab.view.filter.clear();
                    action = Some(Refresh)
                } else if key(Key::Delete) {
                    action = Some(Trash)
                }
                for e in &s.events {
                    match e {
                        Event::Copy => action = Some(Copy),
                        Event::Cut => action = Some(Move),
                        Event::Paste(_) => action = Some(Paste),
                        _ => (),
                    }
                }
            });
        }
        if self.sidebar {
            self.side(c)
        }
        TopBottomPanel::bottom("status")
            .frame(Frame::NONE.fill(colors.status).inner_margin(10))
            .show(c, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{} items", self.tab.items.len()))
                            .color(colors.muted),
                    );
                    if !self.tab.selected.is_empty() {
                        ui.label(format!(" ·  {} selected", self.tab.selected.len()));
                    }
                    if self.job.is_some() {
                        ui.spinner();
                    }
                    if !self.tab.view.recents
                        && !self.clip.is_empty()
                        && ui
                            .button(format!("Paste {} here", self.clip.len()))
                            .clicked()
                    {
                        action = Some(Paste)
                    }
                    if !self.tab.error.is_empty() {
                        if ui.button("×").clicked() {
                            self.tab.error.clear()
                        }
                        ui.colored_label(colors.error, &self.tab.error);
                    } else {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new(format!("{}  Go to folder", i::FOLDER_OPEN))
                                            .color(colors.muted),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                action = Some(Path)
                            }
                        });
                    }
                });
            });
        CentralPanel::default()
            .frame(Frame::NONE.fill(colors.canvas).inner_margin(16))
            .show(c, |ui| {
                ui.visuals_mut().widgets.noninteractive.bg_stroke.color = colors.line;
                self.tab_strip(ui, &mut action);
                ui.push_id(self.tab.id, |ui| {
                    self.header(ui, c, &mut action);
                    if self.tab.search.replacing() {
                        ui.disable();
                    }
                    self.body(ui, c, &mut action);
                });
            });
        if self.tabs.overview {
            self.tab_overview(c, &mut action);
        }
        if let Some(a) = dialog {
            self.prompt(c, a)
        } else if let Some(a) = action {
            self.act(c, a)
        }
        if let Some(p) = &self.shot {
            self.frames += 1;
            c.request_repaint();
            if self.frames == 120 {
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()))
            }
            if let Some(img) = c.input(|s| {
                s.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                image::save_buffer(
                    p,
                    img.as_raw(),
                    img.width() as u32,
                    img.height() as u32,
                    image::ColorType::Rgba8,
                )
                .expect("Save PNG");
                c.send_viewport_cmd(ViewportCommand::Close)
            }
        }
    }
}
