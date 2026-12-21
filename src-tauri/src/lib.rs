use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;
#[cfg(desktop)]
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
#[cfg(desktop)]
use tauri_plugin_updater::UpdaterExt;

#[cfg(desktop)]
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};

#[cfg(desktop)]
use serde::{Deserialize, Serialize};
#[cfg(desktop)]
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    webview::{NewWindowResponse, PermissionKind, PermissionResponse},
    Manager, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
#[cfg(desktop)]
use tauri_plugin_opener::OpenerExt;

#[cfg(desktop)]
const STATE_FILE_NAME: &str = "native-state.json";

#[cfg(desktop)]
const NATIVE_BRIDGE_SCRIPT: &str = r#"
(function () {
  const internals = window.__TAURI_INTERNALS__;
  if (!internals || typeof internals.invoke !== 'function') return;
  if (window.__LINOA_NATIVE_BRIDGE__) return;
  window.__LINOA_NATIVE_BRIDGE__ = true;
  const permission = 'granted';
  class NativeNotification {
    static get permission() { return permission; }
    static requestPermission() { return Promise.resolve(permission); }
    constructor(title, options) {
      this.title = String(title == null ? '' : title);
      this.body = String(options && options.body != null ? options.body : '');
      this.tag = options && options.tag;
      this.onclick = null;
      this.onclose = null;
      this.onerror = null;
      this.closed = false;
      Promise.resolve(internals.invoke('native_notify', { title: this.title, body: this.body })).catch((err) => {
        if (typeof this.onerror === 'function') {
          try { this.onerror(err); } catch (_) {}
        }
      });
    }
    close() { this.closed = true; }
    addEventListener(type, callback) {
      if (type === 'click') this.onclick = callback;
      else if (type === 'close') this.onclose = callback;
      else if (type === 'error') this.onerror = callback;
    }
    removeEventListener(type) {
      if (type === 'click') this.onclick = null;
      else if (type === 'close') this.onclose = null;
      else if (type === 'error') this.onerror = null;
    }
  }
  try {
    Object.defineProperty(window, 'Notification', {
      value: NativeNotification,
      configurable: true,
      writable: true,
    });
  } catch (_) {
    try { window.Notification = NativeNotification; } catch (_) {}
  }
})();
"#;

#[tauri::command]
fn native_notify(app: AppHandle, title: String, body: String) -> Result<(), String> {
    let title = if title.trim().is_empty() {
        "Linoa".to_string()
    } else {
        title
    };
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|err| err.to_string())
}

#[cfg(desktop)]
#[derive(Debug, Default, Serialize, Deserialize)]
struct PersistedState {
    last_server: Option<String>,
}

#[cfg(desktop)]
struct NativeState {
    current_origin: Mutex<Option<String>>,
    state_path: PathBuf,
    quitting: AtomicBool,
    tray_available: AtomicBool,
}

#[cfg(desktop)]
fn launcher_url() -> &'static str {
    if cfg!(target_os = "windows") {
        "http://tauri.localhost/"
    } else {
        "tauri://localhost/"
    }
}

#[cfg(desktop)]
fn is_launcher_url(url: &Url) -> bool {
    if url.scheme() == "tauri" {
        return true;
    }
    matches!(url.scheme(), "http" | "https") && matches!(url.host_str(), Some("tauri.localhost"))
}

#[cfg(desktop)]
fn server_origin(url: &Url) -> Option<String> {
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return None;
    }
    let origin = url.origin().ascii_serialization();
    if origin == "null" {
        None
    } else {
        Some(origin)
    }
}

#[cfg(desktop)]
fn normalize_server_origin(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        let host_part = trimmed.split('/').next().unwrap_or("");
        let local = host_part.starts_with("localhost")
            || host_part.starts_with("127.")
            || host_part.starts_with("[::1]");
        format!("{}://{}", if local { "http" } else { "https" }, trimmed)
    };
    let url = Url::parse(&candidate).ok()?;
    server_origin(&url)
}

