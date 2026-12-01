package com.pppolf.termpulse

import android.Manifest
import android.content.pm.PackageManager
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import kotlin.math.roundToInt

/**
 * TermPulse Android host activity (overlaid on top of the `tauri android init` template).
 *
 * Why this exists: the Tauri template calls `enableEdgeToEdge()` and targets SDK 35+, so the
 * WebView is laid out *behind* the status bar, the navigation / gesture bar and display cutouts,
 * while most Android System WebView builds still report `env(safe-area-inset-*) = 0`. On top of
 * that, edge-to-edge windows no longer get `adjustResize`, so the soft keyboard simply covers the
 * bottom of the page (terminal input, aux key bar, dialog buttons).
 *
 * Fix: pad the content container by the real system-bar / cutout / IME insets so the WebView only
 * ever occupies the visible, unobstructed area, and paint the padded strips with the current app
 * background colour. The web layer is told about keyboard visibility and can sync the bar colour
 * through the `TermPulseNative` JavaScript interface. WebView text zoom is pinned to 100% so the
 * system font-size setting cannot overflow fixed-height controls.
 */
class MainActivity : TauriActivity() {
  @Volatile private var barsDark = true
  @Volatile private var barColor = DEFAULT_DARK_BG
  @Volatile private var imeVisible = false
  @Volatile private var imeHeightCss = 0
  @Volatile private var keepAliveActive = false
  private var notificationPermissionRequested = false
  private var contentView: View? = null
  private var webViewRef: WebView? = null
  private val updater: AndroidUpdater by lazy { AndroidUpdater(this) { webViewRef } }

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge(
      statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
      navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
    )
    super.onCreate(savedInstanceState)

    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      // Avoid the translucent scrim Android draws behind 3-button navigation.
      window.isNavigationBarContrastEnforced = false
      window.isStatusBarContrastEnforced = false
    }

    val content = findViewById<View>(android.R.id.content)
    contentView = content
    content.setBackgroundColor(barColor)
    window.decorView.setBackgroundColor(barColor)

    ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val bars = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
      )
      val ime = insets.getInsets(WindowInsetsCompat.Type.ime())
      val keyboardShown = insets.isVisible(WindowInsetsCompat.Type.ime()) && ime.bottom > bars.bottom

      view.setPadding(bars.left, bars.top, bars.right, maxOf(bars.bottom, ime.bottom))

      val density = resources.displayMetrics.density
      val heightCss = if (keyboardShown) ((ime.bottom - bars.bottom) / density).roundToInt() else 0
      if (keyboardShown != imeVisible || heightCss != imeHeightCss) {
        imeVisible = keyboardShown
        imeHeightCss = heightCss
        notifyKeyboardState()
      }
      // The WebView already sits inside the safe area: do not let it apply the insets again.
      WindowInsetsCompat.CONSUMED
    }
    ViewCompat.requestApplyInsets(content)

    applyBarAppearance()
  }

  override fun onResume() {
    super.onResume()
    updater.onActivityResume()
  }

  override fun onDestroy() {
    if (isFinishing && keepAliveActive) {
      keepAliveActive = false
      KeepAliveService.stop(this)
    }
    super.onDestroy()
  }

  private fun requestNotificationPermissionIfNeeded() {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU || notificationPermissionRequested) {
      return
    }
    val granted = ContextCompat.checkSelfPermission(
      this,
      Manifest.permission.POST_NOTIFICATIONS,
    ) == PackageManager.PERMISSION_GRANTED
    if (!granted) {
      notificationPermissionRequested = true
      ActivityCompat.requestPermissions(
        this,
        arrayOf(Manifest.permission.POST_NOTIFICATIONS),
        REQ_POST_NOTIFICATIONS,
      )
    }
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webViewRef = webView
    webView.setBackgroundColor(barColor)
    // Android WebView multiplies every CSS font-size by the system "font size" setting
    // (often 115%–200% on phones) while boxes keep their px heights, so buttons, tabs and
    // badges clip their labels. The UI already uses touch-sized controls and the terminal
    // font size is configurable in Settings, so pin text zoom to 100%.
    webView.settings.textZoom = 100
    webView.addJavascriptInterface(NativeBridge(), "TermPulseNative")
  }

  private fun applyBarAppearance() {
    val color = barColor
    contentView?.setBackgroundColor(color)
    window.decorView.setBackgroundColor(color)
    webViewRef?.setBackgroundColor(color)
    val controller = WindowCompat.getInsetsController(window, window.decorView)
    controller.isAppearanceLightStatusBars = !barsDark
    controller.isAppearanceLightNavigationBars = !barsDark
  }

  private fun notifyKeyboardState() {
    val webView = webViewRef ?: return
    val js = "window.dispatchEvent(new CustomEvent('termpulse:native-keyboard',{detail:" +
      keyboardJson() + "}))"
    webView.post { webView.evaluateJavascript(js, null) }
  }

  private fun keyboardJson(): String =
    "{\"visible\":$imeVisible,\"height\":$imeHeightCss}"

  inner class NativeBridge {
    /** Syncs status/navigation bar strip colour and icon contrast with the web appearance. */
    @JavascriptInterface
    fun setSystemBarTheme(isDark: Boolean, cssColor: String?) {
      val parsed = parseCssColor(cssColor)
      runOnUiThread {
        barsDark = isDark
        barColor = parsed ?: if (isDark) DEFAULT_DARK_BG else DEFAULT_LIGHT_BG
        applyBarAppearance()
      }
    }

    /** Returns the current soft-keyboard state as JSON: {"visible":bool,"height":cssPx}. */
    @JavascriptInterface
    fun getKeyboardState(): String = keyboardJson()

    /** Marker so the web layer knows the native container already handles safe-area insets. */
    @JavascriptInterface
    fun handlesSafeArea(): Boolean = true

    /** Marker so the web layer knows native Android APK in-app updates are available. */
    @JavascriptInterface
    fun supportsNativeUpdater(): Boolean = true

    /** Checks the cloud mirror (and GitHub fallback) for a newer Android ARM64 APK. */
    @JavascriptInterface
    fun checkForUpdate(requestId: String, currentVersion: String) {
      updater.checkForUpdate(requestId, currentVersion)
    }

    /** Downloads the APK with progress + SHA-256 verification and launches PackageInstaller. */
    @JavascriptInterface
    fun downloadAndInstallUpdate(downloadUrl: String, fileName: String, expectedSha256: String) {
      updater.downloadAndInstall(downloadUrl, fileName, expectedSha256)
    }

    /** Cancels an active APK download if one is running. */
    @JavascriptInterface
    fun cancelUpdateDownload() {
      updater.cancelDownload()
    }

    /** Re-launches Android PackageInstaller for the already-downloaded APK. */
    @JavascriptInterface
    fun installPendingUpdate(): Boolean = updater.installPendingUpdate()

    /** Opens an external https:// URL in the system browser (download fallback). */
    @JavascriptInterface
    fun openExternalUrl(url: String): Boolean = updater.openExternalUrl(url)

    /** Starts, updates, or stops the Android foreground SSH keep-alive notification service. */
    @JavascriptInterface
    fun setKeepAliveActive(enabled: Boolean, sessionCount: Int) {
      val shouldRun = enabled && sessionCount > 0
      val count = sessionCount.coerceAtLeast(1)
      runOnUiThread {
        if (shouldRun) {
          requestNotificationPermissionIfNeeded()
          keepAliveActive = KeepAliveService.start(this@MainActivity, count)
        } else if (keepAliveActive) {
          keepAliveActive = false
          KeepAliveService.stop(this@MainActivity)
        }
      }
    }
  }

  companion object {
    private const val REQ_POST_NOTIFICATIONS = 41022
    private val DEFAULT_DARK_BG = Color.rgb(0x0C, 0x0D, 0x11)
    private val DEFAULT_LIGHT_BG = Color.rgb(0xF4, 0xF5, 0xF7)

    /** Accepts `#rgb`, `#rrggbb`, `rgb(r, g, b)` / `rgb(r g b)` (alpha ignored). */
    fun parseCssColor(raw: String?): Int? {
      val value = raw?.trim()?.lowercase() ?: return null
      if (value.isEmpty()) return null
      try {
        if (value.startsWith("#")) {
          val hex = value.substring(1)
          return when (hex.length) {
            3 -> Color.rgb(
              Integer.parseInt("${hex[0]}${hex[0]}", 16),
              Integer.parseInt("${hex[1]}${hex[1]}", 16),
              Integer.parseInt("${hex[2]}${hex[2]}", 16),
            )
            6, 8 -> Color.rgb(
              Integer.parseInt(hex.substring(0, 2), 16),
              Integer.parseInt(hex.substring(2, 4), 16),
              Integer.parseInt(hex.substring(4, 6), 16),
            )
            else -> null
          }
        }
        if (value.startsWith("rgb")) {
          val parts = value.substringAfter("(").substringBefore(")")
            .split(',', ' ', '/')
            .map { it.trim() }
            .filter { it.isNotEmpty() }
          if (parts.size >= 3) {
            return Color.rgb(
              parts[0].toFloat().roundToInt().coerceIn(0, 255),
              parts[1].toFloat().roundToInt().coerceIn(0, 255),
              parts[2].toFloat().roundToInt().coerceIn(0, 255),
            )
          }
        }
      } catch (e: Exception) {
        return null
      }
      return null
    }
  }
}
