#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod chat;
mod routes;
use chrono::{TimeZone, Utc};
use dayboard_core::{
    model::{Actor, Command, ImportSummary, Response, WakeupKind},
    Core,
};
use std::sync::Arc;
use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_notification::NotificationExt;

struct State {
    core: tokio::sync::Mutex<Core>,
    changed: Arc<tokio::sync::Notify>,
    data_dir: std::path::PathBuf,
}
#[tauri::command]
async fn dispatch(
    app: tauri::AppHandle,
    state: tauri::State<'_, State>,
    command: Command,
) -> Result<Response, String> {
    let is_read = matches!(
        command,
        Command::ListPlaces
            | Command::ListDepartures
            | Command::ParseReminder { .. }
            | Command::PreviewDeparture { .. }
            | Command::PingDb
            | Command::Snapshot { .. }
            | Command::ParseQuickAdd { .. }
            | Command::PlanDay { .. }
            | Command::ListScheduleItems
            | Command::ListDailyReviews
            | Command::ListOccurrences { .. }
            | Command::ListAcademicEvents { .. }
            | Command::GetDayStatus { .. }
            | Command::ListConflicts { .. }
            | Command::WeekLoad { .. }
            | Command::PreviewPrepPlan { .. }
    );
    let autostart = match &command {
        Command::SaveSettings(settings) => Some(settings.autostart),
        _ => None,
    };
    // Never hold this lock across notification, tray or webview work: those
    // calls can block waiting for the UI thread, which would deadlock it.
    let (response, remaining) = {
        let mut core = state.core.lock().await;
        let response = core
            .execute(command, Actor::Ui, Utc::now())
            .map_err(|e| e.to_string())?;
        let remaining = if is_read {
            None
        } else {
            Some(core.today_count(Utc::now()).unwrap_or(0))
        };
        (response, remaining)
    };
    if let Some(remaining) = remaining {
        state.changed.notify_one();
        let _ = app.emit("dayboard:changed", ());
        update_tray(&app, remaining);
    }
    if let Some(enabled) = autostart {
        if let Err(error) = apply_autostart(enabled) {
            let _ = app.emit("dayboard:error", format!("Autostart: {error}"));
        }
    }
    Ok(response)
}
fn show(app: &tauri::AppHandle, label: &str) {
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        let _ = w.emit("dayboard:shown", ());
    }
}
fn apply_autostart(enabled: bool) -> Result<(), String> {
    if cfg!(debug_assertions) {
        if enabled {
            eprintln!("Autostart is only applied by packaged builds.");
        }
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    write_autostart(&exe, enabled)
}
#[cfg(target_os = "windows")]
fn write_autostart(exe: &std::path::Path, enabled: bool) -> Result<(), String> {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let mut command = std::process::Command::new("reg");
    if enabled {
        command.args(["add", key, "/v", "Dayboard", "/t", "REG_SZ", "/d"]);
        command.arg(exe.as_os_str());
        command.args(["/f"]);
    } else {
        command.args(["delete", key, "/v", "Dayboard", "/f"]);
    }
    let status = command
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|error| error.to_string())?;
    if enabled && !status.success() {
        return Err("Could not write the Windows autostart entry".into());
    }
    Ok(())
}
#[cfg(target_os = "macos")]
fn write_autostart(exe: &std::path::Path, enabled: bool) -> Result<(), String> {
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    let path =
        std::path::PathBuf::from(home).join("Library/LaunchAgents/dev.dayboard.desktop.plist");
    if enabled {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let escaped = exe
            .to_string_lossy()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let plist = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\"><dict>\n\
<key>Label</key><string>dev.dayboard.desktop</string>\n\
<key>ProgramArguments</key><array><string>{escaped}</string></array>\n\
<key>RunAtLoad</key><true/>\n\
</dict></plist>\n"
        );
        std::fs::write(&path, plist).map_err(|error| error.to_string())?;
    } else if path.exists() {
        std::fs::remove_file(&path).map_err(|error| error.to_string())?;
    }
    Ok(())
}
#[cfg(all(unix, not(target_os = "macos")))]
fn write_autostart(exe: &std::path::Path, enabled: bool) -> Result<(), String> {
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    let path = std::path::PathBuf::from(home).join(".config/autostart/dayboard.desktop");
    if enabled {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let exec = exe.to_string_lossy().replace('"', "\\\"");
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=Dayboard\nExec=\"{exec}\"\nX-GNOME-Autostart-enabled=true\n"
        );
        std::fs::write(&path, entry).map_err(|error| error.to_string())?;
    } else if path.exists() {
        std::fs::remove_file(&path).map_err(|error| error.to_string())?;
    }
    Ok(())
}
fn rolling_backup(core: &Core, data: &std::path::Path) {
    let directory = data.join("backups");
    if std::fs::create_dir_all(&directory).is_err() {
        return;
    }
    let stamp = Utc::now().format("%Y-%m-%d").to_string();
    let path = directory.join(format!("dayboard-{stamp}.sqlite3"));
    if !path.exists() {
        let _ = core.backup_to(&path);
    }
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&directory)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "sqlite3")
        })
        .collect();
    files.sort();
    while files.len() > 7 {
        let oldest = files.remove(0);
        let _ = std::fs::remove_file(oldest);
    }
}
#[tauri::command]
async fn export_data(state: tauri::State<'_, State>, kind: String) -> Result<String, String> {
    let (contents, extension) = {
        let core = state.core.lock().await;
        match kind.as_str() {
            "markdown" => (core.export_markdown().map_err(|e| e.to_string())?, "md"),
            _ => (core.export_json().map_err(|e| e.to_string())?, "json"),
        }
    };
    let directory = state.data_dir.join("exports");
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let stamp = Utc::now().format("%Y%m%d-%H%M%S");
    let path = directory.join(format!("dayboard-{stamp}.{extension}"));
    std::fs::write(&path, contents).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}