#[cfg(desktop)]
fn server_from_args(args: &[String]) -> Option<String> {
    let mut index = 1;
    while index < args.len() {
        let arg = &args[index];
        if arg == "--server" {
            if let Some(value) = args.get(index + 1) {
                return normalize_server_origin(value);
            }
        }
        if let Some(value) = arg.strip_prefix("--server=") {
            return normalize_server_origin(value);
        }
        if arg.starts_with("http://") || arg.starts_with("https://") {
            if let Some(origin) = normalize_server_origin(arg) {
                return Some(origin);
            }
        }
        index += 1;
    }
    None
}

#[cfg(desktop)]
fn load_last_server(path: &Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let parsed: PersistedState = serde_json::from_str(&raw).ok()?;
    parsed.last_server.and_then(|value| normalize_server_origin(&value))
}

#[cfg(desktop)]
fn save_last_server(path: &Path, origin: &str) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let Ok(data) = serde_json::to_vec(&PersistedState {
        last_server: Some(origin.to_string()),
    }) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, data).is_ok() {
        let _ = fs::rename(&tmp, path);
    }
}

#[cfg(desktop)]
fn show_window(window: &tauri::WebviewWindow) {
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

#[cfg(desktop)]
fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        show_window(&window);
    }
}

#[cfg(desktop)]
fn open_launcher(app: &AppHandle) {
    let state = app.state::<NativeState>();
    if let Ok(mut current) = state.current_origin.lock() {
        *current = None;
    }
    if let Some(window) = app.get_webview_window("main") {
        show_window(&window);
        if let Ok(url) = Url::parse(launcher_url()) {
            let _ = window.navigate(url);
        }
    }
}

#[cfg(desktop)]
fn open_server(app: &AppHandle, origin: &str) {
    let state = app.state::<NativeState>();
    if let Ok(mut current) = state.current_origin.lock() {
        *current = Some(origin.to_string());
    }
    let path = state.state_path.clone();
    save_last_server(&path, origin);
    if let Some(window) = app.get_webview_window("main") {
        show_window(&window);
        if let Ok(url) = Url::parse(origin) {
            let _ = window.navigate(url);
        }
    }
}

#[cfg(desktop)]
fn quit_app(app: &AppHandle) {
    app.state::<NativeState>()
        .quitting
        .store(true, Ordering::SeqCst);
    app.exit(0);
}

#[cfg(desktop)]
fn check_for_updates(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let updater = match app.updater() {
            Ok(updater) => updater,
            Err(err) => {
                let _ = app
                    .dialog()
                    .message(format!("更新を確認できませんでした: {err}"))
                    .title("Linoa の更新")
                    .kind(MessageDialogKind::Error)
                    .buttons(MessageDialogButtons::Ok)
                    .show(|_| {});
                return;
            }
        };
        match updater.check().await {
            Ok(Some(update)) => {
                let version = update.version.clone();
                let notes = update.body.clone().unwrap_or_default();
                let message = if notes.trim().is_empty() {
                    format!("Linoa {version} が利用可能です。今すぐ更新しますか？")
                } else {
                    format!(
                        "Linoa {version} が利用可能です。

{}

今すぐ更新しますか？",
                        notes.trim()
                    )
                };
                let handle = app.clone();
                app.dialog()
                    .message(message)
                    .title("Linoa の更新")
                    .kind(MessageDialogKind::Info)
                    .buttons(MessageDialogButtons::OkCancelCustom(
                        "今すぐ更新".into(),
                        "後で".into(),
                    ))
                    .show(move |accepted| {
                        if !accepted {
                            return;
                        }
                        let install_handle = handle.clone();
                        tauri::async_runtime::spawn(async move {
                            let result = match install_handle.updater() {
                                Ok(updater) => match updater.check().await {
                                    Ok(Some(update)) => {
                                        update.download_and_install(|_, _| {}, || {}).await
                                    }
                                    Ok(None) => Ok(()),
                                    Err(err) => Err(err),
                                },
                                Err(err) => Err(err),
                            };
                            match result {
                                Ok(()) => {
                                    #[cfg(windows)]
                                    {
                                        // The Windows installer relaunches the app after installing.
                                    }
                                    #[cfg(not(windows))]
                                    {
                                        install_handle.restart();
                                    }
                                }
                                Err(err) => {
                                    let _ = install_handle
                                        .dialog()
                                        .message(format!("更新のインストールに失敗しました: {err}"))
                                        .title("Linoa の更新")
                                        .kind(MessageDialogKind::Error)
                                        .buttons(MessageDialogButtons::Ok)
                                        .show(|_| {});
                                }
                            }
                        });
                    });
            }
            Ok(None) => {
                let _ = app
                    .dialog()
                    .message(format!("最新版です（v{}）。", env!("CARGO_PKG_VERSION")))
                    .title("Linoa の更新")
                    .kind(MessageDialogKind::Info)
                    .buttons(MessageDialogButtons::Ok)
                    .show(|_| {});
            }
            Err(err) => {
                let _ = app
                    .dialog()
                    .message(format!("更新を確認できませんでした: {err}"))
                    .title("Linoa の更新")
                    .kind(MessageDialogKind::Error)
                    .buttons(MessageDialogButtons::Ok)
                    .show(|_| {});
            }
        }
    });
}

