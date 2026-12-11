use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use russh::ChannelMsg;
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::ssh::SshSession;

const TELEMETRY_EXEC_TIMEOUT: Duration = Duration::from_secs(4);
const MAX_OUTPUT_BYTES: usize = 64 * 1024;

const REMOTE_PROBE_CMD: &str = concat!(
    "printf '__HOST__\\n'; hostname 2>/dev/null || uname -n; uname -r; uname -m; ",
    "printf '__OS__\\n'; ",
    "if [ -f /etc/os-release ]; then ",
    "  (grep -m1 '^PRETTY_NAME=' /etc/os-release 2>/dev/null | cut -d= -f2- | tr -d '\"') || uname -sr; ",
    "elif command -v sw_vers >/dev/null 2>&1; then ",
    "  printf '%s %s\\n' \"$(sw_vers -productName 2>/dev/null)\" \"$(sw_vers -productVersion 2>/dev/null)\"; ",
    "else uname -sr; fi; ",
    "printf '__CORES__\\n'; (nproc 2>/dev/null || grep -c '^processor' /proc/cpuinfo 2>/dev/null || sysctl -n hw.ncpu 2>/dev/null || echo 1); ",
    "printf '__STAT__\\n'; ",
    "if [ -r /proc/stat ]; then head -n 1 /proc/stat 2>/dev/null; ",
    "elif sysctl -n kern.cp_time >/dev/null 2>&1; then printf 'BSDCPU %s\\n' \"$(sysctl -n kern.cp_time 2>/dev/null)\"; ",
    "else ps -A -o %cpu= 2>/dev/null | awk '{s+=$1} END {printf \"PCT %.1f\\n\", s}'; fi; ",
    "printf '__LOAD__\\n'; (cat /proc/loadavg 2>/dev/null || sysctl -n vm.loadavg 2>/dev/null || uptime 2>/dev/null); ",
    "printf '__UPTIME__\\n'; ",
    "if [ -r /proc/uptime ]; then cat /proc/uptime 2>/dev/null; ",
    "else sysctl -n kern.boottime 2>/dev/null | sed -n 's/.*sec *= *\\([0-9][0-9]*\\).*/BOOTSEC \\1/p'; fi; ",
    "printf '__MEM__\\n'; ",
    "if [ -r /proc/meminfo ]; then cat /proc/meminfo 2>/dev/null; ",
    "elif command -v vm_stat >/dev/null 2>&1; then ",
    "  printf 'DARWIN_TOTAL %s\\n' \"$(sysctl -n hw.memsize 2>/dev/null || echo 0)\"; ",
    "  vm_stat 2>/dev/null; ",
    "  sysctl -n vm.swapusage 2>/dev/null | sed 's/^/DARWIN_SWAP /'; ",
    "elif sysctl -n hw.physmem >/dev/null 2>&1; then ",
    "  printf 'BSD_MEM %s %s %s %s\\n' \"$(sysctl -n hw.physmem 2>/dev/null || echo 0)\" \"$(sysctl -n vm.stats.vm.v_page_size 2>/dev/null || echo 4096)\" \"$(sysctl -n vm.stats.vm.v_free_count 2>/dev/null || echo 0)\" \"$(sysctl -n vm.stats.vm.v_inactive_count 2>/dev/null || echo 0)\"; ",
    "fi; ",
    "printf '__DISK__\\n'; df -kP 2>/dev/null | awk 'NR>1 && ($6==\"/\" || ($1 ~ /^\\// && $6 !~ /^\\/(proc|sys|dev|run|snap|boot\\/efi|System\\/Volumes\\/(VM|Preboot|Update|xarts|iSCPreboot|Hardware))/))' | head -n 6; ",
    "printf '__NET__\\n'; ",
    "if [ -r /proc/net/dev ]; then cat /proc/net/dev 2>/dev/null; ",
    "elif command -v netstat >/dev/null 2>&1; then printf 'SOURCE:netstat\\n'; netstat -ibn 2>/dev/null; fi; ",
    "printf '__SVC__\\n'; ",
    "if [ -d /run/systemd/system ] && command -v systemctl >/dev/null 2>&1; then ",
    "  echo 'SOURCE:systemd'; ",
    "  systemctl list-units --type=service --state=running --no-pager --no-legend --plain 2>/dev/null | head -n 40; ",
    "elif [ -d /run/openrc ] && command -v rc-status >/dev/null 2>&1; then ",
    "  echo 'SOURCE:openrc'; ",
    "  rc-status -a 2>/dev/null | head -n 40; ",
    "else ",
    "  echo 'SOURCE:process'; ",
    "  (ps -eo pid=,user=,pcpu=,pmem=,comm=,args= --sort=-pcpu 2>/dev/null || ps -Ao pid=,user=,pcpu=,pmem=,comm=,args= -r 2>/dev/null || ps -o pid,user,comm,args 2>/dev/null) | head -n 35; ",
    "fi; ",
    "printf '__DOCKER__\\n'; ",
    "if command -v docker >/dev/null 2>&1; then ",
    "  docker ps --format '{{.ID}}\t{{.Names}}\t{{.Image}}\t{{.Status}}\t{{.Ports}}' 2>/dev/null | head -n 25; ",
    "fi; ",
    "printf '__GPU__\\n'; ",
    "_nvsmi=''; ",
    "if command -v nvidia-smi >/dev/null 2>&1; then _nvsmi=nvidia-smi; ",
    "elif [ -x /usr/local/nvidia/bin/nvidia-smi ]; then _nvsmi=/usr/local/nvidia/bin/nvidia-smi; fi; ",
    "if [ -n \"$_nvsmi\" ]; then ",
    "  printf 'SOURCE:nvidia\\n'; ",
    "  if command -v timeout >/dev/null 2>&1; then ",
    "    timeout 2 \"$_nvsmi\" --query-gpu=index,name,utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw,power.limit --format=csv,noheader,nounits 2>/dev/null | head -n 16; ",
    "  else ",
    "    \"$_nvsmi\" --query-gpu=index,name,utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw,power.limit --format=csv,noheader,nounits 2>/dev/null | head -n 16; ",
    "  fi; ",
    "else ",
    "  _gi=0; ",
    "  for _gf in /sys/class/drm/card*/device/gpu_busy_percent; do ",
    "    [ -r \"$_gf\" ] || continue; ",
    "    _gd=${_gf%/gpu_busy_percent}; ",
    "    [ -r \"$_gd/mem_info_vram_total\" ] || continue; ",
    "    [ \"$_gi\" -eq 0 ] && printf 'SOURCE:amd\\n'; ",
    "    _gn='AMD GPU'; [ -r \"$_gd/product_name\" ] && _gn=$(tr '\\t\\r\\n' '   ' < \"$_gd/product_name\" 2>/dev/null); ",
    "    [ -n \"$_gn\" ] || _gn='AMD GPU'; ",
    "    _gu=$(cat \"$_gf\" 2>/dev/null); ",
    "    _gmu=$(cat \"$_gd/mem_info_vram_used\" 2>/dev/null); ",
    "    _gmt=$(cat \"$_gd/mem_info_vram_total\" 2>/dev/null); ",
    "    _gt=$(cat \"$_gd\"/hwmon/hwmon*/temp1_input 2>/dev/null | head -n 1); ",
    "    _gp=$(cat \"$_gd\"/hwmon/hwmon*/power1_average \"$_gd\"/hwmon/hwmon*/power1_input 2>/dev/null | head -n 1); ",
    "    _gpl=$(cat \"$_gd\"/hwmon/hwmon*/power1_cap 2>/dev/null | head -n 1); ",
    "    printf '%s\\t%s\\t%s\\t%s\\t%s\\t%s\\t%s\\t%s\\n' \"$_gi\" \"$_gn\" \"$_gu\" \"$_gmu\" \"$_gmt\" \"$_gt\" \"$_gp\" \"$_gpl\"; ",
    "    _gi=$((_gi+1)); ",
    "    [ \"$_gi\" -ge 16 ] && break; ",
    "  done; ",
    "fi"
);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskMetrics {
    pub mount: String,
    pub filesystem: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub used_percent: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningService {
    pub name: String,
    pub state: String,
    pub source: String,
    pub description: String,
    pub pid: Option<u32>,
    pub user: Option<String>,
    pub cpu_percent: Option<f32>,
    pub mem_percent: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContainerInfo {
    pub id: String,
    pub name: String,
    pub image: String,
    pub status: String,
    pub ports: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuMetrics {
    pub index: u32,
    pub name: String,
    pub vendor: String,
    pub utilization_percent: Option<f32>,
    pub mem_used_bytes: Option<u64>,
    pub mem_total_bytes: Option<u64>,
    pub mem_percent: Option<f32>,
    pub temp_celsius: Option<f32>,
    pub power_draw_watts: Option<f32>,
    pub power_limit_watts: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerTelemetry {
    pub hostname: String,
    pub os_name: String,
    pub kernel: String,
    pub arch: String,
    pub cpu_cores: u32,
    pub cpu_percent: Option<f32>,
    pub load_avg: [f32; 3],
    pub uptime_secs: u64,
    pub mem_total_bytes: u64,
    pub mem_used_bytes: u64,
    pub mem_percent: f32,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_percent: f32,
    pub disks: Vec<DiskMetrics>,
    pub gpus: Vec<GpuMetrics>,
    pub net_rx_bps: Option<u64>,
    pub net_tx_bps: Option<u64>,
    pub service_source: String,
    pub services: Vec<RunningService>,
    pub containers: Vec<ContainerInfo>,
    pub sampled_at_ms: u64,
}

#[derive(Debug, Clone, Copy)]
struct PrevSample {
    cpu_ticks: Option<(u64, u64)>,
    net_rx_bytes: u64,
    net_tx_bytes: u64,
    at: Instant,
}

/// Stateful per-session telemetry collector that runs over an isolated SSH `exec`
/// channel (never touching the interactive PTY) and computes accurate CPU% and
/// network throughput deltas between consecutive samples.
#[derive(Default)]
pub struct TelemetrySampler {
    prev: Mutex<Option<PrevSample>>,
}

impl TelemetrySampler {
    pub fn new() -> Self {
        Self {
            prev: Mutex::new(None),
        }
    }

    pub async fn collect(&self, session: &SshSession) -> Result<ServerTelemetry, CoreError> {
        let raw = run_exec_probe(session).await?;
        let now = Instant::now();
        let prev = self.prev.lock().ok().and_then(|g| *g);
        let (telemetry, next_sample) = parse_probe_output(&raw, prev, now);
        if let Ok(mut guard) = self.prev.lock() {
            *guard = next_sample;
        }
        Ok(telemetry)
    }
}

async fn run_exec_probe(session: &SshSession) -> Result<String, CoreError> {
    let mut channel = tokio::time::timeout(TELEMETRY_EXEC_TIMEOUT, session.open_exec_channel())
        .await
        .map_err(|_| CoreError::Timeout("opening telemetry exec channel timed out".into()))??;

    tokio::time::timeout(
        TELEMETRY_EXEC_TIMEOUT,
        channel.exec(true, REMOTE_PROBE_CMD),
    )
    .await
    .map_err(|_| CoreError::Timeout("telemetry exec request timed out".into()))?
    .map_err(|e| CoreError::ChannelFailed(format!("telemetry exec failed: {e}")))?;

    let mut out = Vec::with_capacity(4096);
    let read_res = tokio::time::timeout(TELEMETRY_EXEC_TIMEOUT, async {
        while let Some(msg) = channel.wait().await {
            match msg {
                ChannelMsg::Data { data } => {
                    let remaining = MAX_OUTPUT_BYTES.saturating_sub(out.len());
                    if remaining > 0 {
                        let take = remaining.min(data.len());
                        out.extend_from_slice(&data[..take]);
                    }
                }
                ChannelMsg::Eof | ChannelMsg::Close => break,
                _ => {}
            }
        }
    })
    .await;

    let _ = channel.close().await;

    if read_res.is_err() && out.is_empty() {
        return Err(CoreError::Timeout(
            "reading remote telemetry timed out".into(),
        ));
    }

    Ok(String::from_utf8_lossy(&out).into_owned())
}

enum CpuStatSample {
    Ticks { total: u64, idle: u64 },
    DirectPercent(f32),
}

fn parse_cpu_stat(stat_line: &str, cpu_cores: u32) -> Option<CpuStatSample> {
    let mut parts = stat_line.split_whitespace();
    let tag = parts.next()?;
    match tag {
        "cpu" => {
            let vals: Vec<u64> = parts.filter_map(|p| p.parse::<u64>().ok()).collect();
            if vals.len() < 4 {
                return None;
            }
            let idle = vals[3].saturating_add(vals.get(4).copied().unwrap_or(0));
            let total: u64 = vals.iter().copied().sum();
            Some(CpuStatSample::Ticks { total, idle })
        }
        "BSDCPU" => {
            // FreeBSD `kern.cp_time`: user nice sys intr idle
            let vals: Vec<u64> = parts.filter_map(|p| p.parse::<u64>().ok()).collect();
            if vals.len() < 5 {
                return None;
            }
            let idle = vals[4];
            let total: u64 = vals.iter().copied().sum();
            Some(CpuStatSample::Ticks { total, idle })
        }
        "PCT" => {
            // macOS `ps -A -o %cpu=` sum across cores
            let sum = parts.next()?.parse::<f64>().ok()?;
            let normalized = (sum / f64::from(cpu_cores.max(1))).clamp(0.0, 100.0);
            Some(CpuStatSample::DirectPercent(
                ((normalized * 10.0).round() / 10.0) as f32,
            ))
        }
        _ => None,
    }
}

fn parse_darwin_size_mb(token: &str) -> u64 {
    let clean = token.trim().trim_end_matches('M').trim_end_matches('G');
    let Ok(val) = clean.parse::<f64>() else {
        return 0;
    };
    if token.ends_with('G') {
        (val * 1024.0 * 1024.0 * 1024.0).max(0.0) as u64
    } else {
        (val * 1024.0 * 1024.0).max(0.0) as u64
    }
}

fn parse_meminfo(lines: &[&str]) -> (u64, u64, u64, u64) {
    if let Some(first) = lines.first().map(|l| l.trim()) {
        if let Some(rest) = first.strip_prefix("DARWIN_TOTAL ") {
            let total_bytes = rest.trim().parse::<u64>().unwrap_or(0);
            let mut page_size: u64 = 4096;
            let mut free_pages: u64 = 0;
            let mut inactive_pages: u64 = 0;
            let mut speculative_pages: u64 = 0;
            let mut swap_total: u64 = 0;
            let mut swap_used: u64 = 0;

            for line in &lines[1..] {
                let t = line.trim();
                if let Some(idx) = t.find("page size of ") {
                    let after = &t[idx + "page size of ".len()..];
                    if let Some(ps) = after.split_whitespace().next().and_then(|s| s.parse::<u64>().ok()) {
                        if ps > 0 {
                            page_size = ps;
                        }
                    }
                } else if let Some(val) = t.strip_prefix("Pages free:") {
                    free_pages = val.trim().trim_end_matches('.').parse::<u64>().unwrap_or(0);
                } else if let Some(val) = t.strip_prefix("Pages inactive:") {
                    inactive_pages = val.trim().trim_end_matches('.').parse::<u64>().unwrap_or(0);
                } else if let Some(val) = t.strip_prefix("Pages speculative:") {
                    speculative_pages = val.trim().trim_end_matches('.').parse::<u64>().unwrap_or(0);
                } else if let Some(sw) = t.strip_prefix("DARWIN_SWAP ") {
                    let tokens: Vec<&str> = sw.split_whitespace().collect();
                    for win in tokens.windows(3) {
                        if win[0] == "total" && win[1] == "=" {
                            swap_total = parse_darwin_size_mb(win[2]);
                        } else if win[0] == "used" && win[1] == "=" {
                            swap_used = parse_darwin_size_mb(win[2]);
                        }
                    }
                }
            }
            let avail_bytes = free_pages
                .saturating_add(inactive_pages)
                .saturating_add(speculative_pages)
                .saturating_mul(page_size);
            let used_bytes = total_bytes.saturating_sub(avail_bytes);
            return (total_bytes, used_bytes, swap_total, swap_used);
        }
        if let Some(rest) = first.strip_prefix("BSD_MEM ") {
            let nums: Vec<u64> = rest
                .split_whitespace()
                .filter_map(|s| s.parse::<u64>().ok())
                .collect();
            if nums.len() >= 4 {
                let total_bytes = nums[0];
                let page_size = nums[1].max(4096);
                let avail_bytes = nums[2].saturating_add(nums[3]).saturating_mul(page_size);
                let used_bytes = total_bytes.saturating_sub(avail_bytes);
                return (total_bytes, used_bytes, 0, 0);
            }
        }
    }

    let mut mem_total_kb = 0u64;
    let mut mem_avail_kb: Option<u64> = None;
    let mut mem_free_kb = 0u64;
    let mut buffers_kb = 0u64;
    let mut cached_kb = 0u64;
    let mut swap_total_kb = 0u64;
    let mut swap_free_kb = 0u64;

    for line in lines {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else { continue };
        let Some(val) = parts.next().and_then(|v| v.parse::<u64>().ok()) else {
            continue;
        };
        match key {
            "MemTotal:" => mem_total_kb = val,
            "MemAvailable:" => mem_avail_kb = Some(val),
            "MemFree:" => mem_free_kb = val,
            "Buffers:" => buffers_kb = val,
            "Cached:" => cached_kb = val,
            "SwapTotal:" => swap_total_kb = val,
            "SwapFree:" => swap_free_kb = val,
            _ => {}
        }
    }

    let avail_kb = mem_avail_kb
        .unwrap_or_else(|| mem_free_kb.saturating_add(buffers_kb).saturating_add(cached_kb));
    let mem_used_kb = mem_total_kb.saturating_sub(avail_kb);
    let swap_used_kb = swap_total_kb.saturating_sub(swap_free_kb);
    (
        mem_total_kb.saturating_mul(1024),
        mem_used_kb.saturating_mul(1024),
        swap_total_kb.saturating_mul(1024),
        swap_used_kb.saturating_mul(1024),
    )
}

fn parse_net_dev(lines: &[&str]) -> (u64, u64) {
    if lines.first().map(|l| l.trim()) == Some("SOURCE:netstat") {
        let mut rx_total = 0u64;
        let mut tx_total = 0u64;
        let mut seen = std::collections::HashSet::new();
        for line in &lines[1..] {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 10 || cols[0] == "Name" || !cols[2].starts_with("<Link#") {
                continue;
            }
            let iface = cols[0];
            if iface.starts_with("lo") || !seen.insert(iface) {
                continue;
            }
            // macOS / FreeBSD `netstat -ibn` Link row:
            // Name Mtu Network Address Ipkts Ierrs Ibytes Opkts Oerrs Obytes [Coll]
            if let (Ok(ibytes), Ok(obytes)) = (cols[6].parse::<u64>(), cols[9].parse::<u64>()) {
                rx_total = rx_total.saturating_add(ibytes);
                tx_total = tx_total.saturating_add(obytes);
            } else if cols.len() >= 11 {
                if let (Ok(ibytes), Ok(obytes)) = (cols[7].parse::<u64>(), cols[10].parse::<u64>())
                {
                    rx_total = rx_total.saturating_add(ibytes);
                    tx_total = tx_total.saturating_add(obytes);
                }
            }
        }
        return (rx_total, tx_total);
    }

    let mut rx_total = 0u64;
    let mut tx_total = 0u64;
    for line in lines {
        let Some((iface_raw, rest)) = line.split_once(':') else {
            continue;
        };
        let iface = iface_raw.trim();
        if iface.is_empty() || iface == "lo" {
            continue;
        }
        let cols: Vec<u64> = rest
            .split_whitespace()
            .filter_map(|s| s.parse::<u64>().ok())
            .collect();
        if cols.len() >= 9 {
            rx_total = rx_total.saturating_add(cols[0]);
            tx_total = tx_total.saturating_add(cols[8]);
        }
    }
    (rx_total, tx_total)
}

fn parse_containers(lines: &[&str]) -> Vec<ContainerInfo> {
    let mut containers = Vec::new();
    for line in lines {
        let trimmed = line.trim_end_matches('\r');
        if trimmed.is_empty() {
            continue;
        }
        let cols: Vec<&str> = trimmed.split('\t').collect();
        if cols.len() < 4 {
            continue;
        }
        let id = cols[0].trim();
        let name = cols[1].trim();
        if id.is_empty() || name.is_empty() {
            continue;
        }
        containers.push(ContainerInfo {
            id: id.to_string(),
            name: name.to_string(),
            image: cols[2].trim().to_string(),
            status: cols[3].trim().to_string(),
            ports: cols.get(4).map(|s| s.trim()).unwrap_or("").to_string(),
        });
    }
    containers
}

fn parse_opt_nonneg_f64(raw: &str) -> Option<f64> {
    raw.trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
}

fn round1_f32(val: f64) -> f32 {
    ((val * 10.0).round() / 10.0) as f32
}

fn compute_mem_percent(used: Option<u64>, total: Option<u64>) -> Option<f32> {
    match (used, total) {
        (Some(u), Some(t)) if t > 0 => {
            Some(round1_f32(((u as f64 / t as f64) * 100.0).clamp(0.0, 100.0)))
        }
        _ => None,
    }
}

fn parse_gpus(lines: &[&str]) -> Vec<GpuMetrics> {
    let mut source = "";
    let mut body_start = 0usize;
    if let Some(first) = lines.first() {
        if let Some(src) = first.trim().strip_prefix("SOURCE:") {
            source = src.trim();
            body_start = 1;
        }
    }

    let mut gpus = Vec::new();
    match source {
        "nvidia" => {
            for line in &lines[body_start..] {
                let clean = line.trim();
                if clean.is_empty() {
                    continue;
                }
                let cols: Vec<&str> = clean.split(',').collect();
                if cols.len() < 8 {
                    continue;
                }
                let Ok(index) = cols[0].trim().parse::<u32>() else {
                    continue;
                };
                let tail = cols.len() - 6;
                let name = cols[1..tail].join(",").trim().to_string();
                if name.is_empty() {
                    continue;
                }
                let utilization_percent = parse_opt_nonneg_f64(cols[tail])
                    .map(|v| round1_f32(v.clamp(0.0, 100.0)));
                let mem_used_bytes = parse_opt_nonneg_f64(cols[tail + 1])
                    .map(|mib| (mib * 1024.0 * 1024.0).round() as u64);
                let mem_total_bytes = parse_opt_nonneg_f64(cols[tail + 2])
                    .map(|mib| (mib * 1024.0 * 1024.0).round() as u64)
                    .filter(|&b| b > 0);
                let mem_percent = compute_mem_percent(mem_used_bytes, mem_total_bytes);
                let temp_celsius = parse_opt_nonneg_f64(cols[tail + 3]).map(round1_f32);
                let power_draw_watts = parse_opt_nonneg_f64(cols[tail + 4]).map(round1_f32);
                let power_limit_watts = parse_opt_nonneg_f64(cols[tail + 5])
                    .filter(|&w| w > 0.0)
                    .map(round1_f32);

                gpus.push(GpuMetrics {
                    index,
                    name,
                    vendor: "nvidia".into(),
                    utilization_percent,
                    mem_used_bytes,
                    mem_total_bytes,
                    mem_percent,
                    temp_celsius,
                    power_draw_watts,
                    power_limit_watts,
                });
            }
        }
        "amd" => {
            for line in &lines[body_start..] {
                let clean = line.trim_end_matches(['\r', '\n']);
                if clean.trim().is_empty() {
                    continue;
                }
                let cols: Vec<&str> = clean.split('\t').collect();
                if cols.len() < 5 {
                    continue;
                }
                let Ok(index) = cols[0].trim().parse::<u32>() else {
                    continue;
                };
                let raw_name = cols[1].trim();
                let name = if raw_name.is_empty() {
                    "AMD GPU".to_string()
                } else {
                    raw_name.to_string()
                };
                let utilization_percent = parse_opt_nonneg_f64(cols[2])
                    .map(|v| round1_f32(v.clamp(0.0, 100.0)));
                let mem_used_bytes = cols[3].trim().parse::<u64>().ok();
                let mem_total_bytes = cols[4].trim().parse::<u64>().ok().filter(|&b| b > 0);
                let mem_percent = compute_mem_percent(mem_used_bytes, mem_total_bytes);
                let temp_celsius = cols
                    .get(5)
                    .and_then(|s| parse_opt_nonneg_f64(s))
                    .map(|mdeg| round1_f32(mdeg / 1000.0));
                let power_draw_watts = cols
                    .get(6)
                    .and_then(|s| parse_opt_nonneg_f64(s))
                    .map(|uw| round1_f32(uw / 1_000_000.0));
                let power_limit_watts = cols
                    .get(7)
                    .and_then(|s| parse_opt_nonneg_f64(s))
                    .filter(|&uw| uw > 0.0)
                    .map(|uw| round1_f32(uw / 1_000_000.0));

                gpus.push(GpuMetrics {
                    index,
                    name,
                    vendor: "amd".into(),
                    utilization_percent,
                    mem_used_bytes,
                    mem_total_bytes,
                    mem_percent,
                    temp_celsius,
                    power_draw_watts,
                    power_limit_watts,
                });
            }
        }
        _ => {}
    }

    gpus.sort_by_key(|g| g.index);
    gpus
}

fn parse_disks(lines: &[&str]) -> Vec<DiskMetrics> {
    let mut disks = Vec::new();
    let mut seen_mounts = std::collections::HashSet::new();
    for line in lines {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 6 {
            continue;
        }
        let filesystem = cols[0].to_string();
        let Ok(total_kb) = cols[1].parse::<u64>() else {
            continue;
        };
        let Ok(used_kb) = cols[2].parse::<u64>() else {
            continue;
        };
        let mount = cols[5..].join(" ");
        if total_kb == 0 || !seen_mounts.insert(mount.clone()) {
            continue;
        }
        let total_bytes = total_kb.saturating_mul(1024);
        let used_bytes = used_kb.saturating_mul(1024);
        let used_percent = ((used_bytes as f64 / total_bytes as f64) * 100.0).clamp(0.0, 100.0) as f32;
        disks.push(DiskMetrics {
            mount,
            filesystem,
            total_bytes,
            used_bytes,
            used_percent: (used_percent * 10.0).round() / 10.0,
        });
    }
    disks.sort_by(|a, b| {
        let a_root = a.mount == "/";
        let b_root = b.mount == "/";
        b_root.cmp(&a_root).then_with(|| a.mount.cmp(&b.mount))
    });
    disks
}

fn parse_services(lines: &[&str]) -> (String, Vec<RunningService>) {
    let mut source = "process".to_string();
    let mut body_start = 0usize;
    if let Some(first) = lines.first() {
        if let Some(src) = first.trim().strip_prefix("SOURCE:") {
            source = src.trim().to_string();
            body_start = 1;
        }
    }

    let mut services = Vec::new();
    match source.as_str() {
        "systemd" => {
            for line in &lines[body_start..] {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let mut cols = trimmed.splitn(5, char::is_whitespace).filter(|s| !s.is_empty());
                let Some(unit) = cols.next() else { continue };
                let _load = cols.next();
                let _active = cols.next();
                let sub = cols.next().unwrap_or("running");
                let desc = cols.next().unwrap_or("").trim();
                let clean_name = unit.strip_suffix(".service").unwrap_or(unit).to_string();
                services.push(RunningService {
                    name: clean_name,
                    state: sub.to_string(),
                    source: "systemd".into(),
                    description: desc.to_string(),
                    pid: None,
                    user: None,
                    cpu_percent: None,
                    mem_percent: None,
                });
            }
        }
        "openrc" => {
            for line in &lines[body_start..] {
                let trimmed = line.trim();
                if !trimmed.contains("[ started ]") {
                    continue;
                }
                if let Some(name) = trimmed.split_whitespace().next() {
                    services.push(RunningService {
                        name: name.to_string(),
                        state: "running".into(),
                        source: "openrc".into(),
                        description: "OpenRC service".into(),
                        pid: None,
                        user: None,
                        cpu_percent: None,
                        mem_percent: None,
                    });
                }
            }
        }
        _ => {
            for line in &lines[body_start..] {
                let trimmed = line.trim();
                if trimmed.is_empty()
                    || trimmed.starts_with("PID ")
                    || trimmed.contains("__HOST__")
                    || trimmed.contains("SOURCE:process")
                {
                    continue;
                }
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                if parts.len() < 3 {
                    continue;
                }
                let Ok(pid) = parts[0].parse::<u32>() else {
                    continue;
                };
                let user = parts[1].to_string();

                // Distinguish GNU `ps -eo pid,user,pcpu,pmem,comm,args` (parts[2] & parts[3] are floats)
                // from BusyBox `ps -o pid,user,comm,args`.
                let (cpu_pct, mem_pct, comm, args) = if parts.len() >= 6
                    && parts[2].parse::<f32>().is_ok()
                    && parts[3].parse::<f32>().is_ok()
                {
                    (
                        parts[2].parse::<f32>().ok(),
                        parts[3].parse::<f32>().ok(),
                        parts[4],
                        parts[5..].join(" "),
                    )
                } else {
                    (None, None, parts[2], parts[3..].join(" "))
                };

                // Skip kernel threads `[...]` and transient probe helpers
                if comm.starts_with('[')
                    || comm == "ps"
                    || comm == "head"
                    || comm == "awk"
                    || args.contains("printf '__HOST__")
                {
                    continue;
                }

                services.push(RunningService {
                    name: comm.to_string(),
                    state: "running".into(),
                    source: "process".into(),
                    description: if args.is_empty() {
                        comm.to_string()
                    } else {
                        args
                    },
                    pid: Some(pid),
                    user: Some(user),
                    cpu_percent: cpu_pct,
                    mem_percent: mem_pct,
                });
                if services.len() >= 25 {
                    break;
                }
            }
        }
    }

    (source, services)
}

fn parse_probe_output(
    raw: &str,
    prev: Option<PrevSample>,
    now: Instant,
) -> (ServerTelemetry, Option<PrevSample>) {
    let mut section = "";
    let mut host_lines = Vec::new();
    let mut os_lines = Vec::new();
    let mut core_lines = Vec::new();
    let mut stat_lines = Vec::new();
    let mut load_lines = Vec::new();
    let mut uptime_lines = Vec::new();
    let mut mem_lines = Vec::new();
    let mut disk_lines = Vec::new();
    let mut net_lines = Vec::new();
    let mut svc_lines = Vec::new();
    let mut docker_lines = Vec::new();
    let mut gpu_lines = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("__") && trimmed.ends_with("__") {
            section = trimmed;
            continue;
        }
        match section {
            "__HOST__" => host_lines.push(trimmed),
            "__OS__" => os_lines.push(trimmed),
            "__CORES__" => core_lines.push(trimmed),
            "__STAT__" => stat_lines.push(trimmed),
            "__LOAD__" => load_lines.push(trimmed),
            "__UPTIME__" => uptime_lines.push(trimmed),
            "__MEM__" => mem_lines.push(line),
            "__DISK__" => disk_lines.push(trimmed),
            "__NET__" => net_lines.push(line),
            "__SVC__" => svc_lines.push(line),
            "__DOCKER__" => docker_lines.push(line),
            "__GPU__" => gpu_lines.push(line),
            _ => {}
        }
    }

    let hostname = host_lines.first().copied().unwrap_or("unknown").to_string();
    let kernel = host_lines.get(1).copied().unwrap_or("").to_string();
    let arch = host_lines.get(2).copied().unwrap_or("").to_string();
    let os_name = os_lines
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or("Linux")
        .to_string();
    let cpu_cores = core_lines
        .first()
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|&c| c > 0)
        .unwrap_or(1);

    let load_vals: Vec<f32> = load_lines
        .first()
        .map(|l| {
            let cleaned = l.trim().trim_start_matches('{').trim_end_matches('}');
            cleaned
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|s| !s.is_empty())
                .filter_map(|p| p.parse::<f32>().ok())
                .take(3)
                .collect()
        })
        .unwrap_or_default();
    let load_avg = [
        load_vals.first().copied().unwrap_or(0.0),
        load_vals.get(1).copied().unwrap_or(0.0),
        load_vals.get(2).copied().unwrap_or(0.0),
    ];

    let now_epoch_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let uptime_secs = uptime_lines
        .first()
        .map(|l| {
            if let Some(boot) = l.strip_prefix("BOOTSEC ") {
                boot.trim()
                    .parse::<u64>()
                    .ok()
                    .map(|b| now_epoch_secs.saturating_sub(b))
                    .unwrap_or(0)
            } else {
                l.split_whitespace()
                    .next()
                    .and_then(|v| v.parse::<f64>().ok())
                    .map(|v| v.max(0.0) as u64)
                    .unwrap_or(0)
            }
        })
        .unwrap_or(0);

    let (mem_total_bytes, mem_used_bytes, swap_total_bytes, swap_used_bytes) =
        parse_meminfo(&mem_lines);
    let mem_percent = if mem_total_bytes > 0 {
        (((mem_used_bytes as f64 / mem_total_bytes as f64) * 100.0).clamp(0.0, 100.0) * 10.0)
            .round() as f32
            / 10.0
    } else {
        0.0
    };
    let swap_percent = if swap_total_bytes > 0 {
        (((swap_used_bytes as f64 / swap_total_bytes as f64) * 100.0).clamp(0.0, 100.0) * 10.0)
            .round() as f32
            / 10.0
    } else {
        0.0
    };

    let disks = parse_disks(&disk_lines);
    let (net_rx_bytes, net_tx_bytes) = parse_net_dev(&net_lines);
    let cpu_stat = stat_lines
        .first()
        .and_then(|l| parse_cpu_stat(l, cpu_cores));
    let cpu_ticks = match cpu_stat {
        Some(CpuStatSample::Ticks { total, idle }) => Some((total, idle)),
        _ => None,
    };

    let mut cpu_percent = match cpu_stat {
        Some(CpuStatSample::DirectPercent(pct)) => Some(pct),
        _ => None,
    };
    let mut net_rx_bps = None;
    let mut net_tx_bps = None;

    if let Some(p) = prev {
        if let (Some((total, idle)), Some((prev_total, prev_idle))) = (cpu_ticks, p.cpu_ticks) {
            let dt = total.saturating_sub(prev_total);
            let di = idle.saturating_sub(prev_idle);
            if dt > 0 {
                let busy = dt.saturating_sub(di) as f64 / dt as f64;
                cpu_percent = Some(((busy * 100.0).clamp(0.0, 100.0) * 10.0).round() as f32 / 10.0);
            }
        }
        let elapsed = now.saturating_duration_since(p.at).as_secs_f64();
        if elapsed >= 0.1 {
            net_rx_bps =
                Some((net_rx_bytes.saturating_sub(p.net_rx_bytes) as f64 / elapsed).round() as u64);
            net_tx_bps =
                Some((net_tx_bytes.saturating_sub(p.net_tx_bytes) as f64 / elapsed).round() as u64);
        }
    }

    let next_sample = Some(PrevSample {
        cpu_ticks,
        net_rx_bytes,
        net_tx_bytes,
        at: now,
    });

    let (service_source, services) = parse_services(&svc_lines);
    let containers = parse_containers(&docker_lines);
    let gpus = parse_gpus(&gpu_lines);
    let sampled_at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    (
        ServerTelemetry {
            hostname,
            os_name,
            kernel,
            arch,
            cpu_cores,
            cpu_percent,
            load_avg,
            uptime_secs,
            mem_total_bytes,
            mem_used_bytes,
            mem_percent,
            swap_total_bytes,
            swap_used_bytes,
            swap_percent,
            disks,
            gpus,
            net_rx_bps,
            net_tx_bps,
            service_source,
            services,
            containers,
            sampled_at_ms,
        },
        next_sample,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RAW_SYSTEMD: &str = "\
__HOST__
prod-web-01
6.8.0-45-generic
x86_64
__OS__
Ubuntu 24.04.1 LTS
__CORES__
4
__STAT__
cpu  1000 0 500 8000 500 0 0 0 0 0
__LOAD__
0.42 0.31 0.25 1/240 12345
__UPTIME__
172800.55 650000.12
__MEM__
MemTotal:        8000000 kB
MemFree:         1000000 kB
MemAvailable:    6000000 kB
SwapTotal:       2000000 kB
SwapFree:        1500000 kB
__DISK__
/dev/nvme0n1p2  100000000  40000000  60000000  40% /
/dev/nvme0n1p3   50000000  10000000  40000000  20% /data
__NET__
Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo: 123456 100 0 0 0 0 0 0 123456 100 0 0 0 0 0 0
  eth0: 1000000 500 0 0 0 0 0 0 2000000 600 0 0 0 0 0 0
__SVC__
SOURCE:systemd
nginx.service loaded active running A high performance web server
docker.service loaded active running Docker Application Container Engine
ssh.service loaded active running OpenBSD Secure Shell server
";

    #[test]
    fn parses_systemd_probe_and_computes_cpu_net_deltas() {
        let t0 = Instant::now();
        let (first, prev) = parse_probe_output(SAMPLE_RAW_SYSTEMD, None, t0);
        assert_eq!(first.hostname, "prod-web-01");
        assert_eq!(first.os_name, "Ubuntu 24.04.1 LTS");
        assert_eq!(first.cpu_cores, 4);
        assert!(first.cpu_percent.is_none());
        assert_eq!(first.mem_percent, 25.0);
        assert_eq!(first.swap_percent, 25.0);
        assert_eq!(first.disks.len(), 2);
        assert_eq!(first.disks[0].mount, "/");
        assert_eq!(first.disks[0].used_percent, 40.0);
        assert_eq!(first.service_source, "systemd");
        assert_eq!(first.services.len(), 3);
        assert_eq!(first.services[0].name, "nginx");
        assert_eq!(first.services[0].description, "A high performance web server");

        // Second sample 2 seconds later: +2000 total ticks, +1500 idle -> 25% CPU; +40KB rx, +20KB tx -> 20KB/s, 10KB/s
        let second_raw = SAMPLE_RAW_SYSTEMD
            .replace(
                "cpu  1000 0 500 8000 500 0 0 0 0 0",
                "cpu  1400 0 600 9500 500 0 0 0 0 0",
            )
            .replace(
                "eth0: 1000000 500 0 0 0 0 0 0 2000000",
                "eth0: 1040000 520 0 0 0 0 0 0 2020000",
            );
        let t1 = t0 + Duration::from_secs(2);
        let (second, _) = parse_probe_output(&second_raw, prev, t1);
        assert_eq!(second.cpu_percent, Some(25.0));
        assert_eq!(second.net_rx_bps, Some(20_000));
        assert_eq!(second.net_tx_bps, Some(10_000));
    }

    #[test]
    fn parses_process_fallback_for_containers_and_filters_probe_noise() {
        let raw = "\
__SVC__
SOURCE:process
    1 root      0.0  0.1 sshd            /usr/sbin/sshd -D -e
   42 nginx     1.2  0.4 nginx           nginx: worker process
   99 testuser  0.0  0.0 sh              sh -c printf '__HOST__\\n'
  100 testuser  0.0  0.0 ps              ps -eo pid,user
";
        let (res, _) = parse_probe_output(raw, None, Instant::now());
        assert_eq!(res.service_source, "process");
        assert_eq!(res.services.len(), 2);
        assert_eq!(res.services[0].name, "sshd");
        assert_eq!(res.services[0].pid, Some(1));
        assert_eq!(res.services[1].name, "nginx");
        assert_eq!(res.services[1].cpu_percent, Some(1.2));
    }

    #[test]
    fn parses_docker_containers_and_macos_darwin_probe() {
        let raw = "\
__HOST__
mac-build-01
24.1.0
arm64
__OS__
macOS 15.1
__CORES__
8
__STAT__
PCT 160.0
__LOAD__
{ 1.25 1.10 0.95 }
__UPTIME__
BOOTSEC 1700000000
__MEM__
DARWIN_TOTAL 17179869184
Mach Virtual Memory Statistics: (page size of 16384 bytes)
Pages free:                                131072.
Pages inactive:                            131072.
Pages speculative:                              0.
DARWIN_SWAP total = 2048.00M  used = 512.00M  free = 1536.00M
__DISK__
/dev/disk3s1s1  500000000  250000000  250000000  50% /
__NET__
SOURCE:netstat
Name  Mtu   Network       Address            Ipkts Ierrs     Ibytes    Opkts Oerrs     Obytes  Coll
lo0   16384 <Link#1>                         10000     0    9999999    10000     0    9999999     0
en0   1500  <Link#4>      aa:bb:cc:dd:ee:ff  50000     0   40000000    30000     0   20000000     0
__SVC__
SOURCE:process
__DOCKER__
a1b2c3d4e5f6\tweb-api\tnginx:1.27\tUp 3 hours\t0.0.0.0:8080->80/tcp
f6e5d4c3b2a1\tredis-cache\tredis:7-alpine\tUp 2 days\t6379/tcp
";
        let t0 = Instant::now();
        let (first, prev) = parse_probe_output(raw, None, t0);
        assert_eq!(first.os_name, "macOS 15.1");
        assert_eq!(first.cpu_cores, 8);
        assert_eq!(first.cpu_percent, Some(20.0));
        assert_eq!(first.load_avg, [1.25, 1.10, 0.95]);
        assert_eq!(first.mem_total_bytes, 17_179_869_184);
        assert_eq!(first.mem_percent, 75.0);
        assert_eq!(first.swap_percent, 25.0);
        assert_eq!(first.containers.len(), 2);
        assert_eq!(first.containers[0].name, "web-api");
        assert_eq!(first.containers[0].image, "nginx:1.27");
        assert_eq!(first.containers[1].name, "redis-cache");

        // Second sample 2s later: +100KB rx, +50KB tx on en0
        let raw2 = raw.replace("40000000    30000     0   20000000", "40100000    30000     0   20050000");
        let (second, _) = parse_probe_output(&raw2, prev, t0 + Duration::from_secs(2));
        assert_eq!(second.net_rx_bps, Some(50_000));
        assert_eq!(second.net_tx_bps, Some(25_000));
    }

    #[test]
    fn parses_nvidia_gpu_telemetry_including_na_fields_and_errors() {
        let raw = "\
__GPU__
SOURCE:nvidia
0, NVIDIA GeForce RTX 4090, 84, 18432, 24564, 67, 312.45, 450.00
1, NVIDIA A100-SXM4-80GB, [N/A], 40960, 81920, 52, [Not Supported], [N/A]
NVIDIA-SMI has failed because it couldn't communicate with the NVIDIA driver.
";
        let (res, _) = parse_probe_output(raw, None, Instant::now());
        assert_eq!(res.gpus.len(), 2);

        let g0 = &res.gpus[0];
        assert_eq!(g0.index, 0);
        assert_eq!(g0.name, "NVIDIA GeForce RTX 4090");
        assert_eq!(g0.vendor, "nvidia");
        assert_eq!(g0.utilization_percent, Some(84.0));
        assert_eq!(g0.mem_used_bytes, Some(18432 * 1024 * 1024));
        assert_eq!(g0.mem_total_bytes, Some(24564 * 1024 * 1024));
        assert_eq!(g0.mem_percent, Some(75.0));
        assert_eq!(g0.temp_celsius, Some(67.0));
        assert_eq!(g0.power_draw_watts, Some(312.5));
        assert_eq!(g0.power_limit_watts, Some(450.0));

        let g1 = &res.gpus[1];
        assert_eq!(g1.index, 1);
        assert_eq!(g1.name, "NVIDIA A100-SXM4-80GB");
        assert_eq!(g1.utilization_percent, None);
        assert_eq!(g1.mem_percent, Some(50.0));
        assert_eq!(g1.temp_celsius, Some(52.0));
        assert_eq!(g1.power_draw_watts, None);
        assert_eq!(g1.power_limit_watts, None);
    }

    #[test]
    fn parses_amd_sysfs_gpu_telemetry() {
        let raw = "\
__GPU__
SOURCE:amd
0\tAMD Instinct MI250X\t65\t34359738368\t68719476736\t58000\t220500000\t500000000
1\t\t12\t1073741824\t8589934592\t\t\t
";
        let (res, _) = parse_probe_output(raw, None, Instant::now());
        assert_eq!(res.gpus.len(), 2);

        let g0 = &res.gpus[0];
        assert_eq!(g0.index, 0);
        assert_eq!(g0.name, "AMD Instinct MI250X");
        assert_eq!(g0.vendor, "amd");
        assert_eq!(g0.utilization_percent, Some(65.0));
        assert_eq!(g0.mem_percent, Some(50.0));
        assert_eq!(g0.temp_celsius, Some(58.0));
        assert_eq!(g0.power_draw_watts, Some(220.5));
        assert_eq!(g0.power_limit_watts, Some(500.0));

        let g1 = &res.gpus[1];
        assert_eq!(g1.index, 1);
        assert_eq!(g1.name, "AMD GPU");
        assert_eq!(g1.utilization_percent, Some(12.0));
        assert_eq!(g1.mem_percent, Some(12.5));
        assert_eq!(g1.temp_celsius, None);
        assert_eq!(g1.power_draw_watts, None);
        assert_eq!(g1.power_limit_watts, None);
    }
}