#[tauri::command]
async fn import_data(
    app: tauri::AppHandle,
    state: tauri::State<'_, State>,
    path: String,
) -> Result<ImportSummary, String> {
    let raw = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let (summary, remaining) = {
        let mut core = state.core.lock().await;
        let summary = core
            .import_json(&raw, Actor::Ui, Utc::now())
            .map_err(|e| e.to_string())?;
        (summary, core.today_count(Utc::now()).unwrap_or(0))
    };
    state.changed.notify_one();
    let _ = app.emit("dayboard:changed", ());
    update_tray(&app, remaining);
    Ok(summary)
}
fn percent_encode_path(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
#[tauri::command]
fn open_in_vscode(path: String) -> Result<(), String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("This project has no repository path yet".into());
    }
    if !std::path::Path::new(path).exists() {
        return Err(format!("Repository path does not exist: {path}"));
    }
    let normalized = percent_encode_path(&path.replace('\\', "/"));
    let file = if normalized.starts_with('/') {
        normalized
    } else {
        format!("/{normalized}")
    };
    let url = format!("vscode://file{file}");
    open_external(&url)
}

#[tauri::command]
fn open_releases() -> Result<(), String> {
    open_external("https://github.com/MohammadAli06/Dayboard/releases/latest")
}

#[tauri::command]
async fn check_for_updates() -> Result<dayboard_core::updates::UpdateStatus, String> {
    #[derive(serde::Deserialize)]
    struct Release {
        tag_name: String,
    }
    let release = reqwest::Client::builder()
        .user_agent("Dayboard")
        .timeout(std::time::Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?
        .get("https://api.github.com/repos/MohammadAli06/Dayboard/releases/latest")
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| e.to_string())?
        .json::<Release>()
        .await
        .map_err(|e| e.to_string())?;
    dayboard_core::updates::compare(env!("CARGO_PKG_VERSION"), &release.tag_name)
        .ok_or_else(|| "Invalid release version".into())
}