#[cfg(desktop)]
fn handle_navigation(app: &AppHandle, url: &Url) -> bool {
    if is_launcher_url(url) {
        let state = app.state::<NativeState>();
        if let Ok(mut current) = state.current_origin.lock() {
            *current = None;
        }
        return true;
    }
    match url.scheme() {
        "http" | "https" => {
            let Some(origin) = server_origin(url) else {
                return false;
            };
            let state = app.state::<NativeState>();
            let mut current = state.current_origin.lock().unwrap_or_else(|e| e.into_inner());
            if current.is_none() {
                *current = Some(origin.clone());
                let path = state.state_path.clone();
                drop(current);
                save_last_server(&path, &origin);
                true
            } else if current.as_deref() == Some(origin.as_str()) {
                true
            } else {
                drop(current);
                let _ = app.opener().open_url(url.as_str(), None::<&str>);
                false
            }
        }
        _ => {
            let _ = app.opener().open_url(url.as_str(), None::<&str>);
            false
        }
    }
}

#[cfg(desktop)]
fn configure_app_menu(app: &mut tauri::App) -> tauri::Result<()> {
    let handle = app.handle();
    let reload = MenuItem::with_id(handle, "reload", "Reload", true, Some("CmdOrCtrl+R"))?;
    let fullscreen = MenuItem::with_id(
        handle,
        "fullscreen",
        "Toggle Fullscreen",
        true,
        Some("F11"),
    )?;
    let open_browser = MenuItem::with_id(
        handle,
        "open-browser",
        "Open in Browser",
        true,
        Some("CmdOrCtrl+Shift+B"),
    )?;
    let selector = MenuItem::with_id(
        handle,
        "selector",
        "Server Selector",
        true,
        Some("CmdOrCtrl+Shift+O"),
    )?;
    let check_updates = MenuItem::with_id(
        handle,
        "check-updates",
        "Check for Updates…",
        true,
        None::<&str>,
    )?;
    let separator = PredefinedMenuItem::separator(handle)?;
    let separator_two = PredefinedMenuItem::separator(handle)?;
    let quit = MenuItem::with_id(handle, "quit", "Quit Linoa", true, Some("CmdOrCtrl+Q"))?;
    let menu = Menu::with_items(
        handle,
        &[
            &reload,
            &fullscreen,
            &open_browser,
            &separator,
            &selector,
            &check_updates,
            &separator_two,
            &quit,
        ],
    )?;
    app.set_menu(menu)?;
    Ok(())
}

