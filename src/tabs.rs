use super::*;

#[derive(Default)]
pub(super) struct Tab {
    pub id: u64,
    pub path: PathBuf,
    pub back: Vec<(PathBuf, bool)>,
    pub forward: Vec<(PathBuf, bool)>,
    pub folder_order: (usize, bool, Group),
    pub view: View,
    pub search: crate::search::Search,
    pub mode: Mode,
    pub extra: Extra,
    pub tag: Option<String>,
    pub items: Vec<Item>,
    pub selected: BTreeSet<usize>,
    pub anchor: usize,
    pub read: Option<Receiver<io::Result<Vec<Item>>>>,
    pub error: String,
    pub sections: Vec<Section>,
    pub generation: u64,
    pub dirty: bool,
}

#[derive(Default)]
pub(super) struct Tabs {
    // The active tab lives on Browser, leaving its insertion position here.
    pub others: Vec<Tab>,
    pub index: usize,
    serial: u64,
    pub pinned: bool,
    pub overview: bool,
    reveal: bool,
}
impl Browser {
    fn all_tabs(&self) -> impl Iterator<Item = &Tab> {
        let (left, right) = self.tabs.others.split_at(self.tabs.index);
        left.iter().chain(std::iter::once(&self.tab)).chain(right)
    }
    pub(super) fn tab_action(&mut self, c: &Context, a: Action) {
        let index = self.tabs.index;
        self.tabs.overview = false;
        match a {
            NewTab | FolderTab => {
                let targets: Vec<_> = if a == FolderTab {
                    self.tab.selected_folders().cloned().collect()
                } else {
                    vec![integration::tab_target(&self.home)]
                };
                let mut view = self.tab.view.clone();
                if view.recents {
                    view.recents = false;
                    (view.column, view.reverse, view.group) = self.tab.folder_order;
                }
                view.filter.clear();
                let mode = self.tab.mode;
                // Defer background reads so a large selection cannot spawn a thread per folder.
                let mut opened = targets.into_iter().map(|path| {
                    self.tabs.serial += 1;
                    Tab {
                        id: self.tabs.serial,
                        path,
                        view: view.clone(),
                        mode,
                        dirty: true,
                        ..Default::default()
                    }
                });
                let Some(first) = opened.next() else {
                    return;
                };
                let original = std::mem::replace(&mut self.tab, first);
                self.tabs
                    .others
                    .splice(index..index, std::iter::once(original).chain(opened));
                self.tabs.index += 1;
            }
            SwitchTab(to) if to != index => {
                let next = self
                    .tabs
                    .others
                    .remove(if to > index { to - 1 } else { to });
                self.tabs.others.insert(
                    if to > index { index } else { index - 1 },
                    std::mem::replace(&mut self.tab, next),
                );
                self.tabs.index = to;
            }
            CloseTab(n) if n != index => {
                if n < index {
                    self.tabs.others.remove(n);
                    self.tabs.index -= 1;
                } else {
                    self.tabs.others.remove(n - 1);
                }
            }
            CloseTab(_) => {
                if self.tabs.others.is_empty() {
                    c.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
                self.tabs.index = index.min(self.tabs.others.len() - 1);
                self.tab = self.tabs.others.remove(self.tabs.index);
            }
            ShowTabs => self.tabs.overview = true,
            ToggleTabs => self.tabs.pinned = !self.tabs.pinned,
            _ => return,
        }
        if self.tab.dirty {
            self.tab.dirty = false;
            self.load(c);
        }
        self.tabs.reveal = true;
        c.request_repaint();
    }
    pub(super) fn tab_shortcut(&self, c: &Context) -> Option<Action> {
        let count = self.tabs.others.len() + 1;
        let idx = self.tabs.index;
        c.input_mut(|s| {
            let cmd = Modifiers::COMMAND;
            let shift = Modifiers::SHIFT;
            if s.consume_key(cmd | shift, Key::T) {
                Some(ToggleTabs)
            } else if s.consume_key(cmd, Key::T) {
                Some(NewTab)
            } else if s.consume_key(cmd, Key::W) {
                Some(CloseTab(idx))
            } else if s.consume_key(Modifiers::CTRL | shift, Key::Tab)
                || s.consume_key(cmd | shift, Key::OpenBracket)
            {
                Some(SwitchTab((idx + count - 1) % count))
            } else if s.consume_key(Modifiers::CTRL, Key::Tab)
                || s.consume_key(cmd | shift, Key::CloseBracket)
            {
                Some(SwitchTab((idx + 1) % count))
            } else {
                None
            }
        })
    }
    pub(super) fn tab_strip(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        if self.tabs.others.is_empty() && !self.tabs.pinned {
            return;
        }
        let colors = palette(ui.ctx());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            let width = (ui.available_width() - 76.).max(90.);
            let w = (width / (self.tabs.others.len() + 1) as f32 - 4.).clamp(118., 230.);
            ui.allocate_ui(vec2(width, 31.), |ui| {
                ScrollArea::horizontal()
                    .id_salt("tabs")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (n, tab) in self.all_tabs().enumerate() {
                                let (r, _) = ui.allocate_exact_size(vec2(w, 29.), Sense::hover());
                                let id = ui.id().with(tab.id);
                                let mut title = r;
                                title.max.x -= 26.;
                                let resp = ui.interact(title, id, Sense::click());
                                let close = ui.interact(
                                    Rect::from_min_max(title.right_top(), r.max),
                                    id.with("close"),
                                    Sense::click(),
                                );
                                let active = n == self.tabs.index;
                                if active && self.tabs.reveal {
                                    ui.scroll_to_rect(r, Some(Align::Center));
                                }
                                ui.painter().rect_filled(
                                    r,
                                    6.,
                                    if active {
                                        colors.active
                                    } else if resp.hovered() {
                                        colors.hover
                                    } else {
                                        colors.sidebar
                                    },
                                );
                                let name = tab.title();
                                let max = ((w - 32.) / 8.) as usize;
                                let caption = if name.chars().count() > max {
                                    format!("{}…", name.chars().take(max - 1).collect::<String>())
                                } else {
                                    name
                                };
                                ui.painter().with_clip_rect(title).text(
                                    title.center(),
                                    Align2::CENTER_CENTER,
                                    caption,
                                    FontId::proportional(13.),
                                    if active { colors.accent } else { colors.ink },
                                );
                                draw(
                                    ui,
                                    close.rect.center(),
                                    Align2::CENTER_CENTER,
                                    i::X,
                                    14.,
                                    if close.hovered() {
                                        colors.ink
                                    } else {
                                        colors.muted
                                    },
                                );
                                if close.clicked() || resp.middle_clicked() {
                                    *action = Some(CloseTab(n));
                                } else if resp.clicked() {
                                    *action = Some(SwitchTab(n));
                                }
                                resp.on_hover_text(tab.path.display().to_string());
                                close.on_hover_text("Close tab");
                            }
                        });
                    });
            });
            if tool(ui, i::PLUS, "New tab (Cmd+T)", false) {
                *action = Some(NewTab);
            }
            if tool(ui, i::STACK, "Show all tabs", false) {
                *action = Some(ShowTabs);
            }
        });
        self.tabs.reveal = false;
        ui.add_space(5.);
    }
    pub(super) fn tab_overview(&mut self, c: &Context, action: &mut Option<Action>) {
        let result = Modal::new(Id::new("all-tabs")).show(c, |ui| {
            ui.set_width(420.);
            ui.heading("All Tabs");
            ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                for (n, t) in self.all_tabs().enumerate() {
                    let row = format!("{}   ·   {}", t.title(), t.path.display());
                    if ui
                        .add_sized(
                            [410., 31.],
                            Button::new(row).truncate().selected(n == self.tabs.index),
                        )
                        .clicked()
                    {
                        *action = Some(SwitchTab(n));
                    }
                }
            });
            if ui.button("New Tab").clicked() {
                *action = Some(NewTab);
            }
        });
        if result.should_close() {
            self.tabs.overview = false;
        }
    }
}
#[test]
fn mixed_selection_opens_only_folders_and_keeps_source() {
    let c = Context::default();
    let mut b = Browser::new(&c, None);
    let root = std::env::current_dir().unwrap();
    b.tab.read = None;
    b.tab.path = root.clone();
    b.tab.items = ["Cargo.toml", "src", "tests"]
        .into_iter()
        .map(|name| {
            let p = root.join(name);
            let m = p.metadata().unwrap();
            make_item(p, name.into(), name.to_lowercase(), m)
        })
        .collect();
    b.tab.selected.insert(0);
    b.act(&c, FolderTab);
    assert!(b.tabs.others.is_empty());
    b.tab.selected.extend([1, 2]);
    b.act(&c, FolderTab);
    assert_eq!(
        b.all_tabs().map(|t| t.path.clone()).collect::<Vec<_>>(),
        [root.clone(), root.join("src"), root.join("tests")]
    );
    assert!(b.tabs.others[1].dirty && b.tabs.others[1].read.is_none());
    b.act(&c, SwitchTab(2));
    assert!(b.tab.read.is_some() && !b.tab.dirty);
    b.act(&c, SwitchTab(0));
    assert_eq!(b.tab.selected.len(), 3);
}
#[test]
fn folder_tabs_keep_order_and_inactive_state() {
    let c = Context::default();
    let mut b = Browser::new(&c, None);
    b.tab.read = None;
    b.tab.path = std::env::current_dir().unwrap();
    b.tab.items = list(&b.tab.path, &b.tab.view).unwrap();
    let src = b
        .tab
        .items
        .iter()
        .position(|item| item.name == "src")
        .unwrap();
    b.tab.selected.insert(src);
    b.tab.view.filter = "src".into();
    b.act(&c, FolderTab);
    assert_eq!(b.tab.path, std::env::current_dir().unwrap().join("src"));
    assert!(b.tab.view.query().is_empty());
    b.act(&c, NewTab);
    b.act(&c, SwitchTab(0));
    assert_eq!(b.tab.view.query(), "src");
    assert!(b.tab.selected.contains(&src));
    b.act(&c, SwitchTab(2));
    b.act(&c, CloseTab(1));
    assert_eq!(b.all_tabs().map(|t| t.id).collect::<Vec<_>>(), [0, 2]);
    assert_eq!(b.tabs.index, 1);
    b.act(&c, CloseTab(1));
    assert_eq!(b.tab.id, 0);
}
impl Tab {
    pub(super) fn set_recents(&mut self, enabled: bool) {
        if self.view.recents == enabled {
            return;
        }
        let v = &mut self.view;
        if enabled {
            self.folder_order = (v.column, v.reverse, v.group);
            (v.column, v.reverse, v.group) = (4, true, Group::None);
        } else {
            (v.column, v.reverse, v.group) = self.folder_order;
        }
        v.recents = enabled;
    }
    pub(super) fn selected_folders(&self) -> impl Iterator<Item = &PathBuf> {
        self.selected
            .iter()
            .filter_map(|&n| self.items.get(n))
            .filter(|e| e.dir)
            .map(|e| &e.path)
    }
    fn title(&self) -> String {
        if !self.view.query().is_empty() {
            format!("Search: {}", self.view.query())
        } else if self.view.recents {
            "Recents".into()
        } else if let Some(t) = &self.tag {
            format!("Tag: {t}")
        } else {
            label(&self.path)
        }
    }
}
