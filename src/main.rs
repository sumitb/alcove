#[cfg(target_os = "macos")]
mod appearance;
#[cfg(target_os = "macos")]
mod icons;
mod browser;
mod files;
mod search;
use eframe::egui::*;
fn main() -> eframe::Result {
    let shot = std::env::args_os()
        .skip_while(|a| a != "--screenshot")
        .nth(1);
    #[cfg(target_os = "macos")]
    {
        extern "C" {
            fn setiopolicy_np(kind: i32, scope: i32, policy: i32) -> i32;
        }
        // Avoid downloading cloud placeholders during metadata scans.
        if unsafe { setiopolicy_np(3, 0, 1) } != 0 {
            eprintln!(
                "Cloud placeholder policy unavailable: {}",
                std::io::Error::last_os_error()
            )
        }
    }
    let mut opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1080., 680.])
            .with_min_inner_size([780., 440.]),
        ..Default::default()
    };
    if shot.is_some() {
        opts.viewport = opts.viewport.with_active(false);
        #[cfg(windows)]
        {
            opts.viewport = opts.viewport.with_window_level(WindowLevel::AlwaysOnBottom);
        }
        #[cfg(target_os = "macos")]
        {
            opts.event_loop_builder = Some(Box::new(|b| {
                use winit::platform::macos::EventLoopBuilderExtMacOS;
                b.with_activate_ignoring_other_apps(false);
            }));
        }
    }
    eframe::run_native(
        "Alcove",
        opts,
        Box::new(move |cc| {
            let mut fonts = FontDefinitions::default();
            egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
            cc.egui_ctx.set_fonts(fonts);
            cc.egui_ctx.set_theme(ThemePreference::System);
            cc.egui_ctx.style_mut_of(Theme::Dark, |style| {
                let v = &mut style.visuals;
                v.window_fill = Color32::from_rgb(36, 41, 51);
                v.extreme_bg_color = Color32::from_rgb(20, 24, 31);
                v.widgets.inactive.bg_fill = Color32::from_rgb(47, 54, 66);
                v.widgets.inactive.weak_bg_fill = v.widgets.inactive.bg_fill;
                v.widgets.hovered.weak_bg_fill = Color32::from_rgb(58, 69, 86);
                v.selection.bg_fill = Color32::from_rgb(40, 84, 138);
            });
            Ok(Box::new(browser::Browser::new(
                &cc.egui_ctx,
                shot.map(Into::into),
            )))
        }),
    )
}
