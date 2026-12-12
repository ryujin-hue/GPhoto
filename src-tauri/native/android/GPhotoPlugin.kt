package com.gphoto.app

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File

/**
 * Native Android glue for GPhoto.
 *
 *  - runtime media permissions (READ_MEDIA_IMAGES on Android 13+, READ_EXTERNAL_STORAGE before)
 *  - opening the system page of this app
 *  - handing a downloaded update APK to the Android package installer
 *
 * The plugin is registered from Rust (gphoto_plugin.rs) through
 * PluginApi.registerAndroidPlugin("com.gphoto.app", "GPhotoPlugin").
 */
@TauriPlugin
class GPhotoPlugin(private val activity: Activity) : Plugin(activity) {

    @Command
    fun permissionState(invoke: Invoke) {
        invoke.resolve(permissionPayload())
    }

    @Command
    fun requestMediaPermissions(invoke: Invoke) {
        val permissions = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            arrayOf(Manifest.permission.READ_MEDIA_IMAGES)
        } else {
            arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE)
        }
        try {
            activity.requestPermissions(permissions, REQUEST_CODE)
        } catch (_: Exception) {
            // The result is picked up by the next permissionState call.
        }
        invoke.resolve(permissionPayload())
    }

    @Command
    fun openAppSettings(invoke: Invoke) {
        try {
            val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS)
            intent.data = Uri.parse("package:" + activity.packageName)
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            activity.startActivity(intent)
            invoke.resolve()
        } catch (error: Exception) {
            invoke.reject(error.message ?: "Could not open the application settings")
        }
    }

    @Command
    fun shareDiagnosticLog(invoke: Invoke) {
        try {
            val content = invoke.getArgs().getString("content", null)
            if (content.isNullOrBlank()) {
                invoke.reject("No diagnostic log is available to share")
                return
            }
            val sendIntent = Intent(Intent.ACTION_SEND).apply {
                type = "text/plain"
                putExtra(Intent.EXTRA_SUBJECT, "GPhoto startup diagnostics")
                putExtra(Intent.EXTRA_TEXT, content)
            }
            activity.startActivity(Intent.createChooser(sendIntent, "Share GPhoto diagnostic log"))
            invoke.resolve()
        } catch (error: Exception) {
            invoke.reject(error.message ?: "Could not open the share sheet")
        }
    }

    @Command
    fun installApk(invoke: Invoke) {
        try {
            val path = invoke.getArgs().getString("path", null)
            if (path.isNullOrEmpty()) {
                invoke.reject("No APK path was provided")
                return
            }
            val source = File(path)
            if (!source.exists()) {
                invoke.reject("The downloaded APK is missing: " + path)
                return
            }

            // The FileProvider can only serve files inside the app sandbox,
            // so the APK is copied into the external files directory first.
            val updates = File(activity.getExternalFilesDir(null), "updates")
            if (!updates.exists()) updates.mkdirs()
            val destination = File(updates, source.name)
            source.copyTo(destination, overwrite = true)

            val uri = FileProvider.getUriForFile(
                activity,
                activity.packageName + ".fileprovider",
                destination,
            )
            val intent = Intent(Intent.ACTION_VIEW)
            intent.setDataAndType(uri, "application/vnd.android.package-archive")
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_GRANT_READ_URI_PERMISSION)
            activity.startActivity(intent)
            invoke.resolve()
        } catch (error: Exception) {
            invoke.reject(error.message ?: "Could not start the package installer")
        }
    }

    private fun permissionPayload(): JSObject {
        val state = JSObject()
        state.put("readMediaImages", hasPermission(Manifest.permission.READ_MEDIA_IMAGES))
        state.put("readExternalStorage", hasPermission(Manifest.permission.READ_EXTERNAL_STORAGE))
        state.put("canRequest", true)
        state.put("permanentlyDenied", false)
        return state
    }

    private fun hasPermission(permission: String): Boolean {
        return try {
            activity.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED
        } catch (_: Exception) {
            false
        }
    }

    companion object {
        private const val REQUEST_CODE = 4711
    }
}
