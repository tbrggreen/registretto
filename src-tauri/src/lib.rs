use std::sync::{atomic::{AtomicBool, Ordering}, Arc};
use tauri::{menu::{CheckMenuItem, Menu, MenuItem, Submenu}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize};

const WINDOW_WIDTH: f64 = 500.0;
const TRAY_HEIGHT: f64 = 302.0;
const CENTERED_HEIGHT: f64 = 336.0;

#[cfg(not(target_os = "macos"))]
fn tray_image() -> tauri::image::Image<'static> {
    let mut px = vec![0u8; 32 * 32 * 4];
    for y in 0..32 { for x in 0..32 {
        let i = (y * 32 + x) * 4;
        // Rounded blue tile with a white, compact “A” glyph.
        let dx = if x < 5 { 5 - x } else if x > 26 { x - 26 } else { 0 };
        let dy = if y < 5 { 5 - y } else if y > 26 { y - 26 } else { 0 };
        if dx * dx + dy * dy <= 25 {
            px[i..i+4].copy_from_slice(&[76, 110, 245, 255]);
            let ax = x as i32; let ay = y as i32;
            if ((ax - 16).abs() <= 2 && ay >= 9 && ay <= 23) ||
               (ay >= 15 && ay <= 17 && ax >= 10 && ax <= 22) ||
               ((ax - 16).abs() >= 3 && (ax - 16).abs() <= 6 && ay >= 15 && ay <= 19) {
                px[i..i+4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
    }}
    tauri::image::Image::new_owned(px, 32, 32)
}

#[cfg(target_os = "macos")]
fn mac_tray_image() -> tauri::image::Image<'static> {
    // Compact 18×18 menu-bar version of the app's blue tile and white A icon.
    const A: [&str; 7] = ["01110", "10001", "10001", "11111", "10001", "10001", "10001"];
    let mut px = vec![0u8; 18 * 18 * 4];
    for y in 0..18 {
        for x in 0..18 {
            let dx = if x < 4 { 4 - x } else if x > 13 { x - 13 } else { 0 };
            let dy = if y < 4 { 4 - y } else if y > 13 { y - 13 } else { 0 };
            if dx * dx + dy * dy <= 16 {
                let i = (y * 18 + x) * 4;
                px[i..i + 4].copy_from_slice(&[76, 110, 245, 255]);
            }
        }
    }
    for (row, line) in A.iter().enumerate() {
        for (column, bit) in line.bytes().enumerate() {
            if bit == b'1' {
                for dy in 0..2 {
                    for dx in 0..2 {
                        let i = ((2 + row * 2 + dy) * 18 + 4 + column * 2 + dx) * 4;
                        px[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
                    }
                }
            }
        }
    }
    tauri::image::Image::new_owned(px, 18, 18)
}

fn show_centered_window(app: &tauri::AppHandle, centered_mode: &AtomicBool) {
    centered_mode.store(true, Ordering::Relaxed);
    #[cfg(target_os = "macos")]
    let _ = app.set_dock_visibility(true);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.set_size(LogicalSize::new(WINDOW_WIDTH, CENTERED_HEIGHT));
        let _ = window.set_always_on_top(false);
        let _ = window.center();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = app.emit("presentation-mode", "center");
    }
}

fn toggle_tray_window(app: &tauri::AppHandle, tray_rect: tauri::Rect, centered_mode: &AtomicBool) {
    if let Some(window) = app.get_webview_window("main") {
        let visible = window.is_visible().unwrap_or(false);
        let minimized = window.is_minimized().unwrap_or(false);
        if visible && !minimized && window.is_focused().unwrap_or(false) {
            let _ = window.hide();
            return;
        }

        centered_mode.store(false, Ordering::Relaxed);
        #[cfg(target_os = "macos")]
        let _ = app.set_dock_visibility(true);
        let _ = window.unminimize();
        let _ = window.set_size(LogicalSize::new(WINDOW_WIDTH, TRAY_HEIGHT));
        let _ = window.set_always_on_top(true);
        let scale = window.scale_factor().unwrap_or(1.0);
        let tray_position: PhysicalPosition<i32> = tray_rect.position.to_physical(scale);
        let tray_size: PhysicalSize<u32> = tray_rect.size.to_physical(scale);
        let size = window.outer_size().unwrap_or(PhysicalSize::new(500, 365));
        let mut x: i32 = tray_position.x + (tray_size.width as i32 - size.width as i32) / 2;
        #[cfg(target_os = "macos")]
        let mut y: i32 = tray_position.y + tray_size.height as i32;
        #[cfg(not(target_os = "macos"))]
        let mut y: i32 = tray_position.y - size.height as i32;

        if let Ok(monitors) = window.available_monitors() {
            let center_x = tray_position.x + tray_size.width as i32 / 2;
            let center_y = tray_position.y + tray_size.height as i32 / 2;
            if let Some(monitor) = monitors.iter().find(|monitor| {
                let p = monitor.position();
                let s = monitor.size();
                center_x >= p.x && center_x < p.x + s.width as i32 && center_y >= p.y && center_y < p.y + s.height as i32
            }) {
                let p = monitor.position();
                let s = monitor.size();
                x = x.clamp(p.x, (p.x + s.width as i32 - size.width as i32).max(p.x));
                y = y.clamp(p.y, (p.y + s.height as i32 - size.height as i32).max(p.y));
            }
        }

        let _ = window.set_position(PhysicalPosition::new(x, y));
        let _ = window.show();
        let _ = window.set_focus();
        let _ = app.emit("presentation-mode", "tray");
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use tauri_plugin_autostart::ManagerExt;
    let centered_mode = Arc::new(AtomicBool::new(true));
    let single_instance_mode = Arc::clone(&centered_mode);
    let setup_mode = Arc::clone(&centered_mode);
    let focus_mode = Arc::clone(&centered_mode);
    let tray_mode = Arc::clone(&centered_mode);
    let reopen_mode = Arc::clone(&centered_mode);
    #[cfg(target_os = "macos")]
    let autostart = tauri_plugin_autostart::Builder::new()
        .arg("--from-autostart")
        .app_name("Регистр")
        .macos_launcher(tauri_plugin_autostart::MacosLauncher::LaunchAgent);
    #[cfg(not(target_os = "macos"))]
    let autostart = tauri_plugin_autostart::Builder::new().arg("--from-autostart").app_name("Регистр");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(move |app, args, _cwd| {
            if args.iter().any(|arg| arg == "--from-autostart") { return; }
            show_centered_window(app, &single_instance_mode);
        }))
        .plugin(autostart.build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.handle().set_dock_visibility(true)?;
            let config_dir = app.path().app_config_dir()?;
            std::fs::create_dir_all(&config_dir)?;
            let language_path = config_dir.join("language");
            let language = std::fs::read_to_string(&language_path).unwrap_or_default();
            let english = language.trim() == "en";
            let startup_enabled = app.autolaunch().is_enabled().unwrap_or(false);
            let launched_from_autostart = std::env::args().any(|arg| arg == "--from-autostart");
            if let Some(window) = app.get_webview_window("main") {
                if launched_from_autostart {
                    setup_mode.store(false, Ordering::Relaxed);
                } else {
                    let _ = window.set_size(LogicalSize::new(WINDOW_WIDTH, CENTERED_HEIGHT));
                    let _ = window.center();
                    let _ = window.show();
                }
            }
            let startup_label = if english { "Launch at login" } else { "Запускать при старте системы" };
            let quit_label = if english { "Quit" } else { "Выход" };
            let startup = CheckMenuItem::with_id(app, "startup", startup_label, true, startup_enabled, None::<&str>)?;
            let startup_item = startup.clone();
            let show_window = MenuItem::with_id(app, "show-window", if english { "Show window" } else { "Показать окно" }, true, None::<&str>)?;
            let show_window_text = show_window.clone();
            let language_ru = CheckMenuItem::with_id(app, "language-ru", "Русский", true, !english, None::<&str>)?;
            let language_en = CheckMenuItem::with_id(app, "language-en", "English", true, english, None::<&str>)?;
            let language_menu = Submenu::with_items(app, if english { "Language" } else { "Язык / Language" }, true, &[&language_ru, &language_en])?;
            let quit = MenuItem::with_id(app, "quit", quit_label, true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&startup, &show_window, &language_menu, &quit])?;
            let handle = app.handle().clone();
            let startup_text = startup.clone();
            let quit_text = quit.clone();
            let language_title = language_menu.clone();
            let ru_item = language_ru.clone();
            let en_item = language_en.clone();
            let saved_language_path = language_path.clone();
            let open_window_mode = Arc::clone(&setup_mode);
            let tooltip_text = if english { "Register — text case converter" } else { "Регистр — изменение регистра текста" };
            #[cfg(target_os = "macos")]
            let tray_builder = TrayIconBuilder::with_id("registretto-tray").icon(mac_tray_image());
            #[cfg(not(target_os = "macos"))]
            let tray_builder = TrayIconBuilder::with_id("registretto-tray").icon(tray_image());
            tray_builder
                .tooltip(tooltip_text)
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "startup" => {
                        let enabled = startup_item.is_checked().unwrap_or(false);
                        if enabled { let _ = handle.autolaunch().enable(); } else { let _ = handle.autolaunch().disable(); }
                    }
                    "show-window" => {
                        show_centered_window(app, &open_window_mode);
                    }
                    "language-ru" | "language-en" => {
                        let english = event.id().as_ref() == "language-en";
                        let _ = ru_item.set_checked(!english);
                        let _ = en_item.set_checked(english);
                        let _ = startup_text.set_text(if english { "Launch at login" } else { "Запускать при старте системы" });
                        let _ = quit_text.set_text(if english { "Quit" } else { "Выход" });
                        let _ = show_window_text.set_text(if english { "Show window" } else { "Показать окно" });
                        let _ = language_title.set_text(if english { "Language" } else { "Язык / Language" });
                        if let Some(tray) = app.tray_by_id("registretto-tray") {
                            let _ = tray.set_tooltip(Some(if english { "Register — text case converter" } else { "Регистр — изменение регистра текста" }));
                        }
                        let _ = std::fs::write(&saved_language_path, if english { "en" } else { "ru" });
                        let _ = app.emit("language-changed", if english { "en" } else { "ru" });
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(move |tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, rect, .. } = event { toggle_tray_window(tray.app_handle(), rect, &tray_mode); }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(move |window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
            if let tauri::WindowEvent::Focused(false) = event {
                if !focus_mode.load(Ordering::Relaxed) {
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("ошибка запуска приложения")
        .run(move |app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { has_visible_windows, .. } = event {
                if has_visible_windows {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.hide();
                    }
                } else {
                    show_centered_window(app, &reopen_mode);
                }
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (&app, &event, &reopen_mode);
        });
}
