use super::*;
use std::time::{Duration, Instant};

pub(super) fn default_tags() -> Vec<String> {
    [
        "Red\n6",
        "Orange\n7",
        "Yellow\n5",
        "Green\n2",
        "Blue\n4",
        "Purple\n3",
        "Gray\n1",
    ]
    .map(String::from)
    .to_vec()
}
pub(super) fn tag_color(tag: &str) -> Color32 {
    let rgb = match tag.rsplit_once('\n').map(|t| t.1) {
        Some("6") => [245, 79, 80],
        Some("7") => [248, 151, 51],
        Some("5") => [246, 202, 50],
        Some("2") => [63, 191, 102],
        Some("4") => [47, 147, 249],
        Some("3") => [173, 92, 226],
        _ => [146, 149, 156],
    };
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}
pub(super) fn tag_dots(ui: &Ui, at: Pos2, tags: &[String]) {
    for (j, tag) in tags.iter().take(4).enumerate() {
        ui.painter()
            .circle_filled(at - vec2(8. * j as f32, 0.), 4.5, tag_color(tag));
    }
}
pub(super) fn tag_button(ui: &mut Ui, tag: &str, checked: bool) -> bool {
    let name = integration::tag_name(tag);
    let resp = ui.add_sized(
        [ui.available_width().clamp(112., 220.), 25.],
        Button::new(format!("      {name}"))
            .frame(false)
            .selected(checked)
            .truncate(),
    );
    ui.painter()
        .circle_filled(resp.rect.left_center() + vec2(12., 0.), 5., tag_color(tag));
    resp.on_hover_text(name).clicked()
}
pub(super) fn place_row(
    ui: &mut Ui,
    title: &str,
    glyph: &str,
    active: bool,
    dot: Option<Color32>,
) -> Response {
    let colors = palette(ui.ctx());
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 26.), Sense::click());
    if active || response.hovered() {
        ui.painter()
            .rect_filled(r, 7., if active { colors.active } else { colors.line });
    }
    let icon = r.left_center() + vec2(17., 0.);
    if let Some(color) = dot {
        ui.painter().circle_filled(icon, 5.5, color);
    } else {
        draw(ui, icon, Align2::CENTER_CENTER, glyph, 18., colors.accent);
    }
    let ink = if active { colors.accent } else { colors.ink };
    let mut job =
        text::LayoutJob::simple_singleline(title.to_owned(), FontId::proportional(14.), ink);
    job.wrap = text::TextWrapping::truncate_at_width((r.width() - 41.).max(1.));
    let galley = ui.fonts(|f| f.layout_job(job));
    ui.painter().galley(
        r.left_center() + vec2(34., -galley.size().y / 2.),
        galley,
        ink,
    );
    response
}
pub(super) fn heading(ui: &mut Ui, title: &str) {
    ui.add_space(6.);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.), Sense::hover());
    draw(
        ui,
        r.left_center() + vec2(7., 0.),
        Align2::LEFT_CENTER,
        title,
        12.,
        palette(ui.ctx()).muted,
    );
}
fn mounts(home: PathBuf) -> io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for root in [PathBuf::from("/Volumes"), home.join("Library/CloudStorage")] {
        let entries = match std::fs::read_dir(&root) {
            Ok(d) => d,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        for e in entries {
            let e = e?;
            if !e.file_name().as_encoded_bytes().starts_with(b".") && e.path().is_dir() {
                out.push(e.path());
            }
        }
    }
    out.sort_by_key(|p| label(p).to_lowercase());
    Ok(out)
}
impl Browser {
    pub(super) fn update_mounts(&mut self, c: &Context) {
        if let Some(rx) = &self.mounts {
            match rx.try_recv() {
                Ok(Ok(p)) => self.locations = p,
                Ok(Err(e)) => self.tab.error = format!("Locations: {e}"),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => self.tab.error = "Location check stopped".into(),
            }
            self.mounts = None;
        }
        let interval = Duration::from_secs(10);
        if self.last_mounts.is_none_or(|t| t.elapsed() >= interval) {
            let home = self.home.clone();
            self.mounts = Some(worker(c, move || mounts(home)));
            self.last_mounts = Some(Instant::now());
        }
        c.request_repaint_after(interval);
    }
    pub(super) fn system_place(&mut self, ui: &mut Ui, title: &str, glyph: &str) {
        if place_row(ui, title, glyph, false, None)
            .on_hover_text(title)
            .clicked()
        {
            let path =
                PathBuf::from("/System/Library/CoreServices/Finder.app/Contents/Applications")
                    .join(format!("{title}.app"));
            if let Err(err) = launch(&path) {
                self.tab.error = err.to_string();
            }
        }
    }
    pub(super) fn more_places(&mut self, ui: &mut Ui, c: &Context) {
        let mut next = None;
        for p in &self.locations {
            if place_row(
                ui,
                &label(p),
                i::HARD_DRIVE,
                !self.tab.view.recents && self.tab.tag.is_none() && *p == self.tab.path,
                None,
            )
            .on_hover_text(p.display().to_string())
            .clicked()
            {
                next = Some(p.clone());
            }
        }
        if let Some(p) = next {
            self.go(c, p, true);
        }
        self.system_place(ui, "Network", i::GLOBE);
        heading(ui, "Tags");
        let mut choice = None;
        for tag in &self.tags {
            let name = integration::tag_name(tag);
            if place_row(
                ui,
                name,
                "",
                self.tab.tag.as_deref() == Some(name),
                Some(tag_color(tag)),
            )
            .on_hover_text(name)
            .clicked()
            {
                choice = Some(name.to_owned());
            }
        }
        if let Some(name) = choice {
            self.tab.set_recents(false);
            self.tab.tag = if self.tab.tag.as_ref() == Some(&name) {
                None
            } else {
                Some(name)
            };
            self.tab.view.filter.clear();
            self.tab.error.clear();
            self.load(c);
        }
    }
}
