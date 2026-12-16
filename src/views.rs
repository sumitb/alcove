use super::*;

#[test]
fn navigation_and_view_shortcuts() {
    let c = Context::default();
    let mut browser = Browser::new(&c, None);
    browser.tab.read = None;
    browser.tab.path = std::env::current_dir().unwrap().join("src");
    browser.tab.items = list(&browser.tab.path, &browser.tab.view).unwrap();
    browser.tab.sections = sections(&browser.tab.items, Group::None);
    let press = |b: &mut Browser, key: Key, modifiers: Modifiers| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1080., 680.))),
            modifiers,
            events: vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        };
        let output = c.run(input, |ctx| b.draw_window(ctx));
        assert!(!output.shapes.is_empty());
    };
    for (key, mode) in [
        (Key::Num2, Mode::List),
        (Key::Num3, Mode::Columns),
        (Key::Num4, Mode::Gallery),
        (Key::Num1, Mode::Icons),
    ] {
        press(&mut browser, key, Modifiers::COMMAND);
        assert!(browser.tab.mode == mode);
    }
    let original = browser.tab.path.clone();
    browser.tab.selected.insert(0);
    press(&mut browser, Key::T, Modifiers::COMMAND);
    assert_eq!(browser.tabs.others.len(), 1);
    assert!(browser.tab.selected.is_empty());
    press(&mut browser, Key::Num2, Modifiers::COMMAND);
    press(&mut browser, Key::H, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(browser.tab.path, browser.home);
    press(&mut browser, Key::Tab, Modifiers::CTRL);
    assert_eq!(browser.tab.path, original);
    assert!(browser.tab.mode == Mode::Icons && browser.tab.selected.contains(&0));
    press(&mut browser, Key::W, Modifiers::COMMAND);
    assert!(browser.tabs.others.is_empty() && browser.tab.mode == Mode::List);
    press(&mut browser, Key::G, Modifiers::COMMAND | Modifiers::SHIFT);
    assert!(browser.dialog == Some(Action::Path));
    browser.dialog = None;
    press(&mut browser, Key::H, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(browser.tab.path, browser.home);
}

#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum Mode {
    #[default]
    Icons = 0,
    List = 1,
    Columns = 2,
    Gallery = 3,
}
#[derive(Default)]
pub(super) struct Extra {
    parent: Pane,
    child: Pane,
}
impl Extra {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }
}
#[derive(Default)]
struct Pane {
    path: PathBuf,
    rx: Option<Receiver<io::Result<Vec<Item>>>>,
    items: Vec<Item>,
    error: String,
}
impl Pane {
    fn show(
        &mut self,
        ui: &mut Ui,
        path: PathBuf,
        active: &std::path::Path,
        hidden: bool,
    ) -> Option<PathBuf> {
        if self.path != path {
            self.path = path.clone();
            self.items.clear();
            self.error.clear();
            self.rx = Some(worker(ui.ctx(), move || {
                list(
                    &path,
                    &View {
                        hidden,
                        ..Default::default()
                    },
                )
            }));
        }
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(Ok(rows)) => self.items = rows,
                Ok(Err(e)) => self.error = e.to_string(),
                Err(TryRecvError::Empty) => {
                    ui.spinner();
                    return None;
                }
                Err(TryRecvError::Disconnected) => self.error = "Folder read stopped".into(),
            }
            self.rx = None;
        }
        if !self.error.is_empty() {
            ui.colored_label(palette(ui.ctx()).error, &self.error);
            return None;
        }
        let mut next = None;
        ScrollArea::vertical().id_salt(&self.path).show_rows(
            ui,
            26.,
            self.items.len(),
            |ui, rows| {
                for n in rows {
                    let e = &self.items[n];
                    let text = format!("{}  {}", if e.dir { i::FOLDER } else { i::FILE }, e.name);
                    let response = ui
                        .add_sized(
                            [ui.available_width(), 26.],
                            Button::new(text).truncate().selected(e.path == active),
                        )
                        .on_hover_text(&e.name);
                    if (e.dir && response.clicked()) || (!e.dir && response.double_clicked()) {
                        next = Some(e.path.clone());
                    }
                }
            },
        );
        next
    }
}
impl Browser {
    pub(super) fn pick(&mut self, n: usize, resp: Response, action: &mut Option<Action>) {
        if resp.clicked() || (resp.secondary_clicked() && !self.tab.selected.contains(&n)) {
            let m = resp.ctx.input(|s| s.modifiers);
            if m.shift {
                self.tab.selected = (self.tab.anchor.min(n)..=self.tab.anchor.max(n)).collect();
            } else {
                self.tab.anchor = n;
                if !m.command {
                    self.tab.selected.clear();
                }
                if !self.tab.selected.insert(n) {
                    self.tab.selected.remove(&n);
                }
            }
        }
        if resp.double_clicked() {
            *action = Some(Open);
        }
        if resp.middle_clicked() && self.tab.items[n].dir {
            self.tab.selected = BTreeSet::from([n]);
            self.tab.anchor = n;
            *action = Some(FolderTab);
        }
        resp.context_menu(|ui| self.menu(ui, action));
        resp.on_hover_text(self.tab.items[n].path.display().to_string());
    }
    fn preview(&mut self, ui: &mut Ui, n: usize, height: f32, action: &mut Option<Action>) {
        let (r, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), (height - 58.).max(48.)),
            Sense::click(),
        );
        if response.double_clicked() {
            *action = Some(Open);
        }
        let e = &mut self.tab.items[n];
        if !self.icons.render(ui, &e.path, r.shrink(6.), 420) {
            icon(ui, r.center() - vec2(36., 26.), 72., e);
        }
        ui.vertical_centered(|ui| {
            ui.add(Label::new(RichText::new(&e.name).strong()).truncate());
            let kind = e.kind.clone();
            ui.add(Label::new(format!("{}  ·  {}", kind, e.modified())).truncate());
        });
    }
    pub(super) fn columns(&mut self, ui: &mut Ui, c: &Context, action: &mut Option<Action>) {
        let mut next = None;
        ui.columns(3, |cols| {
            if let Some(parent) = self.tab.path.parent() {
                cols[0].strong(label(parent));
                next = self.tab.extra.parent.show(
                    &mut cols[0],
                    parent.to_owned(),
                    &self.tab.path,
                    self.tab.view.hidden,
                );
            }
            let mid = &mut cols[1];
            mid.strong(if self.tab.view.recents {
                "Recents".into()
            } else {
                label(&self.tab.path)
            });
            ScrollArea::vertical()
                .id_salt(("current", &self.tab.path, self.tab.generation))
                .show(mid, |ui| {
                    for s in 0..self.tab.sections.len() {
                        if !self.tab.sections[s].title.is_empty() {
                            ui.strong(&self.tab.sections[s].title);
                        }
                        let range = self.tab.sections[s].range.clone();
                        let step = 26. + ui.spacing().item_spacing.y;
                        let top = ui.cursor().top();
                        let start = (((ui.clip_rect().top() - top) / step).floor() as usize)
                            .min(range.len());
                        let end = (((ui.clip_rect().bottom() - top) / step).ceil() as usize)
                            .min(range.len());
                        ui.add_space(start as f32 * step);
                        for n in range.start + start..range.start + end {
                            let e = &self.tab.items[n];
                            let text =
                                format!("{}  {}", if e.dir { i::FOLDER } else { i::FILE }, e.name);
                            let resp = ui.add_sized(
                                [ui.available_width(), 26.],
                                Button::new(text)
                                    .truncate()
                                    .selected(self.tab.selected.contains(&n)),
                            );
                            tag_dots(ui, resp.rect.right_center() - vec2(8., 0.), &e.tags);
                            self.pick(n, resp, action);
                        }
                        ui.add_space((range.len() - end) as f32 * step);
                    }
                });
            if let Some(&n) = self.tab.selected.first() {
                let right = &mut cols[2];
                let e = &self.tab.items[n];
                if e.dir {
                    right.strong(&e.name);
                    if let Some(p) = self.tab.extra.child.show(
                        right,
                        e.path.clone(),
                        &self.tab.path,
                        self.tab.view.hidden,
                    ) {
                        next = Some(p);
                    }
                } else {
                    self.preview(right, n, right.available_height(), action);
                }
            }
        });
        if let Some(p) = next {
            if p.is_dir() && !p.to_string_lossy().to_lowercase().ends_with(".app") {
                self.go(c, p, true);
            } else if let Err(err) = launch(&p) {
                self.tab.error = err.to_string();
            }
        }
    }
    pub(super) fn gallery(&mut self, ui: &mut Ui, c: &Context, action: &mut Option<Action>) {
        let mut n = self.tab.selected.first().copied().unwrap_or(0);
        let moved = !c.wants_keyboard_input()
            && self.dialog.is_none()
            && !self.tabs.overview
            && c.input(|s| {
                if s.key_pressed(Key::ArrowLeft) {
                    n = n.saturating_sub(1);
                    true
                } else if s.key_pressed(Key::ArrowRight) {
                    n = (n + 1).min(self.tab.items.len() - 1);
                    true
                } else {
                    false
                }
            });
        if !self.tab.search.replacing() && (moved || self.tab.selected.is_empty()) {
            self.tab.selected = BTreeSet::from([n]);
            self.tab.anchor = n;
        }
        self.preview(ui, n, (ui.available_height() - 116.).max(100.), action);
        ui.separator();
        ScrollArea::horizontal()
            .id_salt(("filmstrip", &self.tab.path))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for s in 0..self.tab.sections.len() {
                        let range = self.tab.sections[s].range.clone();
                        if !self.tab.sections[s].title.is_empty() {
                            ui.strong(&self.tab.sections[s].title);
                        }
                        let step = 86. + ui.spacing().item_spacing.x;
                        let (strip, _) = ui.allocate_exact_size(
                            vec2(range.len() as f32 * step, 84.),
                            Sense::hover(),
                        );
                        if moved && range.contains(&n) {
                            ui.scroll_to_rect(
                                Rect::from_min_size(
                                    strip.min + vec2((n - range.start) as f32 * step, 0.),
                                    vec2(86., 84.),
                                ),
                                Some(Align::Center),
                            );
                        }
                        let start =
                            ((ui.clip_rect().left() - strip.left()) / step).floor() as usize;
                        let end = ((ui.clip_rect().right() - strip.left()) / step).ceil() as usize;
                        for j in start..end.min(range.len()) {
                            let idx = range.start + j;
                            let e = &self.tab.items[idx];
                            let r = Rect::from_min_size(
                                strip.min + vec2(j as f32 * step, 0.),
                                vec2(86., 84.),
                            );
                            let resp = ui.interact(r, ui.id().with(idx), Sense::click());
                            if self.tab.selected.contains(&idx) || resp.hovered() {
                                ui.painter().rect_filled(r, 7., palette(c).selection);
                            }
                            let frame = Rect::from_center_size(
                                r.center_top() + vec2(0., 33.),
                                Vec2::splat(58.),
                            );
                            if !self.icons.render(ui, &e.path, frame, 72) {
                                icon(ui, frame.min + vec2(0., 7.), 56., e);
                            }
                            tag_dots(ui, r.right_top() + vec2(-6., 7.), &e.tags);
                            draw(
                                ui,
                                r.center_bottom() - vec2(0., 10.),
                                Align2::CENTER_CENTER,
                                &e.name.chars().take(11).collect::<String>(),
                                11.,
                                palette(c).ink,
                            );
                            self.pick(idx, resp, action);
                        }
                    }
                });
            });
    }
}
