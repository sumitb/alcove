use block2::StackBlock;
use eframe::egui::{Color32, Theme};
use objc2_app_kit::{
    NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication, NSColor,
    NSColorSpace,
};
use objc2_foundation::{MainThreadMarker, NSArray};
use std::cell::Cell;

pub fn system_theme() -> Theme {
    let app = NSApplication::sharedApplication(
        MainThreadMarker::new().expect("Appearance requires the main thread"),
    );
    // AppKit owns these immutable appearance names for the life of the process.
    let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    let names = NSArray::from_slice(&[light, dark]);
    let best = app
        .effectiveAppearance()
        .bestMatchFromAppearancesWithNames(&names);
    if best.as_deref() == Some(dark) {
        Theme::Dark
    } else {
        Theme::Light
    }
}

pub fn selection(dark: bool, focused: bool) -> (Color32, Color32) {
    let name = unsafe {
        if dark {
            NSAppearanceNameDarkAqua
        } else {
            NSAppearanceNameAqua
        }
    };
    let appearance =
        NSAppearance::appearanceNamed(name).expect("Standard macOS appearance missing");
    let pair = Cell::new(None);
    let resolve = StackBlock::new(|| {
        let (fill, ink) = if focused {
            (
                NSColor::selectedContentBackgroundColor(),
                NSColor::alternateSelectedControlTextColor(),
            )
        } else {
            (
                NSColor::unemphasizedSelectedContentBackgroundColor(),
                NSColor::unemphasizedSelectedTextColor(),
            )
        };
        pair.set(Some((srgb(&fill), srgb(&ink))));
    });
    appearance.performAsCurrentDrawingAppearance(&resolve);
    pair.get().expect("AppKit did not resolve selection colors")
}
fn srgb(color: &NSColor) -> Color32 {
    let c = color
        .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
        .expect("Selection color must support sRGB");
    let byte = |x: f64| (x.clamp(0., 1.) * 255.).round() as u8;
    Color32::from_rgba_unmultiplied(
        byte(c.redComponent()),
        byte(c.greenComponent()),
        byte(c.blueComponent()),
        byte(c.alphaComponent()),
    )
}
