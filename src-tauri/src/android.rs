//! Platform helpers.
//!
//! On Android the actual work is done by the native Kotlin plugin
//! (~BT~src-tauri/native/android/GPhotoPlugin.kt~BT~): the Rust side cannot reach the
//! Android Activity, so the web layer calls the plugin directly for the
//! runtime permission prompt, the app settings page and the package
//! installer. These helpers are the desktop/no-op counterparts used as a
//! fallback by the frontend.

use tauri::AppHandle;

use crate::models::PermissionState;

/// True when the app runs on Android.
pub fn is_android(_app: &AppHandle) -> bool {
    cfg!(target_os = "android")
}

/// Current media permission state.
pub fn permission_state(app: &AppHandle) -> PermissionState {
    if is_android(app) {
        // The Kotlin plugin reports the real state; assume "not granted"
        // until it says otherwise so the frontend asks for it.
        PermissionState {
            read_media_images: false,
            read_external_storage: false,
            can_request: true,
            permanently_denied: false,
        }
    } else {
        PermissionState {
            read_media_images: true,
            read_external_storage: true,
            can_request: false,
            permanently_denied: false,
        }
    }
}

/// Asks for the media permissions (Android uses the Kotlin plugin).
pub fn request_media_permissions(app: &AppHandle) -> PermissionState {
    permission_state(app)
}

/// Opens the system page of the application.
pub fn open_app_settings(app: &AppHandle) -> Result<(), String> {
    if is_android(app) {
        return Err("Use the native plugin to open the Android app settings".into());
    }
    Ok(())
}