#[cfg(desktop)]
fn setup_tray(app: &mut tauri::App) -> tauri::Result<()> {
    let handle = app.handle();
    let show = MenuItem::with_id(handle, "tray-show", "Show Linoa", true, None::<&str>)?;
    let selector = MenuItem::with_id(
        handle,
        "tray-selector",
        "Server Selector",
        true,
        None::<&str>,
    )?;
    let separator = PredefinedMenuItem::separator(handle)?;
    let quit = MenuItem::with_id(handle, "tray-quit", "Quit Linoa", true, None::<&str>)?;
    let menu = Menu::with_items(handle, &[&show, &selector, &separator, &quit])?;
    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("Linoa")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "tray-show" => show_main_window(app),
            "tray-selector" => open_launcher(app),
            "tray-quit" => quit_app(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => show_main_window(tray.app_handle()),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

#[cfg(desktop)]
fn setup_desktop(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let state_path = app
        .path()
        .app_data_dir()
        .map(|dir| dir.join(STATE_FILE_NAME))
        .unwrap_or_else(|_| PathBuf::from(STATE_FILE_NAME));
    let args: Vec<String> = std::env::args().collect();
    let force_selector = args
        .iter()
        .any(|arg| arg == "--selector" || arg == "--server-selector");
    let cli_server = server_from_args(&args);
    let restored = if force_selector {
        None
    } else {
        cli_server
            .clone()
            .or_else(|| load_last_server(&state_path))
    };
    if let Some(origin) = cli_server.as_deref() {
        save_last_server(&state_path, origin);
    }
    app.manage(NativeState {
        current_origin: Mutex::new(restored.clone()),
        state_path,
        quitting: AtomicBool::new(false),
        tray_available: AtomicBool::new(false),
    });

    configure_app_menu(app)?;
    if setup_tray(app).is_ok() {
        app.state::<NativeState>()
            .tray_available
            .store(true, Ordering::SeqCst);
    }

    let handle = app.handle().clone();
    let action_handle = handle.clone();
    let _ = app.notification().on_action(move |action| {
        if action.action_id() == "tap" {
            show_main_window(&action_handle);
        }
    });

    // Fallback for runs that bypass the Tauri CLI platform config merge (for
    // example `cargo run` directly): the config-created window already exists.
    if app.get_webview_window("main").is_some() {
        return Ok(());
    }

    let initial_url = match restored {
        Some(origin) => WebviewUrl::External(Url::parse(&origin)?),
        None => WebviewUrl::App("index.html".into()),
    };
    let nav_handle = handle.clone();
    let perm_handle = handle.clone();
    let new_window_handle = handle.clone();
    let window = WebviewWindowBuilder::new(app, "main", initial_url)
        .title("Linoa")
        .inner_size(1280.0, 820.0)
        .min_inner_size(900.0, 600.0)
        .resizable(true)
        .center()
        .initialization_script(NATIVE_BRIDGE_SCRIPT)
        .on_permission_request(move |webview, kind| {
            let trusted = webview
                .url()
                .ok()
                .and_then(|url| server_origin(&url))
                .map(|origin| {
                    let state = perm_handle.state::<NativeState>();
                    let current = state
                        .current_origin
                        .lock()
                        .map(|guard| guard.clone())
                        .unwrap_or(None);
                    current.as_deref() == Some(origin.as_str())
                })
                .unwrap_or(false);
            if !trusted {
                return PermissionResponse::Deny;
            }
            match kind {
                PermissionKind::Microphone
                | PermissionKind::Camera
                | PermissionKind::Notifications
                | PermissionKind::DisplayCapture
                | PermissionKind::ClipboardRead
                | PermissionKind::Autoplay => PermissionResponse::Allow,
                _ => PermissionResponse::Default,
            }
        })
        .on_navigation(move |url| handle_navigation(&nav_handle, url))
        .on_new_window(move |url, _features| {
            if matches!(url.scheme(), "http" | "https" | "mailto" | "tel") {
                let _ = new_window_handle
                    .opener()
                    .open_url(url.as_str(), None::<&str>);
            }
            NewWindowResponse::Deny
        })
        .build()?;
    let _ = window.set_focus();
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();

    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
        if argv
            .iter()
            .any(|arg| arg == "--selector" || arg == "--server-selector")
        {
            open_launcher(app);
            return;
        }
        if let Some(origin) = server_from_args(&argv) {
            open_server(app, &origin);
        } else {
            show_main_window(app);
        }
    }));

    let builder = builder
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![native_notify]);

    #[cfg(desktop)]
    let builder = builder
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::SIZE
                        | tauri_plugin_window_state::StateFlags::POSITION
                        | tauri_plugin_window_state::StateFlags::MAXIMIZED
                        | tauri_plugin_window_state::StateFlags::FULLSCREEN,
                )
                .build(),
        )
        .setup(|app| {
            setup_desktop(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<NativeState>();
                if state.tray_available.load(Ordering::SeqCst)
                    && !state.quitting.load(Ordering::SeqCst)
                {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "reload" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.eval("window.location.reload()");
                }
            }
            "fullscreen" => {
                if let Some(window) = app.get_webview_window("main") {
                    let current = window.is_fullscreen().unwrap_or(false);
                    let _ = window.set_fullscreen(!current);
                }
            }
            "open-browser" => {
                if let Some(window) = app.get_webview_window("main") {
                    if let Ok(url) = window.url() {
                        let _ = app.opener().open_url(url.as_str(), None::<&str>);
                    }
                }
            }
            "selector" => open_launcher(app),
            "check-updates" => check_for_updates(app.clone()),
            "quit" => quit_app(app),
            _ => {}
        });

    #[cfg(not(desktop))]
    let builder = builder.setup(|_app| Ok(()));

    builder
        .run(tauri::generate_context!())
        .expect("error while running Linoa");
}