fn open_external(url: &str) -> Result<(), String> {
    let mut command;
    #[cfg(target_os = "windows")]
    {
        command = std::process::Command::new("rundll32");
        command.args(["url.dll,FileProtocolHandler", url]);
    }
    #[cfg(target_os = "macos")]
    {
        command = std::process::Command::new("open");
        command.arg(url);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        command = std::process::Command::new("xdg-open");
        command.arg(url);
    }
    command
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open link: {e}"))
}
fn update_tray(app: &tauri::AppHandle, remaining: usize) {
    let icon = remaining_icon(remaining);
    let tooltip = format!("Dayboard · {remaining} remaining today");
    let title = remaining.to_string();
    let handle = app.clone();
    // Tray handles are owned by the UI thread; marshalling the update keeps a
    // background reminder from blocking on Win32 SendMessage.
    let _ = app.run_on_main_thread(move || {
        if let Some(tray) = handle.tray_by_id("dayboard") {
            let _ = tray.set_icon(Some(icon));
            let _ = tray.set_tooltip(Some(tooltip));
            let _ = tray.set_title(Some(title));
        }
    });
}
fn remaining_icon(count: usize) -> tauri::image::Image<'static> {
    const DIGITS: [[u8; 5]; 11] = [
        [7, 5, 5, 5, 7],
        [2, 6, 2, 2, 7],
        [7, 1, 7, 4, 7],
        [7, 1, 7, 1, 7],
        [5, 5, 7, 1, 1],
        [7, 4, 7, 1, 7],
        [7, 4, 7, 5, 7],
        [7, 1, 1, 1, 1],
        [7, 5, 7, 5, 7],
        [7, 5, 7, 1, 7],
        [0, 2, 7, 2, 0],
    ];
    let label = if count > 99 {
        "99+".to_string()
    } else {
        count.to_string()
    };
    let scale = if label.len() > 2 { 2 } else { 3 };
    let width = label.len() * 4 * scale - scale;
    let mut pixels = [27, 32, 26, 255].repeat(32 * 32);
    for (i, ch) in label.chars().enumerate() {
        let glyph = &DIGITS[ch.to_digit(10).unwrap_or(10) as usize];
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..3 {
                if bits & (1 << (2 - col)) != 0 {
                    for dy in 0..scale {
                        for dx in 0..scale {
                            let x = (32 - width) / 2 + i * 4 * scale + col * scale + dx;
                            let y = (32 - 5 * scale) / 2 + row * scale + dy;
                            pixels[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4]
                                .copy_from_slice(&[196, 216, 165, 255]);
                        }
                    }
                }
            }
        }
    }
    tauri::image::Image::new_owned(pixels, 32, 32)
}
#[tauri::command]
async fn start_voice_typing(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, State>,
) -> Result<(), String> {
    let settings = state
        .core
        .lock()
        .await
        .settings()
        .map_err(|e| e.to_string())?;
    if window.label() != "main" || !settings.voice_typing || settings.providers.is_empty() {
        return Err(
            "Enable a provider and Windows voice typing in Preferences > Providers.".into(),
        );
    }
    #[cfg(windows)]
    return voice_shortcut(window.hwnd().map_err(|e| e.to_string())?.0);
    #[cfg(not(windows))]
    Err("Voice typing requires Windows.".into())
}

