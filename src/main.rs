mod api;
mod artwork;
mod browser;
mod collection;
mod collection_controller;
mod connection;
mod credentials;
mod demo;
mod diagnostics;
mod failure;
mod folders;
mod icons;
mod input;
mod keyboard;
mod layout;
mod library_controller;
mod library_loader;
mod likes;
mod likes_controller;
mod media;
mod models;
mod navigation;
mod playback_controller;
mod player;
mod queue;
mod requests;
mod session;
mod settings;
mod shortcuts;
mod slider;
#[cfg(test)]
mod test_http;
mod theme;
mod ui;
mod ui_components;

use gpui::{
    App, AppContext, Bounds, KeyBinding, Menu, MenuItem, WindowBounds, WindowOptions, actions, px,
    size,
};

actions!(still, [Quit]);

fn main() {
    diagnostics::init();
    let store = settings::SettingsStore::default();
    let settings = settings::Settings::from_store(store);
    let [width, height] = settings.value().window_size;
    gpui_platform::application()
        .with_assets(icons::Icons)
        .run(move |cx: &mut App| {
            cx.text_system()
                .add_fonts(vec![
                    std::borrow::Cow::Borrowed(include_bytes!(
                        "../assets/fonts/SourceSans3-Regular.ttf"
                    )),
                    std::borrow::Cow::Borrowed(include_bytes!(
                        "../assets/fonts/SourceSans3-Medium.ttf"
                    )),
                    std::borrow::Cow::Borrowed(include_bytes!(
                        "../assets/fonts/SourceSans3-Semibold.ttf"
                    )),
                ])
                .expect("bundled Source Sans 3 fonts are valid");
            settings.value().theme.apply(cx);
            input::init(cx);
            cx.on_action(|_: &Quit, cx| {
                diagnostics::event("Quit requested");
                cx.quit();
            });
            cx.bind_keys([KeyBinding::new(shortcuts::QUIT_BINDING, Quit, None)]);
            #[cfg(not(target_os = "macos"))]
            cx.bind_keys([KeyBinding::new("ctrl-q", Quit, None)]);
            cx.set_menus(vec![Menu {
                name: "Still".into(),
                items: vec![MenuItem::action("Quit Still", Quit)],
                disabled: false,
            }]);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    diagnostics::event("Last window closed");
                    cx.quit();
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
            let open_window = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(780.), px(640.))),
                    app_id: Some("com.still.player".into()),
                    ..Default::default()
                },
                move |window, cx| {
                    window.set_window_title("Still — Navidrome");
                    let view = cx.new(|cx| ui::PlayerView::new(window, cx, settings));
                    #[cfg(feature = "ui-tests")]
                    ui::start_ui_test(view.clone(), window, cx);
                    view
                },
            );
            cx.spawn(async move |_| {
                open_window.await.expect("Could not open the GPUI window");
            })
            .detach();
            cx.activate(true);
        });
}
