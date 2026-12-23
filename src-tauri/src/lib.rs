use tauri::{menu::{CheckMenuItem, Menu, MenuItem}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}, Manager};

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

fn show_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") { let _ = window.show(); let _ = window.set_focus(); }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use tauri_plugin_autostart::ManagerExt;
    #[cfg(target_os = "macos")]
    let autostart = tauri_plugin_autostart::Builder::new()
        .app_name("Регистр")
        .macos_launcher(tauri_plugin_autostart::MacosLauncher::LaunchAgent);
    #[cfg(not(target_os = "macos"))]
    let autostart = tauri_plugin_autostart::Builder::new().app_name("Регистр");
    tauri::Builder::default()
        .plugin(autostart.build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            let startup_enabled = app.autolaunch().is_enabled().unwrap_or(false);
            let startup = CheckMenuItem::with_id(app, "startup", "Запускать при старте системы", true, startup_enabled, None::<&str>)?;
            let startup_item = startup.clone();
            let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&startup, &quit])?;
            let handle = app.handle().clone();
            TrayIconBuilder::with_id("registretto-tray")
                .icon(tray_image())
                .tooltip("Регистр — изменение регистра текста")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "startup" => {
                        let enabled = startup_item.is_checked().unwrap_or(false);
                        if enabled { let _ = handle.autolaunch().enable(); } else { let _ = handle.autolaunch().disable(); }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event { show_window(tray.app_handle()); }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("ошибка запуска приложения");
}
