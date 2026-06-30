mod rpc_bridge;

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rpc_bridge::{DiscordLinkState, RpcServerHandle, DEFAULT_CLIENT_ID, DEFAULT_PORT};
use serde::{Deserialize, Serialize};
use tauri::{
  menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
  tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
  AppHandle, Manager, Runtime,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

const CONFIG_DIR: &str = "PegalicaRpc";
const CONFIG_FILE: &str = "settings.json";

#[derive(Debug, Serialize, Deserialize)]
struct AppSettings {
  #[serde(default = "default_autostart")]
  autostart_enabled: bool,
  #[serde(default)]
  first_run_completed: bool,
}

fn default_autostart() -> bool {
  true
}

impl Default for AppSettings {
  fn default() -> Self {
    Self {
      autostart_enabled: true,
      first_run_completed: false,
    }
  }
}

struct AppState<R: Runtime> {
  rpc: RpcServerHandle,
  _rpc_thread: std::thread::JoinHandle<()>,
  settings_path: PathBuf,
  settings: Mutex<AppSettings>,
  status_item: MenuItem<R>,
  autostart_item: CheckMenuItem<R>,
}

type WryAppState = AppState<tauri::Wry>;

fn settings_path() -> PathBuf {
  let base = std::env::var("APPDATA")
    .or_else(|_| std::env::var("HOME"))
    .unwrap_or_else(|_| ".".to_string());
  PathBuf::from(base).join(CONFIG_DIR).join(CONFIG_FILE)
}

fn load_settings(path: &PathBuf) -> AppSettings {
  fs::read_to_string(path)
    .ok()
    .and_then(|raw| serde_json::from_str(&raw).ok())
    .unwrap_or_default()
}

fn save_settings(path: &PathBuf, settings: &AppSettings) -> Result<(), Box<dyn std::error::Error>> {
  if let Some(parent) = path.parent() {
    fs::create_dir_all(parent)?;
  }
  fs::write(path, serde_json::to_string_pretty(settings)?)?;
  Ok(())
}

fn status_label(discord: DiscordLinkState, clients: usize) -> String {
  let discord_text = match discord {
    DiscordLinkState::Connected => "Discord: connecte",
    DiscordLinkState::Disconnected => "Discord: deconnecte",
  };
  format!("{discord_text} | Clients WS: {clients}")
}

fn refresh_tray_status<R: Runtime>(app: &AppHandle<R>) {
  let Some(state) = app.try_state::<Arc<AppState<R>>>() else {
    return;
  };
  let discord = state
    .rpc
    .rpc
    .lock()
    .map(|rpc| rpc.discord_state())
    .unwrap_or(DiscordLinkState::Disconnected);
  let clients = state
    .rpc
    .active_clients
    .load(std::sync::atomic::Ordering::SeqCst);
  let label = status_label(discord, clients);
  let _ = state.status_item.set_text(&label);
}

fn set_autostart<R: Runtime>(app: &AppHandle<R>, enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
  let autostart = app.autolaunch();
  if enabled {
    autostart.enable()?;
  } else {
    autostart.disable()?;
  }
  Ok(())
}

fn apply_autostart_setting<R: Runtime>(app: &AppHandle<R>, enabled: bool) {
  if let Err(err) = set_autostart(app, enabled) {
    eprintln!("[rpc-app] autostart update failed: {err}");
  }

  if let Some(state) = app.try_state::<Arc<AppState<R>>>() {
    let _ = state.autostart_item.set_checked(enabled);
  }
}

fn start_rpc_server(client_id: String, port: u16) -> (std::thread::JoinHandle<()>, RpcServerHandle) {
  let (tx, rx) = std::sync::mpsc::sync_channel(1);
  let handle = std::thread::Builder::new()
    .name("pegalica-rpc-ws".into())
    .spawn(move || {
      let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
      let rpc_handle = runtime.block_on(async move {
        rpc_bridge::run_rpc_server(client_id, port).await
      });
      let _ = tx.send(rpc_handle);
      runtime.block_on(std::future::pending::<()>());
    })
    .expect("spawn rpc websocket thread");
  let rpc_handle = rx.recv().expect("rpc websocket server did not start");
  (handle, rpc_handle)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_autostart::init(
      MacosLauncher::LaunchAgent,
      Some(vec![]),
    ))
    .setup(|app| {
      let client_id = std::env::var("DISCORD_APPLICATION_ID")
        .unwrap_or_else(|_| DEFAULT_CLIENT_ID.to_string());
      let port: u16 = std::env::var("DISCORD_RPC_WS_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(DEFAULT_PORT);

      let settings_path = settings_path();
      let settings = load_settings(&settings_path);

      let status_item = MenuItem::with_id(app, "status", "Demarrage...", false, None::<&str>)?;
      let autostart_item = CheckMenuItem::with_id(
        app,
        "autostart",
        "Demarrer avec Windows",
        true,
        settings.autostart_enabled,
        None::<&str>,
      )?;
      let quit_item = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
      let menu = Menu::with_items(
        app,
        &[&status_item, &autostart_item, &PredefinedMenuItem::separator(app)?, &quit_item],
      )?;

      let tray_icon = tauri::include_image!("icons/32x32.png");

      let _tray = TrayIconBuilder::with_id("main")
        .icon(tray_icon)
        .menu(&menu)
        .show_menu_on_left_click(true)
        .tooltip("Pegalica RPC")
        .on_menu_event(|app, event| match event.id.as_ref() {
          "autostart" => {
            let Some(state) = app.try_state::<Arc<WryAppState>>() else {
              return;
            };
            let enabled = state
              .autostart_item
              .is_checked()
              .unwrap_or_else(|_| state.settings.lock().map(|s| s.autostart_enabled).unwrap_or(true));

            if let Ok(mut settings) = state.settings.lock() {
              settings.autostart_enabled = enabled;
              if let Err(err) = save_settings(&state.settings_path, &settings) {
                eprintln!("[rpc-app] failed to save settings: {err}");
              }
            }
            apply_autostart_setting(app, enabled);
          }
          "quit" => {
            app.exit(0);
          }
          _ => {}
        })
        .on_tray_icon_event(|tray, event| {
          if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
          } = event
          {
            refresh_tray_status(tray.app_handle());
          }
        })
        .build(app)?;

      let (rpc_thread, rpc_handle) = start_rpc_server(client_id, port);

      let app_state: Arc<WryAppState> = Arc::new(AppState {
        rpc: rpc_handle,
        _rpc_thread: rpc_thread,
        settings_path: settings_path.clone(),
        settings: Mutex::new(settings),
        status_item,
        autostart_item,
      });

      {
        let mut current = app_state.settings.lock().expect("settings lock");
        if !current.first_run_completed {
          current.first_run_completed = true;
          let autostart = current.autostart_enabled;
          if let Err(err) = save_settings(&app_state.settings_path, &current) {
            eprintln!("[rpc-app] failed to save first-run settings: {err}");
          }
          if autostart {
            apply_autostart_setting(app.handle(), true);
          }
        } else {
          apply_autostart_setting(app.handle(), current.autostart_enabled);
        }
      }

      app.manage(app_state);

      let app_handle = app.handle().clone();
      std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(2));
        refresh_tray_status(&app_handle);
      });

      refresh_tray_status(app.handle());
      Ok(())
    })
    .run(tauri::generate_context!())
    .expect("error while running Pegalica RPC");
}
