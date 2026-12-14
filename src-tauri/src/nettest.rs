//! Connection test: ping, jitter and packet loss to the home router and a few
//! large public servers. Only runs when the user clicks the button, sends plain
//! ICMP echo requests (like the `ping` command) and nothing else.
//!
//! Comparing the router with the internet tells the user *where* the problem is:
//! bad results to the router = Wi-Fi / home network, good router but bad
//! internet = the provider or the route.

use crate::i18n::t;
use serde::Serialize;

/// How many pings per target. 30 × ~60 ms ≈ 2 seconds per target, all targets in parallel.
pub const COUNT: usize = 30;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TargetResult {
    pub name: String,
    pub address: String,
    pub sent: usize,
    pub received: usize,
    pub loss_pct: f64,
    pub min_ms: Option<u32>,
    pub avg_ms: Option<f64>,
    pub max_ms: Option<u32>,
    /// Average difference between consecutive replies. High jitter = stutter and rubber-banding.
    pub jitter_ms: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NetTest {
    pub targets: Vec<TargetResult>,
    /// Plain-language conclusion.
    pub verdict: String,
}

/// Turn raw round-trip times (None = no reply) into a result.
pub fn summarize(name: String, address: String, rtts: &[Option<u32>]) -> TargetResult {
    let ok: Vec<u32> = rtts.iter().flatten().copied().collect();
    let sent = rtts.len();
    let received = ok.len();
    let loss_pct = if sent == 0 {
        0.0
    } else {
        100.0 * (sent - received) as f64 / sent as f64
    };
    let avg_ms = (!ok.is_empty()).then(|| ok.iter().map(|&v| v as f64).sum::<f64>() / ok.len() as f64);
    let jitter_ms = (ok.len() >= 2).then(|| {
        let diffs: f64 = ok.windows(2).map(|w| (w[0] as f64 - w[1] as f64).abs()).sum();
        diffs / (ok.len() - 1) as f64
    });
    TargetResult {
        name,
        address,
        sent,
        received,
        loss_pct,
        min_ms: ok.iter().min().copied(),
        avg_ms,
        max_ms: ok.iter().max().copied(),
        jitter_ms,
    }
}

fn is_bad(r: &TargetResult) -> bool {
    r.received == 0 || r.loss_pct >= 2.0 || r.jitter_ms.unwrap_or(0.0) >= 10.0
}

/// The first target is the router (if found), the rest are internet servers.
pub fn verdict(router: Option<&TargetResult>, internet: &[TargetResult]) -> String {
    let internet_bad = internet.iter().filter(|r| is_bad(r)).count();
    let all_unreachable = !internet.is_empty() && internet.iter().all(|r| r.received == 0);
    let router_bad = router.is_some_and(is_bad);
    let best_avg = internet
        .iter()
        .filter_map(|r| r.avg_ms)
        .fold(f64::INFINITY, f64::min);

    if all_unreachable && !router_bad {
        return t(
            "Serwery w internecie nie odpowiadają. Możliwe, że nie ma internetu albo zapora/sieć blokuje ping.",
            "Internet servers don't answer. There may be no internet, or a firewall/network blocks ping.",
        );
    }
    if router_bad {
        return t(
            "Problem jest już między komputerem a routerem (straty lub skoki pingu). Najczęściej to Wi-Fi: podłącz kabel, przysuń się do routera albo zmień pasmo na 5 GHz.",
            "The problem is already between this PC and the router (loss or ping spikes). Most often it's Wi-Fi: use a cable, move closer to the router or switch to 5 GHz.",
        );
    }
    if internet_bad > 0 {
        return t(
            "Sieć domowa działa dobrze, ale połączenie z internetem ma straty lub skoki. Sprawdź, czy nikt nie pobiera dużych plików (aktualizacje, torrenty, chmura). Jeśli to się powtarza, zgłoś to dostawcy internetu z tym wynikiem.",
            "Your home network is fine, but the internet connection has loss or spikes. Check that nothing is downloading big files (updates, torrents, cloud sync). If it keeps happening, report it to your provider with this result.",
        );
    }
    if best_avg.is_finite() && best_avg > 60.0 {
        return t(
            "Połączenie jest stabilne, ale ping do najbliższych serwerów jest dość wysoki. Kabel zamiast Wi-Fi może trochę pomóc; reszta zależy od dostawcy internetu i odległości do serwera gry.",
            "The connection is stable, but ping to the nearest servers is quite high. A cable instead of Wi-Fi can help a bit; the rest depends on your provider and the distance to the game server.",
        );
    }
    t(
        "Połączenie wygląda dobrze: niski ping, bez strat i bez dużych skoków.",
        "The connection looks good: low ping, no loss and no big spikes.",
    )
}

/// Run the whole test. Windows only.
#[cfg(windows)]
pub fn run() -> Result<NetTest, String> {
    let mut targets: Vec<(String, std::net::Ipv4Addr)> = vec![];
    let router = default_gateway();
    if let Some(gw) = router {
        targets.push((t("Twój router", "Your router"), gw));
    }
    targets.push(("Cloudflare".into(), std::net::Ipv4Addr::new(1, 1, 1, 1)));
    targets.push(("Google".into(), std::net::Ipv4Addr::new(8, 8, 8, 8)));
    targets.push(("Quad9".into(), std::net::Ipv4Addr::new(9, 9, 9, 9)));

    let handles: Vec<_> = targets
        .into_iter()
        .map(|(name, ip)| {
            std::thread::spawn(move || {
                let rtts = ping_many(ip, COUNT);
                summarize(name, ip.to_string(), &rtts)
            })
        })
        .collect();
    let mut results = vec![];
    for h in handles {
        results.push(h.join().map_err(|_| "ping thread panicked".to_string())?);
    }
    let (router_result, internet) = if router.is_some() {
        (Some(&results[0]), &results[1..])
    } else {
        (None, &results[..])
    };
    let verdict = verdict(router_result, internet);
    Ok(NetTest {
        targets: results,
        verdict,
    })
}

#[cfg(not(windows))]
pub fn run() -> Result<NetTest, String> {
    Err(t(
        "Test połączenia działa tylko w Windows.",
        "The connection test only works on Windows.",
    ))
}

/// Default gateway of the connected network adapter, from WMI.
#[cfg(windows)]
fn default_gateway() -> Option<std::net::Ipv4Addr> {
    use serde::Deserialize;
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Cfg {
        #[serde(rename = "DefaultIPGateway")]
        default_ip_gateway: Option<Vec<String>>,
    }
    let con = crate::checks::wmi().ok()?;
    let cfgs: Vec<Cfg> = con
        .raw_query("SELECT DefaultIPGateway FROM Win32_NetworkAdapterConfiguration WHERE IPEnabled = TRUE")
        .ok()?;
    cfgs.into_iter()
        .flat_map(|c| c.default_ip_gateway.unwrap_or_default())
        .find_map(|g| g.parse().ok())
}

/// Send `count` ICMP echo requests, ~50 ms apart. None = no reply within 1 s.
#[cfg(windows)]
fn ping_many(ip: std::net::Ipv4Addr, count: usize) -> Vec<Option<u32>> {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, ICMP_ECHO_REPLY,
    };
    const IP_SUCCESS: u32 = 0;

    // SAFETY: plain Win32 call, the handle is closed below.
    let handle = unsafe { IcmpCreateFile() };
    if handle == INVALID_HANDLE_VALUE {
        return vec![None; count];
    }
    // IcmpSendEcho wants the address in network byte order.
    let dest = u32::from_ne_bytes(ip.octets());
    let payload = [0x52u8; 32];
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        // Room for one reply, its data and the 8 bytes of an ICMP error, as the docs require.
        let mut buf = [0u8; std::mem::size_of::<ICMP_ECHO_REPLY>() + 32 + 8 + 16];
        // SAFETY: buffers are valid for the sizes passed; the handle is open.
        let n = unsafe {
            IcmpSendEcho(
                handle,
                dest,
                payload.as_ptr().cast(),
                payload.len() as u16,
                std::ptr::null(),
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                1000,
            )
        };
        let rtt = if n > 0 {
            // SAFETY: on success the buffer starts with an ICMP_ECHO_REPLY.
            let reply: ICMP_ECHO_REPLY = unsafe { std::ptr::read_unaligned(buf.as_ptr().cast()) };
            (reply.Status == IP_SUCCESS).then_some(reply.RoundTripTime)
        } else {
            None
        };
        out.push(rtt);
        if i + 1 < count {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    // SAFETY: handle came from IcmpCreateFile.
    unsafe { IcmpCloseHandle(handle) };
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_counts_loss_and_jitter() {
        let r = summarize("x".into(), "1.1.1.1".into(), &[Some(10), Some(20), None, Some(10)]);
        assert_eq!(r.sent, 4);
        assert_eq!(r.received, 3);
        assert_eq!(r.loss_pct, 25.0);
        assert_eq!(r.min_ms, Some(10));
        assert_eq!(r.max_ms, Some(20));
        assert_eq!(r.jitter_ms, Some(10.0));
    }

    #[test]
    fn no_replies_gives_empty_stats() {
        let r = summarize("x".into(), "1.1.1.1".into(), &[None, None]);
        assert_eq!(r.loss_pct, 100.0);
        assert_eq!(r.avg_ms, None);
        assert_eq!(r.jitter_ms, None);
    }

    #[test]
    fn router_problem_is_reported_first() {
        crate::i18n::set_language("en");
        let bad = summarize("r".into(), "192.168.1.1".into(), &[Some(2), None, Some(40), Some(2)]);
        let good = summarize("g".into(), "8.8.8.8".into(), &[Some(15), Some(16), Some(15)]);
        assert!(verdict(Some(&bad), std::slice::from_ref(&good)).contains("Wi-Fi"));
        assert!(verdict(Some(&good), std::slice::from_ref(&good)).contains("looks good"));
    }
}