#[cfg(all(test, desktop))]
mod tests {
    use super::*;

    #[test]
    fn normalizes_server_origins() {
        assert_eq!(
            normalize_server_origin("https://linoa.example.com/path?x=1#y").as_deref(),
            Some("https://linoa.example.com")
        );
        assert_eq!(
            normalize_server_origin("linoa.example.com").as_deref(),
            Some("https://linoa.example.com")
        );
        assert_eq!(
            normalize_server_origin("localhost:8080").as_deref(),
            Some("http://localhost:8080")
        );
        assert_eq!(
            normalize_server_origin("http://127.0.0.1:8080/x").as_deref(),
            Some("http://127.0.0.1:8080")
        );
        assert_eq!(normalize_server_origin("ftp://example.com"), None);
        assert_eq!(normalize_server_origin(""), None);
    }

    #[test]
    fn parses_server_arguments() {
        let args = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            server_from_args(&args(&["linoa.exe", "--server", "example.com"])).as_deref(),
            Some("https://example.com")
        );
        assert_eq!(
            server_from_args(&args(&["linoa.exe", "--server=http://localhost:8080"])).as_deref(),
            Some("http://localhost:8080")
        );
        assert_eq!(
            server_from_args(&args(&["linoa.exe", "https://chat.example.org"])).as_deref(),
            Some("https://chat.example.org")
        );
        assert_eq!(server_from_args(&args(&["linoa.exe", "--selector"])), None);
    }

    #[test]
    fn identifies_launcher_and_server_urls() {
        let launcher = Url::parse("http://tauri.localhost/").unwrap();
        assert!(is_launcher_url(&launcher));
        assert!(!is_launcher_url(&Url::parse("https://example.com/").unwrap()));
        assert_eq!(
            server_origin(&Url::parse("https://example.com:8443/chat").unwrap()).as_deref(),
            Some("https://example.com:8443")
        );
    }
}
