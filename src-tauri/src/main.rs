#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{fs, sync::Mutex, time::{Duration, Instant}};
use tauri::{menu::*, tray::*, AppHandle, Emitter, LogicalPosition, Manager, Monitor, PhysicalPosition, Rect, WebviewWindow, WindowEvent, Wry};
use tauri_plugin_autostart::ManagerExt;

#[derive(Default)]
struct Ui { compact: bool, blurred: Option<Instant>, skip_click: bool }
type Shared = Mutex<Ui>;

fn win(app: &AppHandle) -> WebviewWindow { app.get_webview_window("main").unwrap() }
fn is_open(app: &AppHandle) -> bool {
    let w = win(app);
    w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false)
}
fn just_blurred(app: &AppHandle) -> bool {
    app.state::<Shared>().lock().unwrap().blurred.is_some_and(|t| t.elapsed() < Duration::from_millis(300))
}
fn hide(app: &AppHandle) {
    let _ = app.emit("hidden", ());
    let _ = win(app).hide();
}
fn show(app: &AppHandle, compact: bool) {
    app.state::<Shared>().lock().unwrap().compact = compact;
    let w = win(app);
    let _ = w.set_skip_taskbar(compact);
    let _ = w.set_always_on_top(compact);
    let _ = w.unminimize();
    if !compact { let _ = w.center(); }
    let _ = app.emit("mode", compact);
    let _ = w.show();
    let _ = w.set_focus();
}
// Окно у значка: под ним (строка меню) или над ним (трей Windows).
// Возвращает точку значка внутри окна и направление, чтобы развернуть интерфейс из неё.
fn place(app: &AppHandle, icon: Rect, by_cursor: bool) -> Option<(f64, bool)> {
    let w = win(app);
    let mac = cfg!(target_os = "macos");
    // macOS считаем в логических точках, Windows в физических пикселях
    let unit = |m: &Monitor| if mac { m.scale_factor() } else { 1.0 };
    let k = unit(&app.primary_monitor().ok()??);
    let c = app.cursor_position().ok()?;
    let pos = icon.position.to_physical::<f64>(1.0);
    let m = app.available_monitors().ok()?.into_iter().find(|m| {
        let (p, s, u) = (m.position(), m.size(), unit(m));
        let (x, y) = (p.x as f64 / u, p.y as f64 / u);
        // Клик по Dock: курсор внизу экрана, поэтому монитор ищем по самому значку
        let (cx, cy) = if by_cursor { (c.x / k, c.y / k) } else { (pos.x / u, pos.y / u) };
        cx >= x && cx < x + s.width as f64 / u && cy >= y && cy < y + s.height as f64 / u
    })?;
    let u = unit(&m);
    let size = icon.size.to_physical::<f64>(1.0);
    let (ix, top, bottom) = ((pos.x + size.width / 2.0) / u, pos.y / u, (pos.y + size.height) / u);
    let own = w.outer_size().ok()?.to_logical::<f64>(w.scale_factor().ok()?);
    let to = m.scale_factor() / u;
    let (width, height, gap) = (own.width * to, own.height * to, 4.0 * to);
    let (left, mtop) = (m.position().x as f64 / u, m.position().y as f64 / u);
    let right = left + m.size().width as f64 / u;
    let x = (ix - width / 2.0).min(right - width - gap).max(left + gap);
    let below = top < mtop + m.size().height as f64 / u / 2.0;
    let y = if below { bottom + gap } else { top - height - gap };
    let _ = if mac {
        w.set_position(LogicalPosition::new(x, y))
    } else {
        w.set_position(PhysicalPosition::new(x, y))
    };
    Some(((ix - x) / to, below))
}

#[cfg(target_os = "macos")]
fn show_at_icon(app: &AppHandle) {
    let rect = app.tray_by_id("main").and_then(|t| t.rect().ok().flatten());
    match rect.and_then(|r| place(app, r, false)) {
        Some(anchor) => { let _ = app.emit("unfold", anchor); show(app, true) }
        None => show(app, false),
    }
}

