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
    "printf '__OS__\\n'; (grep -m1 '^PRETTY_NAME=' /etc/os-release 2>/dev/null | cut -d= -f2- | tr -d '\"') || uname -sr; ",
    "printf '__CORES__\\n'; (nproc 2>/dev/null || grep -c '^processor' /proc/cpuinfo 2>/dev/null || echo 1); ",
    "printf '__STAT__\\n'; head -n 1 /proc/stat 2>/dev/null; ",
    "printf '__LOAD__\\n'; cat /proc/loadavg 2>/dev/null; ",
    "printf '__UPTIME__\\n'; cat /proc/uptime 2>/dev/null; ",
    "printf '__MEM__\\n'; cat /proc/meminfo 2>/dev/null; ",
    "printf '__DISK__\\n'; df -kP 2>/dev/null | awk 'NR>1 && ($6==\"/\" || ($1 ~ /^\\// && $6 !~ /^\\/(proc|sys|dev|run|snap|boot\\/efi)/))' | head -n 6; ",
    "printf '__NET__\\n'; cat /proc/net/dev 2>/dev/null; ",
    "printf '__SVC__\\n'; ",
    "if [ -d /run/systemd/system ] && command -v systemctl >/dev/null 2>&1; then ",
    "  echo 'SOURCE:systemd'; ",
    "  systemctl list-units --type=service --state=running --no-pager --no-legend --plain 2>/dev/null | head -n 40; ",
    "elif [ -d /run/openrc ] && command -v rc-status >/dev/null 2>&1; then ",
    "  echo 'SOURCE:openrc'; ",
    "  rc-status -a 2>/dev/null | head -n 40; ",
    "else ",
    "  echo 'SOURCE:process'; ",
    "  (ps -eo pid=,user=,pcpu=,pmem=,comm=,args= --sort=-pcpu 2>/dev/null || ps -o pid,user,comm,args 2>/dev/null) | head -n 35; ",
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
    pub net_rx_bps: Option<u64>,
    pub net_tx_bps: Option<u64>,
    pub service_source: String,
    pub services: Vec<RunningService>,
    pub sampled_at_ms: u64,
}

#[derive(Debug, Clone, Copy)]
struct PrevSample {
    cpu_total: u64,
    cpu_idle: u64,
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

fn parse_cpu_ticks(stat_line: &str) -> Option<(u64, u64)> {
    let mut parts = stat_line.split_whitespace();
    if parts.next()? != "cpu" {
        return None;
    }
    let vals: Vec<u64> = parts.filter_map(|p| p.parse::<u64>().ok()).collect();
    if vals.len() < 4 {
        return None;
    }
    let idle = vals[3].saturating_add(vals.get(4).copied().unwrap_or(0));
    let total: u64 = vals.iter().copied().sum();
    Some((total, idle))
}

fn parse_meminfo(lines: &[&str]) -> (u64, u64, u64, u64) {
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
            l.split_whitespace()
                .take(3)
                .filter_map(|p| p.parse::<f32>().ok())
                .collect()
        })
        .unwrap_or_default();
    let load_avg = [
        load_vals.first().copied().unwrap_or(0.0),
        load_vals.get(1).copied().unwrap_or(0.0),
        load_vals.get(2).copied().unwrap_or(0.0),
    ];

    let uptime_secs = uptime_lines
        .first()
        .and_then(|l| l.split_whitespace().next())
        .and_then(|v| v.parse::<f64>().ok())
        .map(|v| v.max(0.0) as u64)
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
    let cpu_ticks = stat_lines.first().and_then(|l| parse_cpu_ticks(l));

    let mut cpu_percent = None;
    let mut net_rx_bps = None;
    let mut net_tx_bps = None;

    if let Some(p) = prev {
        if let Some((total, idle)) = cpu_ticks {
            let dt = total.saturating_sub(p.cpu_total);
            let di = idle.saturating_sub(p.cpu_idle);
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

    let next_sample = cpu_ticks.map(|(cpu_total, cpu_idle)| PrevSample {
        cpu_total,
        cpu_idle,
        net_rx_bytes,
        net_tx_bytes,
        at: now,
    });

    let (service_source, services) = parse_services(&svc_lines);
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
            net_rx_bps,
            net_tx_bps,
            service_source,
            services,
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
}
