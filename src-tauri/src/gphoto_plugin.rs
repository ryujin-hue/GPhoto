//! Native Android bridge for GPhoto.
//!
//! The Rust side cannot reach the Android Activity directly, so the few
//! platform specific actions (runtime media permissions, the app settings
//! page and the package installer) live in a small Kotlin plugin
//! (~BT~src-tauri/native/android/GPhotoPlugin.kt~BT~). This module registers that Kotlin
//! plugin and forwards the commands to it.

use serde_json::json;
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::{Manager, Wry};
use std::io::Write;

use crate::models::PermissionState;

#[cfg(target_os = "android")]
const PLUGIN_IDENTIFIER: &str = "com.gphoto.app";
#[cfg(target_os = "android")]
const PLUGIN_CLASS: &str = "GPhotoPlugin";

/// Holds the handle of the registered Kotlin plugin.
pub struct Gphoto {
    #[cfg(target_os = "android")]
    handle: PluginHandle<Wry>,
}

fn desktop_state() -> PermissionState {
    PermissionState {
        read_media_images: true,
        read_external_storage: true,
        can_request: false,
        permanently_denied: false,
    }
}

/// Reports the current media permission state.
#[tauri::command]
async fn permission_state(plugin: tauri::State<'_, Gphoto>) -> Result<PermissionState, String> {
    #[cfg(target_os = "android")]
    {
        plugin
            .handle
            .run_mobile_plugin::<PermissionState>("permissionState", json!({}))
            .map_err(|error| error.to_string())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = plugin;
        Ok(desktop_state())
    }
}

/// Shows the Android runtime permission dialog for the media permissions.
#[tauri::command]
async fn request_media_permissions(
    plugin: tauri::State<'_, Gphoto>,
) -> Result<PermissionState, String> {
    #[cfg(target_os = "android")]
    {
        plugin
            .handle
            .run_mobile_plugin::<PermissionState>("requestMediaPermissions", json!({}))
            .map_err(|error| error.to_string())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = plugin;
        Ok(desktop_state())
    }
}

/// Opens the system page of this application.
#[tauri::command]
async fn open_app_settings(plugin: tauri::State<'_, Gphoto>) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        plugin
            .handle
            .run_mobile_plugin::<()>("openAppSettings", json!({}))
            .map_err(|error| error.to_string())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = plugin;
        Ok(())
    }
}

/// Hands the downloaded update APK to the Android package installer.
#[tauri::command]
async fn install_apk(plugin: tauri::State<'_, Gphoto>, path: String) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        plugin
            .handle
            .run_mobile_plugin::<()>("installApk", json!({ "path": path }))
            .map_err(|error| error.to_string())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (plugin, path);
        Err("Installing an APK is only supported on Android".into())
    }
}

/// Persist native-plugin startup checkpoints for diagnosis on devices without ADB.
fn record_plugin_diagnostic(app: &tauri::AppHandle, message: &str) {
    if let Ok(dir) = app.path().app_data_dir() {
        if std::fs::create_dir_all(&dir).is_ok() {
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("startup-diagnostics.log"))
            {
                let _ = writeln!(
                    file,
                    "[{}] {}",
                    chrono::Utc::now().to_rfc3339(),
                    message
                );
            }
        }
    }
}

/// Opens Android's share sheet with the diagnostic text supplied by Rust.
#[tauri::command]
async fn share_diagnostic_log(
    plugin: tauri::State<'_, Gphoto>,
    content: String,
) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        plugin.handle.run_mobile_plugin::<()>("shareDiagnosticLog", json!({ "content": content }))
            .map_err(|error| error.to_string())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (plugin, content);
        Err("Sharing diagnostic logs is only supported on Android".into())
    }
}

/// Builds the GPhoto native plugin.
pub fn init() -> TauriPlugin<Wry, ()> {
    Builder::<Wry, ()>::new("gphoto")
        .setup(|app, api| {
            record_plugin_diagnostic(app.handle(), "native_plugin_setup:begin");
            #[cfg(target_os = "android")]
            {
                match api.register_android_plugin(PLUGIN_IDENTIFIER, PLUGIN_CLASS) {
                    Ok(handle) => {
                        record_plugin_diagnostic(app.handle(), "native_plugin_registration:success");
                        app.manage(Gphoto { handle });
                    }
                    Err(error) => {
                        record_plugin_diagnostic(
                            app.handle(),
                            &format!("native_plugin_registration:error: {}", error),
                        );
                        return Err(error.into());
                    }
                }
            }
            #[cfg(not(target_os = "android"))]
            {
                app.manage(Gphoto {});
                record_plugin_diagnostic(app.handle(), "native_plugin_registration:desktop");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            permission_state,
            request_media_permissions,
            open_app_settings,
            install_apk,
            share_diagnostic_log,
        ])
        .build()
}
