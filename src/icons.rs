use eframe::egui::*;
use objc2::{rc::autoreleasepool, AnyThread};
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSWorkspace};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{mpsc, Arc, OnceLock},
};

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    path: PathBuf,
    points: u32,
    scale: u32,
    dark: bool,
}

type Slot = Arc<OnceLock<Option<TextureHandle>>>;
pub struct Cache {
    tx: mpsc::SyncSender<(Key, Slot)>,
    entries: HashMap<Key, (Slot, u64)>,
}

impl Cache {
    pub fn new(ctx: Context) -> Self {
        let (tx, rx) = mpsc::sync_channel::<(Key, Slot)>(64);
        std::thread::spawn(move || {
            for (key, slot) in rx {
                if Arc::strong_count(&slot) == 1 {
                    continue;
                }
                let pixels =
                    ((key.points as f32 * f32::from_bits(key.scale)).round() as u32).max(1);
                let image = if key.points > 60 {
                    crate::files::integration::preview(&key.path, pixels as usize).map(|img| {
                        ColorImage::from_rgba_unmultiplied(
                            [img.width() as usize, img.height() as usize],
                            &img,
                        )
                    })
                } else {
                    None
                }
                .or_else(|| autoreleasepool(|_| load(&key.path, pixels)));
                if image.is_none() {
                    eprintln!("Cannot load application icon: {}", key.path.display());
                }
                slot.get_or_init(|| {
                    image.map(|i| ctx.load_texture("application", i, TextureOptions::LINEAR))
                });
                ctx.request_repaint();
            }
        });
        Self {
            tx,
            entries: HashMap::new(),
        }
    }

    pub fn paint(&mut self, ui: &Ui, path: &Path, origin: Pos2, grid: bool) -> bool {
        let points = if grid { 60 } else { 16 };
        let center = origin + if grid { vec2(36., 26.) } else { vec2(11., 8.) };
        self.render(
            ui,
            path,
            Rect::from_center_size(center, Vec2::splat(points as f32)),
            points,
        )
    }
    pub fn render(&mut self, ui: &Ui, path: &Path, bounds: Rect, points: u32) -> bool {
        let key = Key {
            path: path.to_owned(),
            points,
            scale: ui.ctx().pixels_per_point().to_bits(),
            dark: ui.visuals().dark_mode,
        };
        let frame = ui.ctx().cumulative_pass_nr();
        if let Some((slot, last)) = self.entries.get_mut(&key) {
            *last = frame;
            if let Some(Some(texture)) = slot.get() {
                let size = texture.size_vec2();
                let factor = (bounds.width() / size.x).min(bounds.height() / size.y);
                ui.painter().image(
                    texture.id(),
                    Rect::from_center_size(bounds.center(), size * factor),
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
                return true;
            }
        } else {
            if self.entries.len() >= 256 || points > 100 {
                self.entries.retain(|_, (_, last)| *last + 1 >= frame);
            }
            let slot = Slot::default();
            match self.tx.try_send((key.clone(), slot.clone())) {
                Ok(()) => {
                    self.entries.insert(key, (slot, frame));
                }
                Err(mpsc::TrySendError::Full(_)) => ui
                    .ctx()
                    .request_repaint_after(std::time::Duration::from_millis(30)),
                Err(mpsc::TrySendError::Disconnected(_)) => {
                    eprintln!("Application icon worker stopped")
                }
            }
        }
        false
    }
}

fn load(path: &Path, pixels: u32) -> Option<ColorImage> {
    let icon = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path.to_str()?));
    let mut rect = NSRect::new(NSPoint::ZERO, NSSize::new(pixels.into(), pixels.into()));
    // AppKit may adjust the proposed rect during this synchronous call.
    let cg = unsafe { icon.CGImageForProposedRect_context_hints(&mut rect, None, None) }?;
    let bitmap = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &cg);
    // An empty properties dictionary uses AppKit's valid default PNG settings.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }?;
    let rgba = image::load_from_memory(&png.to_vec())
        .ok()?
        .resize_exact(pixels, pixels, image::imageops::FilterType::Triangle)
        .into_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(
        [pixels as usize; 2],
        &rgba,
    ))
}

#[test]
fn installed_application_icons_are_distinct() {
    autoreleasepool(|_| {
        let get =
            |name: &str| load(Path::new(&format!("/System/Applications/{name}.app")), 120).unwrap();
        let a = get("Calculator");
        assert_eq!(a.size, [120, 120]);
        assert_ne!(a.pixels, get("Calendar").pixels);
    });
}