fn lang(app: &AppHandle) -> String {
    app.path().app_config_dir().ok()
        .and_then(|d| fs::read_to_string(d.join("language")).ok())
        .unwrap_or_else(|| "ru".into())
}
fn set_lang(app: &AppHandle, l: &str) {
    if let Ok(d) = app.path().app_config_dir() {
        let _ = fs::create_dir_all(&d);
        let _ = fs::write(d.join("language"), l);
    }
    let _ = app.emit("lang", l);
}
fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let ru = lang(app) == "ru";
    let t = |a, b| if ru { a } else { b };
    let none = None::<&str>;
    let r = CheckMenuItem::with_id(app, "ru", "Русский", true, ru, none)?;
    let e = CheckMenuItem::with_id(app, "en", "English", true, !ru, none)?;
    let langs = Submenu::with_items(app, t("Язык", "Language"), true, &[&r, &e])?;
    let on = app.autolaunch().is_enabled().unwrap_or(false);
    let auto = CheckMenuItem::with_id(app, "auto", t("Автозапуск", "Launch at login"), true, on, none)?;
    let quit = MenuItem::with_id(app, "quit", t("Выход", "Quit"), true, none)?;
    Menu::with_items(app, &[&langs, &auto, &quit])
}

#[tauri::command]
fn ui_state(app: AppHandle) -> (bool, String) {
    let compact = app.state::<Shared>().lock().unwrap().compact;
    (compact, lang(&app))
}

fn main() {
    // Имя и аргумент как в 1.0.x, чтобы настроенный автозапуск продолжил работать
    let autostart = tauri_plugin_autostart::Builder::new().arg("--from-autostart").app_name("Регистр");
    #[cfg(target_os = "macos")]
    let autostart = autostart.macos_launcher(tauri_plugin_autostart::MacosLauncher::LaunchAgent);
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !args.iter().any(|a| a == "--from-autostart") { show(app, false) }
        }))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(autostart.build())
        .manage(Shared::default())
        .invoke_handler(tauri::generate_handler![ui_state])
        .setup(|app| {
            // macOS: живём только в строке меню, без значка в Dock
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let h = app.handle();
            TrayIconBuilder::with_id("main")
                .icon(h.default_window_icon().unwrap().clone())
                .tooltip("Регистр")
                .menu(&menu(h)?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| {
                    match e.id().as_ref() {
                        l @ ("ru" | "en") => set_lang(app, l),
                        "auto" => {
                            let a = app.autolaunch();
                            let _ = if a.is_enabled().unwrap_or(false) { a.disable() } else { a.enable() };
                        }
                        "quit" => app.exit(0),
                        _ => {}
                    }
                    if let (Some(tray), Ok(m)) = (app.tray_by_id("main"), menu(app)) {
                        let _ = tray.set_menu(Some(m));
                    }
                })
                .on_tray_icon_event(|tray, e| {
                    let TrayIconEvent::Click { button: MouseButton::Left, button_state, rect, .. } = e else { return };
                    let app = tray.app_handle();
                    // Нажатие на значок само снимает фокус: запоминаем это и не открываем окно заново
                    if button_state == MouseButtonState::Down {
                        let skip = just_blurred(app);
                        app.state::<Shared>().lock().unwrap().skip_click = skip;
                        return;
                    }
                    let skip = std::mem::take(&mut app.state::<Shared>().lock().unwrap().skip_click);
                    if skip { return }
                    if is_open(app) { return hide(app) }
                    if let Some(anchor) = place(app, rect, true) { let _ = app.emit("unfold", anchor); }
                    show(app, true)
                })
                .build(app)?;
            if !std::env::args().any(|a| a == "--from-autostart") { show(h, false) }
            Ok(())
        })
        .on_window_event(|w, e| {
            let app = w.app_handle();
            match e {
                WindowEvent::CloseRequested { api, .. } => { api.prevent_close(); hide(app) }
                WindowEvent::Focused(false) => {
                    let compact = app.state::<Shared>().lock().unwrap().compact;
                    if compact && is_open(app) {
                        app.state::<Shared>().lock().unwrap().blurred = Some(Instant::now());
                        hide(app)
                    }
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("failed to start")
        .run(|_app, _event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                if !just_blurred(_app) {
                    if is_open(_app) { hide(_app) } else { show_at_icon(_app) }
                }
            }
        });
}