#[cfg(windows)]
fn voice_shortcut(hwnd: windows_sys::Win32::Foundation::HWND) -> Result<(), String> {
    use windows_sys::Win32::UI::{
        Input::KeyboardAndMouse::*, WindowsAndMessaging::GetForegroundWindow,
    };
    let key = |vk, flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let keys = [
        key(VK_LWIN, 0),
        key(VK_H, 0),
        key(VK_H, KEYEVENTF_KEYUP),
        key(VK_LWIN, KEYEVENTF_KEYUP),
    ];
    let size = std::mem::size_of::<INPUT>() as i32;
    // SAFETY: no caller-supplied keystrokes. The input slice lives through each synchronous call.
    unsafe {
        if GetForegroundWindow() != hwnd
            || [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN, VK_H]
                .iter()
                .any(|vk| GetAsyncKeyState(*vk as i32) < 0)
        {
            return Err("Focus Dayboard, release the keys and try the microphone again.".into());
        }
        let sent = SendInput(keys.len() as u32, keys.as_ptr(), size);
        if sent != keys.len() as u32 {
            if sent > 0 {
                let release = &keys[if sent == 2 { 2 } else { 3 }..];
                SendInput(release.len() as u32, release.as_ptr(), size);
            }
            return Err(
                "Could not open Windows voice typing. Focus Message and press Win+H.".into(),
            );
        }
    }
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app, "main")))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(|app, _, event| { if event.state() == ShortcutState::Pressed { show(app, "capture"); } }).build())
        .invoke_handler(tauri::generate_handler![
            dispatch,
            routes::google_routes_status,
            routes::set_google_routes_key,
            routes::clear_google_routes_key,
            routes::refresh_travel_estimate,
            routes::open_maps_directions,
            chat::ask_provider,
            start_voice_typing,
            open_in_vscode,
            check_for_updates,
            open_releases,
            export_data,
            import_data
        ])
        .setup(|app| {
            let data = std::env::var_os("DAYBOARD_DATA_DIR").map(std::path::PathBuf::from).unwrap_or(app.path().app_data_dir()?); std::fs::create_dir_all(&data)?;
            let mut core = Core::open(data.join("dayboard.sqlite3"))?;
            core.execute(Command::Rollover { dry_run: false }, Actor::Ui, Utc::now())?;
            rolling_backup(&core, &data);
            let settings = core.settings()?;
            let pending = core.reminders()?.iter().any(|r| r.pending);
            let remaining = core.today_count(Utc::now()).unwrap_or(0);
            let changed = Arc::new(tokio::sync::Notify::new());
            app.manage(State {core: tokio::sync::Mutex::new(core), changed: changed.clone(), data_dir: data.clone()});
            // Bundled pages can invoke dispatch immediately, even during setup.
            for window in &app.config().app.windows {
                tauri::WebviewWindowBuilder::from_config(app, window)?.build()?;
            }
            if pending {
                if let Some(w) = app.get_webview_window("alerts") { w.show()?; }
            }
            let open = tauri::menu::MenuItem::with_id(app, "open", "Open Dayboard", true, None::<&str>)?;
            let capture = tauri::menu::MenuItem::with_id(app, "capture", "Quick capture", true, None::<&str>)?;
            let quit = tauri::menu::MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = tauri::menu::Menu::with_items(app, &[&open, &capture, &quit])?;
            let icon = app.default_window_icon().cloned().ok_or("Missing application icon")?;
            tauri::tray::TrayIconBuilder::with_id("dayboard").icon(icon).menu(&menu).show_menu_on_left_click(true)
                .on_menu_event(|app, event| match event.id.as_ref() {"open" => show(app, "main"), "capture" => show(app, "capture"), "quit" => { let state = app.state::<State>(); if let Ok(core) = state.core.try_lock() { let _ = core.checkpoint(); } app.exit(0);}, _ => ()}).build(app)?;
            if let Err(e) = app.global_shortcut().register("CommandOrControl+Shift+Space") { eprintln!("Quick capture shortcut unavailable: {e}. Use the tray menu."); }
            update_tray(app.handle(), remaining);
            if settings.bridge_enabled {
                let handle = app.handle().clone();
                let changed_for_bridge = changed.clone();
                let notifier: dayboard_bridge::Notifier = Arc::new(move |_| {
                    changed_for_bridge.notify_one();
                    let _ = handle.emit("dayboard:changed", ());
                });
                match dayboard_bridge::start(
                    &data.join("dayboard.sqlite3"),
                    settings.bridge_port,
                    settings.bridge_token.clone(),
                    notifier,
                ) {
                    Ok(port) => eprintln!("Dayboard bridge listening on 127.0.0.1:{port}"),
                    Err(error) => {
                        eprintln!("Dayboard bridge failed to start: {error}");
                        let _ = app.emit(
                            "dayboard:error",
                            format!("Bridge failed to start: {error}"),
                        );
                    }
                }
            }
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    // No polling: mutations, next reminder, or local midnight are the only wakeups.
                    let now = Utc::now();
                    let (next, midnight, rolled, remaining) = {
                        let state = handle.state::<State>();
                        let mut core = state.core.lock().await;
                        let rolled = matches!(core.execute(Command::Rollover { dry_run: false }, Actor::Ui, now), Ok(Response::Tasks(tasks)) if !tasks.is_empty());
                        let tz = core.settings().ok().and_then(|s| s.timezone.parse::<chrono_tz::Tz>().ok()).unwrap_or(chrono_tz::UTC);
                        let tomorrow = now.with_timezone(&tz).date_naive().succ_opt().unwrap();
                        // Midnight can be skipped in some zones; choose the first valid local hour.
                        let boundary = (0..24).find_map(|h| tz.from_local_datetime(&tomorrow.and_hms_opt(h,0,0).unwrap()).earliest()).unwrap().with_timezone(&Utc);
                        (core.next_wakeup().ok().flatten(), boundary, rolled, core.today_count(now).unwrap_or(0))
                    };
                    if rolled { let _ = handle.emit("dayboard:changed", ()); }
                    update_tray(&handle, remaining);
                    let wake = next.as_ref().map(|wakeup| wakeup.at).unwrap_or(midnight).min(midnight);
                    let delay = (wake - Utc::now()).to_std().unwrap_or_default();
                    tokio::select! { _ = changed.notified() => continue, _ = tokio::time::sleep(delay) => {} }
                    let now = Utc::now();

                    let state = handle.state::<State>();
                    let mut storage_failed = false;
                    let mut core = state.core.lock().await;
                    let due = core.wakeup_at(now).ok().flatten().filter(|w| w.at <= now);
                    if let Some(w) = due {
                        // Claim under the lock, then release it before any OS or HTTP work.
                        let refresh = w.kind == WakeupKind::TravelRefresh;
                        let saved = if refresh {
                            core.mark_wakeup_delivered(&w, now)
                        } else {
                            core.deliver_alert(&w, now)
                        };
                        drop(core);
                        if let Err(e) = saved {
                            storage_failed = true;
                            let _ = handle.emit("dayboard:error", format!("Could not save alert: {e}"));
                        } else if refresh {
                            let app = handle.clone();
                            tauri::async_runtime::spawn(async move {
                                if let Err(e) = routes::live(&app, &w.entity_id).await {
                                    let _ = app.emit("dayboard:error", e);
                                }
                            });
                        } else {
                            if let Some(window) = handle.get_webview_window("alerts") {
                                let _ = window.show();
                                let _ = window.unminimize();
                                let _ = window.emit("dayboard:shown", ());
                            }
                            if handle.notification().builder().title("Dayboard reminder").body(&w.title).show().is_err() {
                                let _ = handle.emit("dayboard:error", "System notifications unavailable. Your alert is in Reminders.");
                            }
                        }
                    } else {
                        drop(core);
                    }
                    let remaining = {
                        let state = handle.state::<State>();
                        let mut core = state.core.lock().await;
                        let _ = core.execute(Command::Rollover {dry_run:false}, Actor::Ui, Utc::now());
                        core.today_count(Utc::now()).unwrap_or(0)
                    };
                    update_tray(&handle, remaining); let _ = handle.emit("dayboard:changed", ());
                    if storage_failed { changed.notified().await; }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| { if let tauri::WindowEvent::CloseRequested { api, .. } = event { api.prevent_close(); let _ = window.hide(); } })
        .run(tauri::generate_context!()).expect("Dayboard failed to start");
}

#[test]
fn windows_wait_for_command_state() {
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    let windows = config["app"]["windows"].as_array().unwrap();
    for label in ["main", "capture"] {
        assert!(windows.iter().any(|window| window["label"] == label));
    }
    for window in windows {
        assert_eq!(window["create"], false, "early startup for {window}");
    }
}
