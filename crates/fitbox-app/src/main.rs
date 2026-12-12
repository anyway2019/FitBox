#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod chart;
mod i18n;
mod map_view;
mod session;
mod tables;
mod theme;
mod views;

use std::path::PathBuf;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

fn main() {
    let files: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .collect();

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1440.), px(900.)),
                    cx,
                ))),
                window_min_size: Some(size(px(1080.), px(700.))),
                ..WindowOptions::default()
            };

            let files = files.clone();
            gpui_kit::open_window(options, cx, move |window, cx| {
                window.set_window_title("FitBox");
                cx.new(|cx| views::AppView::new(files, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
