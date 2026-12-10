// Conditional Popover polyfill only when native support is missing.
if (!Object.hasOwn(HTMLElement.prototype, "popover")) {
  import("https://unpkg.com/@oddbird/popover-polyfill@latest/dist/popover.min.js").catch(
    () => undefined,
  );
}

const GITHUB_REPO = "pppolf/TermPulse";
const LOCAL_MANIFEST_URL = "./releases/downloads.json";
const GITHUB_LATEST_API = `https://api.github.com/repos/${GITHUB_REPO}/releases/latest`;
const GITHUB_RELEASES_PAGE = `https://github.com/${GITHUB_REPO}/releases`;
const GITHUB_ACTIONS_PAGE = `https://github.com/${GITHUB_REPO}/actions`;

function setupResponsiveNavbar() {
  const header = document.getElementById("site-header");
  const inner = document.getElementById("header-inner");
  const menu = document.getElementById("site-menu");
  if (!header || !inner || !menu) {
    return;
  }

  let lastMeasuredWidth = 0;

  function updateLayout() {
    const isCurrentlyWide = header.classList.contains("is-wide");
    const currentWidth = header.clientWidth;

    if (!isCurrentlyWide && currentWidth <= lastMeasuredWidth && lastMeasuredWidth > 0) {
      return;
    }

    const wasOpen = !isCurrentlyWide && menu.matches(":popover-open");
    header.classList.add("is-measuring");
    header.classList.add("is-wide");
    menu.removeAttribute("popover");

    const fitsInline = inner.scrollWidth <= inner.clientWidth + 1;
    lastMeasuredWidth = currentWidth;

    if (!fitsInline) {
      header.classList.remove("is-wide");
      menu.setAttribute("popover", "auto");
      if (wasOpen && typeof menu.showPopover === "function") {
        try {
          menu.showPopover();
        } catch {
          // ignore if polyfill not yet ready
        }
      }
    }

    requestAnimationFrame(() => {
      header.classList.remove("is-measuring");
    });
  }

  const ro = new ResizeObserver(updateLayout);
  ro.observe(header);
  ro.observe(menu);
  updateLayout();

  // Close mobile popover when clicking an anchor link and update aria-current.
  const navLinks = Array.from(menu.querySelectorAll("a[data-nav]"));
  function setActiveNav(key) {
    for (const link of navLinks) {
      if (link.dataset.nav === key) {
        link.setAttribute("aria-current", key === "download" ? "page" : "location");
      } else {
        link.removeAttribute("aria-current");
      }
    }
  }

  for (const link of navLinks) {
    link.addEventListener("click", () => {
      setActiveNav(link.dataset.nav || "download");
      if (!header.classList.contains("is-wide") && typeof menu.hidePopover === "function") {
        try {
          menu.hidePopover();
        } catch {
          // ignore
        }
      }
    });
  }

  // Sync active nav item with scroll position.
  const sections = ["download", "features", "guide"]
    .map((id) => document.getElementById(id))
    .filter(Boolean);
  if (sections.length > 0 && "IntersectionObserver" in window) {
    const io = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            setActiveNav(entry.target.id);
          }
        }
      },
      { rootMargin: "-35% 0px -55% 0px" },
    );
    for (const sec of sections) {
      io.observe(sec);
    }
  }
}

function detectPlatform() {
  const ua = (navigator.userAgent || "").toLowerCase();
  const plat = (navigator.platform || "").toLowerCase();
  // Check Android before Linux because Android UAs include "Linux; Android ..."
  if (ua.includes("android")) {
    return "android";
  }
  if (ua.includes("win") || plat.includes("win")) {
    return "windows";
  }
  if (ua.includes("mac") || plat.includes("mac")) {
    return "macos";
  }
  if (ua.includes("linux") || plat.includes("linux")) {
    return "linux";
  }
  return null;
}

function highlightCurrentPlatform() {
  const os = detectPlatform();
  if (!os) {
    return;
  }
  const card = document.querySelector(`[data-platform="${os}"]`);
  const badge = document.querySelector(`[data-rec="${os}"]`);
  if (card) {
    card.classList.add("is-recommended");
  }
  if (badge) {
    badge.hidden = false;
  }
  // On Android devices, move the Android card first in DOM order so visual & focus order stay in sync
  if (os === "android") {
    const stack = document.getElementById("downloads-stack");
    const mobileWrap = document.getElementById("mobile-card-wrap");
    if (stack && mobileWrap) {
      stack.prepend(mobileWrap);
    }
  }
}

