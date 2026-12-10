import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..", "..");
const args = new Set(process.argv.slice(2));

function enableMobileCrateTypes() {
  const cargoTomlPath = path.join(repoRoot, "src-tauri", "Cargo.toml");
  const raw = fs.readFileSync(cargoTomlPath, "utf8");
  const next = raw.replace(
    /crate-type\s*=\s*\[\s*"rlib"\s*\]/,
    'crate-type = ["staticlib", "cdylib", "rlib"]',
  );
  if (next !== raw) {
    fs.writeFileSync(cargoTomlPath, next, "utf8");
    console.log("[mobile-overlay] Enabled staticlib/cdylib/rlib in src-tauri/Cargo.toml");
  } else {
    console.log("[mobile-overlay] src-tauri/Cargo.toml already has mobile crate-types");
  }
}

function applyAndroidOverlay() {
  const androidAppDir = path.join(repoRoot, "src-tauri", "gen", "android", "app");
  if (!fs.existsSync(androidAppDir)) {
    throw new Error(
      `Android project not found at ${androidAppDir}. Run "pnpm tauri android init --ci" first.`,
    );
  }

  // 1. Copy KeepAliveService.kt into the generated package directory
  const kotlinDir = path.join(
    androidAppDir,
    "src",
    "main",
    "java",
    "com",
    "pppolf",
    "termpulse",
  );
  fs.mkdirSync(kotlinDir, { recursive: true });
  fs.copyFileSync(
    path.join(__dirname, "KeepAliveService.kt"),
    path.join(kotlinDir, "KeepAliveService.kt"),
  );
  console.log("[mobile-overlay] Installed KeepAliveService.kt");

  // 1b. Replace the template MainActivity with our edge-to-edge aware version
  //     (pads the WebView by system-bar / cutout / IME insets and exposes the
  //     `TermPulseNative` JS bridge for bar colours, keyboard state, and APK updates).
  fs.copyFileSync(
    path.join(__dirname, "MainActivity.kt"),
    path.join(kotlinDir, "MainActivity.kt"),
  );
  fs.copyFileSync(
    path.join(__dirname, "AndroidUpdater.kt"),
    path.join(kotlinDir, "AndroidUpdater.kt"),
  );
  console.log("[mobile-overlay] Installed MainActivity.kt and AndroidUpdater.kt");

  // 1c. Keep the @JavascriptInterface bridge methods through R8 in release builds
  const proguardPath = path.join(androidAppDir, "proguard-rules.pro");
  const keepRule = [
    "",
    "# TermPulse: keep the TermPulseNative WebView bridge",
    "-keepclassmembers class com.pppolf.termpulse.MainActivity$NativeBridge {",
    "    @android.webkit.JavascriptInterface <methods>;",
    "}",
    "",
  ].join("\n");
  const proguard = fs.existsSync(proguardPath) ? fs.readFileSync(proguardPath, "utf8") : "";
  if (!proguard.includes("MainActivity$NativeBridge")) {
    fs.writeFileSync(proguardPath, proguard + keepRule, "utf8");
    console.log("[mobile-overlay] Added R8 keep rule for the TermPulseNative bridge");
  }

  // 2. Patch AndroidManifest.xml idempotently
  const manifestPath = path.join(androidAppDir, "src", "main", "AndroidManifest.xml");
  let manifest = fs.readFileSync(manifestPath, "utf8");

  const permissions = [
    "android.permission.ACCESS_NETWORK_STATE",
    "android.permission.FOREGROUND_SERVICE",
    "android.permission.FOREGROUND_SERVICE_DATA_SYNC",
    "android.permission.POST_NOTIFICATIONS",
    "android.permission.REQUEST_INSTALL_PACKAGES",
    "android.permission.USE_BIOMETRIC",
  ];
  const missingPerms = permissions.filter((perm) => !manifest.includes(perm));
  if (missingPerms.length > 0) {
    const block = missingPerms
      .map((perm) => `    <uses-permission android:name="${perm}" />`)
      .join("\n");
    manifest = manifest.replace(/<application\b/, `${block}\n\n    <application`);
  }

  if (!manifest.includes("android:windowSoftInputMode")) {
    manifest = manifest.replace(
      /(<activity\b[^>]*android:name="\.MainActivity"[^>]*)/,
      '$1\n            android:windowSoftInputMode="adjustResize"',
    );
  }

  if (!manifest.includes(".KeepAliveService")) {
    const serviceTag = [
      "        <service",
      '            android:name=".KeepAliveService"',
      '            android:exported="false"',
      '            android:foregroundServiceType="dataSync" />',
    ].join("\n");
    manifest = manifest.replace("</application>", `${serviceTag}\n    </application>`);
  }

  fs.writeFileSync(manifestPath, manifest, "utf8");
  console.log("[mobile-overlay] Patched AndroidManifest.xml (permissions, adjustResize, KeepAliveService)");

  // 3. Sync TermPulse launcher, adaptive, monochrome, and status-bar notification icons
  //    from src-tauri/icons/android/ into the generated Android project so APK builds always
  //    ship the latest brand icons (and never fall back to the default Tauri template icons).
  syncAndroidIcons(androidAppDir, manifestPath);
}

