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
  const card = document.querySelector(`.download-card[data-platform="${os}"]`);
  const badge = document.querySelector(`[data-rec="${os}"]`);
  if (card) {
    card.classList.add("is-recommended");
  }
  if (badge) {
    badge.hidden = false;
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
  return null;
}

function applyReleaseData(data) {
  const tag = data.tag || (data.version ? `v${String(data.version).replace(/^v/, "")}` : "v1.1.0");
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
  let readyCount = 0;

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
        verEl.textContent = sizeText ? `${tag} · ${sizeText}` : tag;
      }
      if (sizeText) {
        btn.title = `${item.name} (${sizeText})`;
      }
      readyCount += 1;
    } else {
      btn.href = GITHUB_RELEASES_PAGE;
      btn.target = "_blank";
      btn.rel = "noopener noreferrer";
      btn.removeAttribute("download");
      btn.setAttribute("aria-disabled", "true");
      if (verEl) {
        verEl.textContent = "构建同步中";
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
    } else if (readyCount < allButtons.length) {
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
        tag: rel.tag_name || "v1.1.0",
        version: (rel.tag_name || "1.1.0").replace(/^v/, ""),
        pub_date: rel.published_at,
        assets,
      });
      return;
    }
  } catch {
    // Offline or not yet published
  }

  // 3. Initial state while first CI build is in flight
  applyReleaseData({ tag: "v1.1.0", version: "1.1.0", assets: {} });
}

setupResponsiveNavbar();
highlightCurrentPlatform();
void loadReleaseManifest();