function formatBytes(bytes) {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return "";
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(0)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function classifyAssetKey(filename) {
  const name = filename.toLowerCase();
  if (name.endsWith(".sig") || name.endsWith(".json") || name.endsWith(".tar.gz")) {
    return null;
  }
  if (name.endsWith("-setup.exe") || name.endsWith(".exe")) {
    return "windows-nsis";
  }
  if (name.endsWith(".msi")) {
    return "windows-msi";
  }
  if (name.endsWith(".dmg")) {
    if (name.includes("aarch64") || name.includes("arm64")) {
      return "macos-arm64";
    }
    return "macos-x64";
  }
  if (name.endsWith(".appimage")) {
    return "linux-appimage";
  }
  if (name.endsWith(".deb")) {
    return "linux-deb";
  }
  if (name.endsWith(".apk")) {
    return "android-arm64";
  }
  return null;
}

function applyReleaseData(data) {
  const tag = data.tag || (data.version ? `v${String(data.version).replace(/^v/, "")}` : "v1.3.1");
  const pillVersion = document.getElementById("pill-version");
  if (pillVersion) {
    pillVersion.textContent = tag;
  }

  for (const el of document.querySelectorAll("[data-ver-tag]")) {
    el.textContent = tag;
  }

  const releaseMeta = document.getElementById("release-meta");
  if (releaseMeta && data.pub_date) {
    const parsed = new Date(data.pub_date);
    if (!Number.isNaN(parsed.getTime())) {
      const dateStr = parsed.toLocaleDateString("zh-CN", {
        year: "numeric",
        month: "2-digit",
        day: "2-digit",
      });
      releaseMeta.textContent = `最新正式版 ${tag} · 发布于 ${dateStr} · MIT 开源`;
    }
  }

  const assetsMap = data.assets || {};
  const allButtons = Array.from(document.querySelectorAll("a[data-asset]"));
  const desktopButtons = allButtons.filter((b) => b.dataset.asset !== "android-arm64");
  let readyCount = 0;
  let desktopReadyCount = 0;

  for (const btn of allButtons) {
    const key = btn.dataset.asset;
    const item = key ? assetsMap[key] : null;
    const verEl = btn.querySelector("[data-ver-tag]");
    if (item && item.url) {
      btn.href = item.url;
      btn.removeAttribute("target");
      btn.removeAttribute("rel");
      btn.setAttribute("download", item.name || "");
      btn.removeAttribute("aria-disabled");
      const sizeText = formatBytes(item.size);
      if (verEl) {
        verEl.textContent = sizeText || tag;
      }
      if (sizeText) {
        btn.title = `${item.name} (${tag} · ${sizeText})`;
      }
      readyCount += 1;
      if (key !== "android-arm64") {
        desktopReadyCount += 1;
      }
    } else if (key === "android-arm64") {
      btn.href = `${GITHUB_ACTIONS_PAGE}/workflows/build-mobile.yml`;
      btn.target = "_blank";
      btn.rel = "noopener noreferrer";
      btn.removeAttribute("download");
      btn.removeAttribute("aria-disabled");
      if (verEl) {
        verEl.textContent = "测试包 ↗";
      }
      btn.title = "Android APK 随下一正式版同步开放本站直链；点击可前往 GitHub Actions 获取最新构建";
    } else {
      btn.href = GITHUB_RELEASES_PAGE;
      btn.target = "_blank";
      btn.rel = "noopener noreferrer";
      btn.removeAttribute("download");
      btn.setAttribute("aria-disabled", "true");
      if (verEl) {
        verEl.textContent = "构建中";
      }
      btn.title = "该平台安装包正在构建同步中，点击可前往 GitHub Releases 查看";
    }
  }

  const winSizeEl = document.querySelector('[data-size="windows-nsis"]');
  if (winSizeEl && assetsMap["windows-nsis"]?.size) {
    winSizeEl.textContent = formatBytes(assetsMap["windows-nsis"].size);
  }

  // Render SHA-256 checksum table when hashes are present.
  const entries = Object.values(assetsMap).filter((item) => item && item.name && item.sha256);
  const checksumBox = document.getElementById("checksum-box");
  const checksumVer = document.getElementById("checksum-ver");
  const tbody = document.getElementById("checksum-tbody");
  if (checksumBox && tbody && entries.length > 0) {
    if (checksumVer) {
      checksumVer.textContent = tag;
    }
    tbody.replaceChildren();
    for (const item of entries) {
      const tr = document.createElement("tr");
      const tdName = document.createElement("td");
      tdName.textContent = item.name;
      const tdSize = document.createElement("td");
      tdSize.textContent = formatBytes(item.size) || "—";
      const tdHash = document.createElement("td");
      tdHash.textContent = item.sha256;
      tr.append(tdName, tdSize, tdHash);
      tbody.append(tr);
    }
    checksumBox.hidden = false;
  }

  const banner = document.getElementById("status-banner");
  if (banner) {
    if (readyCount === 0) {
      banner.hidden = false;
      banner.replaceChildren();
      banner.append(
        document.createTextNode(
          `${tag} 三端安装包正在云端自动编译打包中，完成后将自动开放本站高速直链下载。你也可以 `,
        ),
      );
      const link = document.createElement("a");
      link.href = GITHUB_ACTIONS_PAGE;
      link.target = "_blank";
      link.rel = "noopener noreferrer";
      link.textContent = "查看实时构建进度 ↗";
      banner.append(link);
    } else if (desktopReadyCount < desktopButtons.length) {
      banner.hidden = false;
      banner.replaceChildren();
      banner.append(
        document.createTextNode(
          `${tag} 已有 ${readyCount} 个安装包开放本站高速直链下载，其余平台正在自动构建同步中 · `,
        ),
      );
      const link = document.createElement("a");
      link.href = GITHUB_ACTIONS_PAGE;
      link.target = "_blank";
      link.rel = "noopener noreferrer";
      link.textContent = "查看构建状态 ↗";
      banner.append(link);
    } else {
      banner.hidden = true;
    }
  }
}

async function loadReleaseManifest() {
  // 1. Primary: cloud mirror downloads.json (fast, direct download from your server)
  try {
    const res = await fetch(LOCAL_MANIFEST_URL, { cache: "no-store" });
    if (res.ok) {
      const data = await res.json();
      if (data && data.assets && Object.keys(data.assets).length > 0) {
        applyReleaseData(data);
        return;
      }
    }
  } catch {
    // Fall through to GitHub Releases API
  }

  // 2. Fallback: GitHub Releases latest API
  try {
    const res = await fetch(GITHUB_LATEST_API, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (res.ok) {
      const rel = await res.json();
      const assets = {};
      for (const a of rel.assets || []) {
        const key = classifyAssetKey(a.name || "");
        if (key && !assets[key]) {
          assets[key] = {
            name: a.name,
            size: a.size,
            url: a.browser_download_url,
          };
        }
      }
      applyReleaseData({
        tag: rel.tag_name || "v1.3.1",
        version: (rel.tag_name || "1.3.1").replace(/^v/, ""),
        pub_date: rel.published_at,
        assets,
      });
      return;
    }
  } catch {
    // Offline or not yet published
  }

  // 3. Initial state while first CI build is in flight
  applyReleaseData({ tag: "v1.3.1", version: "1.3.1", assets: {} });
}

function setupCopyButtons() {
  const timers = new WeakMap();
  let lastMessage = "";

  function report(button, ok) {
    const tip = button.nextElementSibling;
    clearTimeout(timers.get(button));
    button.removeAttribute("data-copied");
    button.removeAttribute("data-failed");

    let message = ok ? "已复制" : "复制失败";
    if (message === lastMessage) {
      // VoiceOver skips identical consecutive live-region strings
      message += "\u00A0";
    }
    lastMessage = message;

    if (tip) {
      tip.textContent = "";
    }
    void button.offsetWidth;
    button.setAttribute(ok ? "data-copied" : "data-failed", "");
    if (tip) {
      requestAnimationFrame(() => {
        tip.textContent = message;
      });
    }

    timers.set(
      button,
      setTimeout(() => {
        button.removeAttribute("data-copied");
        button.removeAttribute("data-failed");
        if (tip) {
          tip.textContent = "";
        }
      }, 2000),
    );
  }

  function legacyCopy(text) {
    const previousFocus = document.activeElement;
    const field = Object.assign(document.createElement("textarea"), { value: text });
    field.setAttribute("readonly", "");
    field.style.cssText = "position:fixed;inset-block-start:0;opacity:0";
    document.body.append(field);
    field.select();
    try {
      return document.execCommand("copy");
    } finally {
      field.remove();
      if (previousFocus instanceof HTMLElement) {
        previousFocus.focus({ preventScroll: true });
      }
    }
  }

  async function copy(button, target) {
    const text = target.matches("input, textarea")
      ? target.value
      : target.innerText.trim();
    if (!text) {
      return;
    }
    try {
      await navigator.clipboard.writeText(text);
      report(button, true);
    } catch {
      if (legacyCopy(text)) {
        report(button, true);
      } else {
        report(button, false);
      }
    }
  }

  if ("CommandEvent" in window) {
    // Invoker command events do not bubble: listen in the capture phase on document.
    document.addEventListener(
      "command",
      (event) => {
        if (
          event.command === "--copy" &&
          event.source instanceof HTMLButtonElement &&
          event.target instanceof HTMLElement
        ) {
          void copy(event.source, event.target);
        }
      },
      true,
    );
  } else {
    document.addEventListener("click", (event) => {
      if (event.defaultPrevented || !(event.target instanceof Element)) {
        return;
      }
      const button = event.target.closest('button[command="--copy"]');
      if (!(button instanceof HTMLButtonElement)) {
        return;
      }
      const targetId = button.getAttribute("commandfor");
      const target = targetId ? document.getElementById(targetId) : null;
      if (target) {
        void copy(button, target);
      }
    });
  }
}

setupResponsiveNavbar();
highlightCurrentPlatform();
setupCopyButtons();
void loadReleaseManifest();
