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

  // 2. Patch AndroidManifest.xml idempotently
  const manifestPath = path.join(androidAppDir, "src", "main", "AndroidManifest.xml");
  let manifest = fs.readFileSync(manifestPath, "utf8");

  const permissions = [
    "android.permission.ACCESS_NETWORK_STATE",
    "android.permission.FOREGROUND_SERVICE",
    "android.permission.FOREGROUND_SERVICE_DATA_SYNC",
    "android.permission.POST_NOTIFICATIONS",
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
}

if (args.has("--enable-mobile-crate-types")) {
  enableMobileCrateTypes();
} else {
  enableMobileCrateTypes();
  applyAndroidOverlay();
}