function copyDirRecursive(srcDir, dstDir) {
  fs.mkdirSync(dstDir, { recursive: true });
  for (const entry of fs.readdirSync(srcDir, { withFileTypes: true })) {
    const srcPath = path.join(srcDir, entry.name);
    const dstPath = path.join(dstDir, entry.name);
    if (entry.isDirectory()) {
      copyDirRecursive(srcPath, dstPath);
    } else if (entry.isFile()) {
      fs.copyFileSync(srcPath, dstPath);
    }
  }
}

function syncAndroidIcons(androidAppDir, manifestPath) {
  const srcIconsDir = path.join(repoRoot, "src-tauri", "icons", "android");
  const resDir = path.join(androidAppDir, "src", "main", "res");
  if (!fs.existsSync(srcIconsDir)) {
    console.warn(`[mobile-overlay] Warning: ${srcIconsDir} not found; skipping icon sync`);
    return;
  }

  // Remove any template vector/xml launcher drawables that could shadow or conflict with our assets
  const staleTemplateFiles = [
    path.join(resDir, "drawable", "ic_launcher_foreground.xml"),
    path.join(resDir, "drawable-v24", "ic_launcher_foreground.xml"),
    path.join(resDir, "drawable", "ic_launcher_background.xml"),
    path.join(resDir, "mipmap-anydpi-v26", "ic_launcher.xml"),
    path.join(resDir, "mipmap-anydpi-v26", "ic_launcher_round.xml"),
  ];
  for (const file of staleTemplateFiles) {
    if (fs.existsSync(file)) {
      fs.rmSync(file, { force: true });
    }
  }

  // Prevent AAPT2 duplicate color resource error if colors.xml also defines ic_launcher_background
  const colorsXmlPath = path.join(resDir, "values", "colors.xml");
  const srcBgXmlPath = path.join(srcIconsDir, "values", "ic_launcher_background.xml");
  if (fs.existsSync(colorsXmlPath) && fs.existsSync(srcBgXmlPath)) {
    const colorsRaw = fs.readFileSync(colorsXmlPath, "utf8");
    const colorsCleaned = colorsRaw.replace(
      /^[ \t]*<color\s+name="ic_launcher_background"[^>]*>.*?<\/color>[ \t]*\r?\n?/gm,
      "",
    );
    if (colorsCleaned !== colorsRaw) {
      fs.writeFileSync(colorsXmlPath, colorsCleaned, "utf8");
    }
  }

  copyDirRecursive(srcIconsDir, resDir);

  // Ensure AndroidManifest.xml wires both android:icon and android:roundIcon
  if (fs.existsSync(manifestPath)) {
    let manifest = fs.readFileSync(manifestPath, "utf8");
    let changed = false;
    if (!manifest.includes("android:roundIcon=")) {
      manifest = manifest.replace(
        /(<application\b[^>]*android:icon="[^"]*")/,
        '$1\n        android:roundIcon="@mipmap/ic_launcher_round"',
      );
      changed = true;
    }
    if (changed) {
      fs.writeFileSync(manifestPath, manifest, "utf8");
    }
  }

  console.log("[mobile-overlay] Synced Android launcher, adaptive, monochrome, and notification icons");
}

if (args.has("--enable-mobile-crate-types")) {
  enableMobileCrateTypes();
} else {
  enableMobileCrateTypes();
  applyAndroidOverlay();
}
