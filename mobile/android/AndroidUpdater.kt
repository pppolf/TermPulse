package com.pppolf.termpulse

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.content.pm.Signature
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.webkit.WebView
import androidx.core.content.FileProvider
import org.json.JSONArray
import org.json.JSONObject
import java.io.BufferedInputStream
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.Locale
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Self-contained Android in-app APK updater (no extra Gradle dependencies).
 *
 * Flow:
 * 1. Fetches `downloads.json` from the cloud mirror (falling back to GitHub Releases API)
 *    on a background thread to avoid WebView CORS issues.
 * 2. Streams the ARM64 APK into `cacheDir/updates/`, reporting live byte progress back to JS
 *    and computing SHA-256 on the fly.
 * 3. Verifies SHA-256 (when provided by the manifest), checks `canRequestPackageInstalls()`,
 *    and launches Android's PackageInstaller via Tauri's existing `FileProvider`.
 */
class AndroidUpdater(
  private val activity: Activity,
  private val webViewProvider: () -> WebView?,
) {
  private val downloading = AtomicBoolean(false)
  private val cancelRequested = AtomicBoolean(false)

  @Volatile private var pendingInstallApk: File? = null
  @Volatile private var awaitingInstallPermission = false

  fun checkForUpdate(requestId: String, currentVersionHint: String?) {
    Thread({
      try {
        val currentVersion = resolveCurrentVersion(currentVersionHint)
        val release = fetchFromCloudMirror() ?: fetchFromGitHub()
        if (release == null) {
          emitEvent(
            JSONObject()
              .put("type", "check_error")
              .put("requestId", requestId)
              .put("error", "无法连接更新服务器（云端镜像与 GitHub 均不可达），请检查网络后重试。"),
          )
          return@Thread
        }

        val hasUpdate = isNewerVersion(release.version, currentVersion)
        emitEvent(
          JSONObject()
            .put("type", "check_result")
            .put("requestId", requestId)
            .put("hasUpdate", hasUpdate)
            .put("currentVersion", currentVersion)
            .put("version", release.version)
            .put("date", release.pubDate ?: JSONObject.NULL)
            .put("notes", release.notes ?: JSONObject.NULL)
            .put("downloadUrl", release.downloadUrl)
            .put("fileName", release.fileName)
            .put("size", release.size ?: JSONObject.NULL)
            .put("sha256", release.sha256 ?: JSONObject.NULL)
            .put("source", release.source),
        )
      } catch (e: Exception) {
        emitEvent(
          JSONObject()
            .put("type", "check_error")
            .put("requestId", requestId)
            .put("error", "检查更新失败：${e.message ?: e.javaClass.simpleName}"),
        )
      }
    }, "TermPulse-UpdateCheck").start()
  }

  fun downloadAndInstall(downloadUrl: String, rawFileName: String?, expectedSha256: String?) {
    if (!isAllowedDownloadUrl(downloadUrl)) {
      emitEvent(
        JSONObject()
          .put("type", "error")
          .put("error", "更新包下载地址不受信任，已阻止下载。"),
      )
      return
    }
    if (!downloading.compareAndSet(false, true)) {
      return
    }
    cancelRequested.set(false)

    Thread({
      var partFile: File? = null
      try {
        val updatesDir = File(activity.cacheDir, "updates")
        if (!updatesDir.exists()) {
          updatesDir.mkdirs()
        }
        // Clean stale cached APKs before downloading a new one.
        updatesDir.listFiles()?.forEach { old ->
          if (old.isFile) {
            old.delete()
          }
        }

        val safeName = sanitizeApkFileName(rawFileName)
        val finalFile = File(updatesDir, safeName)
        partFile = File(updatesDir, "$safeName.part")

        val conn = openHttpGet(downloadUrl, connectTimeoutMs = 15_000, readTimeoutMs = 30_000)
        try {
          val status = conn.responseCode
          if (status !in 200..299) {
            throw IllegalStateException("服务器返回 HTTP $status")
          }
          val totalBytes = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
            conn.contentLengthLong
          } else {
            conn.contentLength.toLong()
          }

          emitEvent(
            JSONObject()
              .put("type", "download_started")
              .put("totalBytes", if (totalBytes > 0L) totalBytes else JSONObject.NULL),
          )

          val digest = MessageDigest.getInstance("SHA-256")
          val buffer = ByteArray(32 * 1024)
          var downloaded = 0L
          var lastEmitAt = 0L

          BufferedInputStream(conn.inputStream).use { input ->
            FileOutputStream(partFile).use { output ->
              while (true) {
                if (cancelRequested.get()) {
                  throw InterruptedException("下载已取消")
                }
                val read = input.read(buffer)
                if (read == -1) {
                  break
                }
                output.write(buffer, 0, read)
                digest.update(buffer, 0, read)
                downloaded += read

                val now = System.currentTimeMillis()
                if (now - lastEmitAt >= 150L) {
                  lastEmitAt = now
                  emitEvent(
                    JSONObject()
                      .put("type", "download_progress")
                      .put("downloadedBytes", downloaded)
                      .put("totalBytes", if (totalBytes > 0L) totalBytes else JSONObject.NULL),
                  )
                }
              }
              output.flush()
            }
          }

          emitEvent(
            JSONObject()
              .put("type", "download_progress")
              .put("downloadedBytes", downloaded)
              .put("totalBytes", if (totalBytes > 0L) totalBytes else downloaded),
          )

          emitEvent(JSONObject().put("type", "verifying"))

          val expected = expectedSha256?.trim()?.lowercase(Locale.US)
          if (!expected.isNullOrEmpty() && expected.length == 64) {
            val actual = digest.digest().joinToString("") { "%02x".format(it) }
            if (actual != expected) {
              partFile.delete()
              emitEvent(
                JSONObject()
                  .put("type", "error")
                  .put("error", "安装包 SHA-256 校验失败，文件可能损坏或被篡改，已中止安装。"),
              )
              return@Thread
            }
          }

          if (finalFile.exists()) {
            finalFile.delete()
          }
          if (!partFile.renameTo(finalFile)) {
            partFile.copyTo(finalFile, overwrite = true)
            partFile.delete()
          }

          val signatureFailure = checkApkSignatureCompatibility(finalFile)
          if (signatureFailure != null) {
            finalFile.delete()
            pendingInstallApk = null
            emitEvent(
              JSONObject()
                .put("type", "error")
                .put("code", signatureFailure.code)
                .put("error", signatureFailure.message),
            )
            return@Thread
          }

          pendingInstallApk = finalFile
          activity.runOnUiThread {
            launchInstaller(finalFile)
          }
        } finally {
          conn.disconnect()
        }
      } catch (e: InterruptedException) {
        partFile?.delete()
        emitEvent(
          JSONObject()
            .put("type", "error")
            .put("error", "已取消下载。"),
        )
      } catch (e: Exception) {
        partFile?.delete()
        emitEvent(
          JSONObject()
            .put("type", "error")
            .put("error", "下载更新失败：${e.message ?: e.javaClass.simpleName}"),
        )
      } finally {
        downloading.set(false)
      }
    }, "TermPulse-UpdateDownload").start()
  }

  fun cancelDownload() {
    cancelRequested.set(true)
  }

  fun installPendingUpdate(): Boolean {
    val file = pendingInstallApk ?: return false
    if (!file.exists()) {
      pendingInstallApk = null
      return false
    }
    activity.runOnUiThread {
      launchInstaller(file)
    }
    return true
  }

  /**
   * Called from `MainActivity.onResume()`. If the user just granted "Install unknown apps"
   * permission and returned to TermPulse, resume the APK installation automatically.
   */
  fun onActivityResume() {
    if (!awaitingInstallPermission) {
      return
    }
    val file = pendingInstallApk
    if (file == null || !file.exists()) {
      awaitingInstallPermission = false
      return
    }
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O || activity.packageManager.canRequestPackageInstalls()) {
      awaitingInstallPermission = false
      launchInstaller(file)
    }
  }

  fun openExternalUrl(url: String): Boolean {
    val trimmed = url.trim()
    if (!trimmed.startsWith("https://") && !trimmed.startsWith("http://")) {
      return false
    }
    return try {
      val intent = Intent(Intent.ACTION_VIEW, Uri.parse(trimmed)).apply {
        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      }
      activity.startActivity(intent)
      true
    } catch (ignored: Exception) {
      false
    }
  }

  private fun launchInstaller(apkFile: File) {
    try {
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
        !activity.packageManager.canRequestPackageInstalls()
      ) {
        awaitingInstallPermission = true
        emitEvent(
          JSONObject()
            .put("type", "permission_required")
            .put(
              "message",
              "请在系统设置中允许 TermPulse「安装未知应用」，开启后返回即可自动继续安装。",
            ),
        )
        val settingsIntent = Intent(
          Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
          Uri.parse("package:${activity.packageName}"),
        ).apply {
          addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        activity.startActivity(settingsIntent)
        return
      }

      val authority = "${activity.packageName}.fileprovider"
      val contentUri = FileProvider.getUriForFile(activity, authority, apkFile)
      val installIntent = Intent(Intent.ACTION_VIEW).apply {
        setDataAndType(contentUri, "application/vnd.android.package-archive")
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      }
      activity.startActivity(installIntent)
      emitEvent(JSONObject().put("type", "installer_launched"))
    } catch (e: Exception) {
      emitEvent(
        JSONObject()
          .put("type", "error")
          .put("error", "无法调起系统安装程序：${e.message ?: e.javaClass.simpleName}"),
      )
    }
  }

  private fun fetchFromCloudMirror(): ReleaseCandidate? {
    return try {
      val raw = fetchJsonText(CLOUD_DOWNLOADS_JSON) ?: return null
      val json = JSONObject(raw)
      val version = normalizeVersion(
        json.optString("version").ifBlank { json.optString("tag") },
      )
      if (version.isEmpty()) {
        return null
      }
      val assets = json.optJSONObject("assets") ?: return null
      val androidAsset = assets.optJSONObject("android-arm64") ?: return null
      val rawUrl = androidAsset.optString("url").trim()
      if (rawUrl.isEmpty()) {
        return null
      }
      val resolvedUrl = resolveManifestUrl(rawUrl)
      if (!isAllowedDownloadUrl(resolvedUrl)) {
        return null
      }
      val fileName = androidAsset.optString("name").ifBlank { "TermPulse_${version}_android_arm64.apk" }
      val size = if (androidAsset.has("size") && !androidAsset.isNull("size")) {
        androidAsset.optLong("size", -1L).takeIf { it > 0L }
      } else {
        null
      }
      val sha256 = androidAsset.optString("sha256").trim().ifEmpty { null }
      val pubDate = json.optString("pub_date").trim().ifEmpty { null }
      val notes = fetchCloudReleaseNotes(version)

      ReleaseCandidate(
        version = version,
        pubDate = pubDate,
        notes = notes,
        downloadUrl = resolvedUrl,
        fileName = fileName,
        size = size,
        sha256 = sha256,
        source = "mirror",
      )
    } catch (ignored: Exception) {
      null
    }
  }

  private fun fetchCloudReleaseNotes(expectedVersion: String): String? {
    return try {
      val raw = fetchJsonText(CLOUD_LATEST_JSON, connectTimeoutMs = 4_000, readTimeoutMs = 5_000)
        ?: return null
      val json = JSONObject(raw)
      val latestVer = normalizeVersion(json.optString("version"))
      if (latestVer != expectedVersion) {
        return null
      }
      json.optString("notes").trim().ifEmpty { null }
    } catch (ignored: Exception) {
      null
    }
  }

  private fun fetchFromGitHub(): ReleaseCandidate? {
    return try {
      val raw = fetchJsonText(
        GITHUB_LATEST_API,
        extraHeaders = mapOf("Accept" to "application/vnd.github+json"),
      ) ?: return null
      val json = JSONObject(raw)
      val version = normalizeVersion(json.optString("tag_name"))
      if (version.isEmpty()) {
        return null
      }
      val assets: JSONArray = json.optJSONArray("assets") ?: return null
      var picked: JSONObject? = null
      for (i in 0 until assets.length()) {
        val item = assets.optJSONObject(i) ?: continue
        val name = item.optString("name").lowercase(Locale.US)
        if (!name.endsWith(".apk")) {
          continue
        }
        picked = item
        if (name.contains("arm64") || name.contains("aarch64")) {
          break
        }
      }
      val asset = picked ?: return null
      val downloadUrl = asset.optString("browser_download_url").trim()
      if (!isAllowedDownloadUrl(downloadUrl)) {
        return null
      }
      ReleaseCandidate(
        version = version,
        pubDate = json.optString("published_at").trim().ifEmpty { null },
        notes = json.optString("body").trim().ifEmpty { null },
        downloadUrl = downloadUrl,
        fileName = asset.optString("name").ifBlank { "TermPulse_${version}_android_arm64.apk" },
        size = asset.optLong("size", -1L).takeIf { it > 0L },
        sha256 = null,
        source = "github",
      )
    } catch (ignored: Exception) {
      null
    }
  }

  private fun fetchJsonText(
    urlString: String,
    connectTimeoutMs: Int = 10_000,
    readTimeoutMs: Int = 12_000,
    extraHeaders: Map<String, String> = emptyMap(),
  ): String? {
    val conn = openHttpGet(urlString, connectTimeoutMs, readTimeoutMs, extraHeaders)
    return try {
      if (conn.responseCode !in 200..299) {
        null
      } else {
        conn.inputStream.bufferedReader(Charsets.UTF_8).use { it.readText() }
      }
    } finally {
      conn.disconnect()
    }
  }

  /**
   * Opens an HTTPS GET connection, following up to 5 redirects manually so cross-host
   * redirects (e.g. github.com -> release-assets.githubusercontent.com) work reliably
   * and never downgrade to plain HTTP.
   */
  private fun openHttpGet(
    startUrl: String,
    connectTimeoutMs: Int,
    readTimeoutMs: Int,
    extraHeaders: Map<String, String> = emptyMap(),
  ): HttpURLConnection {
    var current = startUrl
    for (hop in 0 until 6) {
      val parsed = URL(current)
      if (!parsed.protocol.equals("https", ignoreCase = true)) {
        throw SecurityException("仅允许 HTTPS 更新连接")
      }
      val conn = (parsed.openConnection() as HttpURLConnection).apply {
        requestMethod = "GET"
        instanceFollowRedirects = false
        connectTimeout = connectTimeoutMs
        readTimeout = readTimeoutMs
        useCaches = false
        setRequestProperty("Cache-Control", "no-cache")
        setRequestProperty("User-Agent", "TermPulse-Android-Updater")
        for ((k, v) in extraHeaders) {
          setRequestProperty(k, v)
        }
      }
      val code = conn.responseCode
      if (code in 300..399) {
        val location = conn.getHeaderField("Location")
        conn.disconnect()
        if (location.isNullOrBlank()) {
          throw IllegalStateException("重定向缺少 Location 头")
        }
        current = URL(parsed, location).toString()
        continue
      }
      return conn
    }
    throw IllegalStateException("更新地址重定向次数过多")
  }

  private fun resolveCurrentVersion(hint: String?): String {
    val normalizedHint = normalizeVersion(hint ?: "")
    if (normalizedHint.isNotEmpty() && normalizedHint != "browser-preview") {
      return normalizedHint
    }
    return try {
      @Suppress("DEPRECATION")
      val info = activity.packageManager.getPackageInfo(activity.packageName, 0)
      normalizeVersion(info.versionName ?: "1.0.0")
    } catch (ignored: Exception) {
      "1.0.0"
    }
  }

  private fun emitEvent(payload: JSONObject) {
    val webView = webViewProvider() ?: return
    val json = payload.toString()
      .replace("\u2028", "\\u2028")
      .replace("\u2029", "\\u2029")
    val js = "window.dispatchEvent(new CustomEvent('termpulse:native-update',{detail:$json}))"
    webView.post { webView.evaluateJavascript(js, null) }
  }

  private fun checkApkSignatureCompatibility(apkFile: File): SignatureCheckFailure? {
    return try {
      val pm = activity.packageManager
      val flags = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
        PackageManager.GET_SIGNING_CERTIFICATES
      } else {
        @Suppress("DEPRECATION")
        PackageManager.GET_SIGNATURES
      }

      @Suppress("DEPRECATION")
      val installedInfo = pm.getPackageInfo(activity.packageName, flags)
      @Suppress("DEPRECATION")
      val candidateInfo = pm.getPackageArchiveInfo(apkFile.absolutePath, flags) ?: return null

      val candidatePkg = candidateInfo.packageName
      if (!candidatePkg.isNullOrBlank() && candidatePkg != activity.packageName) {
        return SignatureCheckFailure(
          code = "package_mismatch",
          message = "下载的安装包包名（$candidatePkg）与当前应用不一致，已中止安装。",
        )
      }

      val installed = extractSigningSummary(installedInfo) ?: return null
      val candidate = extractSigningSummary(candidateInfo) ?: return null
      if (!isSigningCompatible(
          installedCurrent = installed.currentSigners,
          installedMultiple = installed.hasMultipleSigners,
          candidateCurrent = candidate.currentSigners,
          candidateLineage = candidate.lineageSigners,
          candidateMultiple = candidate.hasMultipleSigners,
        )
      ) {
        return SignatureCheckFailure(
          code = "signature_mismatch",
          message = "检测到新版安装包与当前已安装版本的签名证书不一致，Android 系统不支持直接覆盖安装。" +
            "请先在「导入/导出」中导出加密配置包备份，点击下方按钮通过浏览器下载新版 APK，" +
            "卸载旧版后安装新版并重新导入配置包恢复数据。",
        )
      }
      null
    } catch (ignored: Exception) {
      // Fail open on unexpected OEM PackageManager quirks so PackageInstaller can still decide.
      null
    }
  }

  private fun extractSigningSummary(info: PackageInfo): SigningSummary? {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
      val signingInfo = info.signingInfo ?: return null
      val hasMultiple = signingInfo.hasMultipleSigners()
      val current = digestSignatures(signingInfo.apkContentsSigners)
      if (current.isEmpty()) {
        return null
      }
      val lineage = if (hasMultiple) {
        current
      } else {
        val history = digestSignatures(signingInfo.signingCertificateHistory)
        if (history.isEmpty()) current else history
      }
      return SigningSummary(
        currentSigners = current,
        lineageSigners = lineage,
        hasMultipleSigners = hasMultiple,
      )
    }

    @Suppress("DEPRECATION")
    val legacy = digestSignatures(info.signatures)
    if (legacy.isEmpty()) {
      return null
    }
    return SigningSummary(
      currentSigners = legacy,
      lineageSigners = legacy,
      hasMultipleSigners = legacy.size > 1,
    )
  }

  private fun digestSignatures(signatures: Array<Signature>?): Set<String> {
    if (signatures == null || signatures.isEmpty()) {
      return emptySet()
    }
    val digest = MessageDigest.getInstance("SHA-256")
    val out = LinkedHashSet<String>(signatures.size)
    for (sig in signatures) {
      digest.reset()
      out.add(digest.digest(sig.toByteArray()).joinToString("") { "%02x".format(it) })
    }
    return out
  }

  private data class SigningSummary(
    val currentSigners: Set<String>,
    val lineageSigners: Set<String>,
    val hasMultipleSigners: Boolean,
  )

  private data class SignatureCheckFailure(
    val code: String,
    val message: String,
  )

  private data class ReleaseCandidate(
    val version: String,
    val pubDate: String?,
    val notes: String?,
    val downloadUrl: String,
    val fileName: String,
    val size: Long?,
    val sha256: String?,
    val source: String,
  )

  companion object {
    private const val SITE_BASE_URL = "https://yanghyy.com/termpulse/"
    private const val CLOUD_DOWNLOADS_JSON = "https://yanghyy.com/termpulse/releases/downloads.json"
    private const val CLOUD_LATEST_JSON = "https://yanghyy.com/termpulse/releases/latest.json"
    private const val GITHUB_LATEST_API = "https://api.github.com/repos/pppolf/TermPulse/releases/latest"

    private val ALLOWED_HOSTS = setOf(
      "yanghyy.com",
      "www.yanghyy.com",
      "github.com",
      "objects.githubusercontent.com",
      "release-assets.githubusercontent.com",
    )

    fun normalizeVersion(raw: String): String =
      raw.trim().removePrefix("v").removePrefix("V")

    fun resolveManifestUrl(rawUrl: String): String {
      val trimmed = rawUrl.trim()
      if (trimmed.startsWith("https://") || trimmed.startsWith("http://")) {
        return trimmed
      }
      val cleaned = trimmed.removePrefix("./").removePrefix("/")
      return SITE_BASE_URL + cleaned
    }

    fun isAllowedDownloadUrl(rawUrl: String): Boolean {
      return try {
        val parsed = URL(rawUrl)
        if (!parsed.protocol.equals("https", ignoreCase = true)) {
          return false
        }
        val host = parsed.host.lowercase(Locale.US)
        host in ALLOWED_HOSTS || host.endsWith(".githubusercontent.com")
      } catch (ignored: Exception) {
        false
      }
    }

    fun sanitizeApkFileName(raw: String?): String {
      val base = (raw ?: "").substringAfterLast('/').substringAfterLast('\\')
        .replace(Regex("[^A-Za-z0-9._-]"), "_")
        .trim('.')
      if (base.isEmpty()) {
        return "TermPulse_update.apk"
      }
      return if (base.lowercase(Locale.US).endsWith(".apk")) base else "$base.apk"
    }

    fun isNewerVersion(remote: String, current: String): Boolean {
      val rParts = parseNumericParts(remote)
      val cParts = parseNumericParts(current)
      val len = maxOf(rParts.size, cParts.size)
      for (i in 0 until len) {
        val r = rParts.getOrElse(i) { 0 }
        val c = cParts.getOrElse(i) { 0 }
        if (r != c) {
          return r > c
        }
      }
      // Same numeric core: stable (no prerelease tag) is newer than prerelease (e.g. 1.2.0 > 1.2.0-beta.1)
      val rPre = remote.contains('-')
      val cPre = current.contains('-')
      return !rPre && cPre
    }

    fun isSigningCompatible(
      installedCurrent: Set<String>,
      installedMultiple: Boolean,
      candidateCurrent: Set<String>,
      candidateLineage: Set<String>,
      candidateMultiple: Boolean,
    ): Boolean {
      if (installedCurrent.isEmpty() || candidateCurrent.isEmpty()) {
        return true
      }
      if (installedCurrent == candidateCurrent) {
        return true
      }
      if (!installedMultiple && !candidateMultiple) {
        return installedCurrent.all { it in candidateLineage }
      }
      return false
    }

    private fun parseNumericParts(version: String): List<Int> {
      val core = normalizeVersion(version).substringBefore('-').substringBefore('+')
      if (core.isEmpty()) {
        return emptyList()
      }
      return core.split('.').map { it.toIntOrNull() ?: 0 }
    }
  }
}
