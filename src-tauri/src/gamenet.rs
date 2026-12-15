//! "Game server" test: which server the running game talks to right now, and
//! whether lag comes from Wi-Fi / the home network, the internet provider or
//! the game server. Runs only when the user clicks.
//!
//! 1. The game's own traffic shows its server. Windows only reveals the UDP
//!    peers of a process to administrators, so RigCheck starts Windows' own
//!    tools `logman` (records network events of all programs for ~6 s, no
//!    packet contents) and `tracerpt` (turns them into text) with the usual
//!    admin prompt. Only the game's destination addresses are kept.
//! 2. ICMP traceroute to find the first hop of the provider.
//! 3. 60 s of pings to the router, the provider and the server (or the last
//!    hop that answers, as many game servers ignore ping), watching for
//!    spikes that repeat, which is typical of Wi-Fi background scans.

use crate::i18n::t;
use crate::nettest::{summarize, TargetResult};
use serde::Serialize;
use std::net::Ipv4Addr;

pub const SECS: u64 = 60;

/// (seconds since start, round trip in ms or None when lost)
#[cfg_attr(not(windows), allow(dead_code))]
type Series = Vec<(f64, Option<u32>)>;

#[derive(Debug, Clone, Serialize)]
pub struct GameNet {
    pub game: String,
    /// "1.2.3.4:27015 (UDP)"
    pub server: Option<String>,
    pub server_answers: bool,
    pub targets: Vec<TargetResult>,
    pub verdict: String,
    pub notes: Vec<String>,
}

/* ---------- Pure parts (tested) ---------- */

pub fn is_public(ip: Ipv4Addr) -> bool {
    !(ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_multicast() || ip.is_broadcast() || ip.is_unspecified()
        // carrier-grade NAT 100.64.0.0/10
        || (ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1])))
}

/// From `tracerpt` XML: the public address the game sent most packets to.
/// Send events of Microsoft-Windows-Kernel-Network: 10 = TCPv4, 42 = UDPv4.
pub fn server_from_xml(xml: &str, pid: u32) -> Option<(Ipv4Addr, u16, bool)> {
    let mut counts: std::collections::HashMap<(Ipv4Addr, u16, bool), usize> = Default::default();
    for ev in xml.split("<Event ").skip(1) {
        let id: u32 = match between(ev, "<EventID>", "</EventID>").and_then(|s| s.trim().parse().ok()) {
            Some(v) => v,
            None => continue,
        };
        let udp = match id {
            42 => true,
            10 => false,
            _ => continue,
        };
        if data(ev, "PID").and_then(|p| p.parse::<u32>().ok()) != Some(pid) {
            continue;
        }
        let Some(addr) = data(ev, "daddr").and_then(|a| parse_ip(&a)) else { continue };
        let port = data(ev, "dport").and_then(|p| p.parse::<u16>().ok()).unwrap_or(0);
        if is_public(addr) {
            *counts.entry((addr, port, udp)).or_default() += 1;
        }
    }
    // Prefer UDP (game traffic) over TCP (web, chat, stats).
    counts.into_iter().max_by_key(|((_, _, udp), n)| (*udp, *n)).map(|(k, _)| k)
}

fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let i = s.find(a)? + a.len();
    let j = s[i..].find(b)? + i;
    Some(&s[i..j])
}

fn data(ev: &str, name: &str) -> Option<String> {
    let tag = format!("<Data Name=\"{name}\">");
    between(ev, &tag, "</Data>").map(|s| s.trim().to_string())
}

/// "1.2.3.4" or a raw number in network byte order.
fn parse_ip(s: &str) -> Option<Ipv4Addr> {
    s.parse::<Ipv4Addr>().ok().or_else(|| {
        let v = if let Some(h) = s.strip_prefix("0x") { u32::from_str_radix(h, 16).ok()? } else { s.parse::<u32>().ok()? };
        Some(Ipv4Addr::from(v.to_le_bytes()))
    })
}

/// Times (s) of ping spikes: lost replies or >30 ms above the median.
pub fn spikes(series: &[(f64, Option<u32>)]) -> Vec<f64> {
    let mut ok: Vec<u32> = series.iter().filter_map(|x| x.1).collect();
    if ok.len() < 10 {
        return vec![];
    }
    ok.sort_unstable();
    let median = ok[ok.len() / 2] as f64;
    series
        .iter()
        .filter(|(_, r)| r.is_none_or(|v| v as f64 > median + 30.0))
        .map(|(t, _)| *t)
        .collect()
}

/// Group spikes closer than 3 s into bursts; return the burst start times.
pub fn bursts(spikes: &[f64]) -> Vec<f64> {
    let mut out: Vec<f64> = vec![];
    let mut last = f64::NEG_INFINITY;
    for &s in spikes {
        if s - last > 3.0 {
            out.push(s);
        }
        last = s;
    }
    out
}

/// A repeating period (s) if the bursts come at regular intervals.
pub fn period(bursts: &[f64]) -> Option<f64> {
    if bursts.len() < 2 {
        return None;
    }
    let gaps: Vec<f64> = bursts.windows(2).map(|w| w[1] - w[0]).collect();
    let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
    (mean >= 8.0 && gaps.iter().all(|g| (g - mean).abs() <= mean * 0.2 + 1.0)).then_some(mean)
}

fn bad(r: &TargetResult) -> bool {
    r.received > 0 && (r.loss_pct >= 2.0 || r.jitter_ms.unwrap_or(0.0) >= 8.0 || r.max_ms.unwrap_or(0) as f64 > r.avg_ms.unwrap_or(0.0) + 60.0)
}

/// Where the problem is. `router`, `isp`, `server` may be missing.
pub fn verdict(router: Option<&TargetResult>, isp: Option<&TargetResult>, server: Option<&TargetResult>, wifi: bool) -> String {
    if router.is_some_and(bad) {
        return if wifi {
            t(
                "Winne jest Wi-Fi: już do routera ping skacze albo pakiety giną. Podłącz kabel albo przysuń się do routera (pasmo 5 GHz).",
                "Wi-Fi is the problem: ping already jumps or packets get lost on the way to the router. Use a cable or move closer to the router (5 GHz band).",
            )
        } else {
            t(
                "Problem jest w sieci domowej: już do routera ping skacze albo pakiety giną. Sprawdź kabel, router i czy ktoś w domu nie pobiera dużych plików.",
                "The problem is in your home network: ping already jumps or packets get lost on the way to the router. Check the cable, the router and whether someone at home is downloading big files.",
            )
        };
    }
    if isp.is_some_and(bad) && server.is_none_or(bad) {
        return t(
            "Sieć domowa jest w porządku, ale skoki zaczynają się u dostawcy internetu. Jeśli to się powtarza, zgłoś to dostawcy z tym wynikiem.",
            "Your home network is fine, but the spikes start at your internet provider. If it keeps happening, report it to your provider with this result.",
        );
    }
    if server.is_some_and(bad) {
        return t(
            "Do dostawcy wszystko jest stabilne, a skoki są dopiero na trasie do serwera gry. Spróbuj innego regionu/serwera w grze; Ty sam nic tu nie poprawisz.",
            "Everything is stable up to your provider; the spikes only appear on the route to the game server. Try another region/server in the game; nothing on your side will fix it.",
        );
    }
    match server.and_then(|s| s.avg_ms) {
        Some(ms) if ms > 80.0 => t(
            format!("Połączenie jest stabilne, ale serwer jest daleko ({ms:.0} ms). Wybierz w grze bliższy region, jeśli się da."),
            format!("The connection is stable, but the server is far away ({ms:.0} ms). Pick a closer region in the game if you can."),
        ),
        _ => t(
            "Połączenie z serwerem gry jest stabilne: bez strat i bez dużych skoków.",
            "The connection to the game server is stable: no loss and no big spikes.",
        ),
    }
}

/// Note about Wi-Fi spikes on the way to the router.
pub fn wifi_note(router_series: &[(f64, Option<u32>)], wifi: bool) -> Option<String> {
    if !wifi {
        return None;
    }
    let b = bursts(&spikes(router_series));
    match period(&b) {
        Some(p) => Some(t(
            format!("Co ok. {p:.0} s ping do routera skacze. To typowe skanowanie sieci Wi-Fi w tle (Windows szuka innych sieci). Pomaga kabel; w Menedżerze urządzeń → karta Wi-Fi → Zaawansowane możesz ustawić „Roaming Aggressiveness” na najniższy. Nie otwieraj listy sieci Wi-Fi podczas gry."),
            format!("Every ~{p:.0} s the ping to the router spikes. That is typical of Wi-Fi background scanning (Windows looking for other networks). A cable helps; in Device Manager → Wi-Fi adapter → Advanced you can set \"Roaming Aggressiveness\" to lowest. Don't open the Wi-Fi list while gaming."),
        )),
        None if !b.is_empty() => Some(t(
            format!("Na Wi-Fi ping do routera skoczył {} raz(y) w ciągu {SECS} s. Kabel dałby stabilniejszy ping.", b.len()),
            format!("On Wi-Fi the ping to the router spiked {} time(s) in {SECS} s. A cable would give steadier ping.", b.len()),
        )),
        None => None,
    }
}

pub fn result(name: String, ip: Ipv4Addr, series: &[(f64, Option<u32>)]) -> TargetResult {
    let rtts: Vec<Option<u32>> = series.iter().map(|x| x.1).collect();
    summarize(name, ip.to_string(), &rtts)
}

/* ---------- Running it ---------- */

#[cfg(windows)]
pub fn run() -> Result<GameNet, String> {
    let (pid, exe, _) = crate::checks::game_priority::running_game().ok_or_else(|| {
        t(
            "Nie widzę uruchomionej gry. Wejdź do meczu (na serwer) i wtedy kliknij test.",
            "No running game found. Join a match (a server) and then click the test.",
        )
    })?;
    let mut notes = vec![];
    let server = match platform::find_server(pid) {
        Ok(s) => s,
        Err(e) => {
            notes.push(e);
            None
        }
    };
    if server.is_none() && notes.is_empty() {
        notes.push(t(
            "Nie widzę ruchu gry do serwera w internecie. Upewnij się, że jesteś w meczu, a nie w menu. Zmierzyłem router i dostawcę.",
            "I can't see the game's traffic to an internet server. Make sure you are in a match, not in the menu. Measured the router and provider instead.",
        ));
    }
    let router = crate::nettest::default_gateway();
    let target = server.map(|s| s.0).unwrap_or(Ipv4Addr::new(1, 1, 1, 1));
    let hops = platform::trace(target);
    let isp = hops.iter().copied().find(|h| is_public(*h) && *h != target);
    let server_answers = server.is_some() && hops.last() == Some(&target);
    // Many game servers ignore ping: then measure the last hop that answers.
    let far = if server.is_none() || server_answers { Some(target) } else { hops.last().copied().filter(|h| is_public(*h)) };

    let wifi = platform::on_wifi();
    let spawn = |ip: Ipv4Addr, ms: u64| std::thread::spawn(move || platform::ping_for(ip, ms, SECS));
    let r = router.map(|ip| (ip, spawn(ip, 200)));
    let i = isp.map(|ip| (ip, spawn(ip, 500)));
    let f = far.map(|ip| (ip, spawn(ip, 500)));
    let join = |x: Option<(Ipv4Addr, std::thread::JoinHandle<Series>)>| x.and_then(|(ip, h)| h.join().ok().map(|s| (ip, s)));
    let (r, i, f) = (join(r), join(i), join(f));

    let mut targets = vec![];
    let rr = r.as_ref().map(|(ip, s)| result(t("Twój router", "Your router"), *ip, s));
    let ir = i.as_ref().map(|(ip, s)| result(t("Dostawca internetu", "Internet provider"), *ip, s));
    let fr = f.as_ref().map(|(ip, s)| {
        let name = match (server.is_some(), server_answers) {
            (true, true) => t("Serwer gry", "Game server"),
            (true, false) => t("Ostatni węzeł przed serwerem gry", "Last hop before the game server"),
            _ => "Cloudflare 1.1.1.1".into(),
        };
        result(name, *ip, s)
    });
    let v = verdict(rr.as_ref(), ir.as_ref(), fr.as_ref(), wifi);
    if let Some(n) = r.as_ref().and_then(|(_, s)| wifi_note(s, wifi)) {
        notes.push(n);
    }
    if server.is_some() && !server_answers {
        notes.push(t(
            "Serwer gry nie odpowiada na ping (wiele serwerów tak ma), więc mierzę ostatni węzeł na trasie do niego.",
            "The game server ignores ping (many do), so I measure the last hop on the route to it.",
        ));
    }
    targets.extend(rr);
    targets.extend(ir);
    targets.extend(fr);
    Ok(GameNet {
        game: exe,
        server: server.map(|(ip, port, udp)| format!("{ip}:{port} ({})", if udp { "UDP" } else { "TCP" })),
        server_answers,
        targets,
        verdict: v,
        notes,
    })
}

#[cfg(not(windows))]
pub fn run() -> Result<GameNet, String> {
    Err(t("To działa tylko w Windows.", "This only works on Windows."))
}

#[cfg(windows)]
mod platform {
    use crate::i18n::t;
    use std::net::Ipv4Addr;

    /// Record ~6 s of network events with Windows' own tools (admin prompt) and
    /// pick the game's server from them. Files are deleted right after.
    pub fn find_server(pid: u32) -> Result<Option<(Ipv4Addr, u16, bool)>, String> {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        let dir = std::env::temp_dir();
        let stamp = crate::fixes::now();
        let etl = dir.join(format!("rigcheck-net-{stamp}.etl"));
        let xml = dir.join(format!("rigcheck-net-{stamp}.xml"));
        let script = dir.join(format!("rigcheck-net-{stamp}.cmd"));
        let body = format!(
            "@echo off\r\nlogman stop RigCheckNet -ets >nul 2>&1\r\nlogman start RigCheckNet -p {{7DD42A49-5329-4832-8DFD-43D979153A88}} 0x30 0xff -ets -o \"{etl}\" >nul\r\nping -n 7 127.0.0.1 >nul\r\nlogman stop RigCheckNet -ets >nul\r\ntracerpt \"{etl}\" -o \"{xml}\" -of XML -y >nul\r\n",
            etl = etl.display(),
            xml = xml.display()
        );
        std::fs::write(&script, body).map_err(|e| e.to_string())?;
        let handle = crate::shell::run_elevated("cmd.exe", &format!("/c \"\"{}\"\"", script.display()));
        let cleanup = || {
            for f in [&etl, &xml, &script] {
                let _ = std::fs::remove_file(f);
            }
        };
        let Some(h) = handle else {
            cleanup();
            return Err(t(
                "Bez zgody administratora nie zobaczę, z którym serwerem łączy się gra. Zmierzyłem router i dostawcę.",
                "Without administrator permission I can't see which server the game uses. Measured the router and provider instead.",
            ));
        };
        // SAFETY: valid process handle, closed right after.
        unsafe {
            WaitForSingleObject(h, 90_000);
            CloseHandle(h);
        }
        let text = std::fs::read(&xml).map(|b| decode(&b)).unwrap_or_default();
        cleanup();
        Ok(super::server_from_xml(&text, pid))
    }

    /// tracerpt writes UTF-16 with a BOM; fall back to UTF-8.
    fn decode(b: &[u8]) -> String {
        if b.len() >= 2 && b[0] == 0xFF && b[1] == 0xFE {
            let w: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            String::from_utf16_lossy(&w)
        } else {
            String::from_utf8_lossy(b).to_string()
        }
    }

    struct Icmp(windows_sys::Win32::Foundation::HANDLE);
    impl Drop for Icmp {
        fn drop(&mut self) {
            // SAFETY: handle came from IcmpCreateFile.
            unsafe { windows_sys::Win32::NetworkManagement::IpHelper::IcmpCloseHandle(self.0) };
        }
    }

    fn icmp() -> Option<Icmp> {
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        // SAFETY: plain Win32 call; closed in Drop.
        let h = unsafe { windows_sys::Win32::NetworkManagement::IpHelper::IcmpCreateFile() };
        (h != INVALID_HANDLE_VALUE).then_some(Icmp(h))
    }

    /// One echo request. Returns (round trip ms if the target answered, address that answered).
    fn echo(h: &Icmp, ip: Ipv4Addr, ttl: u8, timeout: u32) -> (Option<u32>, Option<Ipv4Addr>) {
        use windows_sys::Win32::NetworkManagement::IpHelper::{IcmpSendEcho, ICMP_ECHO_REPLY, IP_OPTION_INFORMATION};
        const IP_SUCCESS: u32 = 0;
        const IP_TTL_EXPIRED_TRANSIT: u32 = 11013;
        let payload = [0x52u8; 32];
        let opts = IP_OPTION_INFORMATION { Ttl: ttl, Tos: 0, Flags: 0, OptionsSize: 0, OptionsData: std::ptr::null_mut() };
        let mut buf = [0u8; std::mem::size_of::<ICMP_ECHO_REPLY>() + 32 + 8 + 16];
        // SAFETY: buffers are valid for the sizes passed; the handle is open.
        let n = unsafe {
            IcmpSendEcho(
                h.0,
                u32::from_ne_bytes(ip.octets()),
                payload.as_ptr().cast(),
                payload.len() as u16,
                &opts,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                timeout,
            )
        };
        if n == 0 {
            return (None, None);
        }
        // SAFETY: on success the buffer starts with an ICMP_ECHO_REPLY.
        let r: ICMP_ECHO_REPLY = unsafe { std::ptr::read_unaligned(buf.as_ptr().cast()) };
        let from = Ipv4Addr::from(r.Address.to_ne_bytes());
        match r.Status {
            IP_SUCCESS => (Some(r.RoundTripTime), Some(from)),
            IP_TTL_EXPIRED_TRANSIT => (None, Some(from)),
            _ => (None, None),
        }
    }

    /// Hops on the way to `ip` that answered, in order. Ends with `ip` if it answers.
    pub fn trace(ip: Ipv4Addr) -> Vec<Ipv4Addr> {
        let Some(h) = icmp() else { return vec![] };
        let mut hops = vec![];
        for ttl in 1..=20u8 {
            let (rtt, from) = echo(&h, ip, ttl, 700);
            if let Some(f) = from {
                hops.push(f);
            }
            if rtt.is_some() && from == Some(ip) {
                break;
            }
        }
        hops
    }

    /// Ping every `every_ms` for `secs`: (seconds since start, round trip).
    pub fn ping_for(ip: Ipv4Addr, every_ms: u64, secs: u64) -> Vec<(f64, Option<u32>)> {
        let Some(h) = icmp() else { return vec![] };
        let start = std::time::Instant::now();
        let mut out = vec![];
        while start.elapsed().as_secs() < secs {
            let began = std::time::Instant::now();
            let (rtt, _) = echo(&h, ip, 128, 1000);
            out.push((began.duration_since(start).as_secs_f64(), rtt));
            std::thread::sleep(std::time::Duration::from_millis(every_ms).saturating_sub(began.elapsed()));
        }
        out
    }

    /// Is the active connection Wi-Fi (and not a cable)?
    pub fn on_wifi() -> bool {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct A {
            ndis_physical_medium: Option<u32>,
        }
        let Ok(con) = wmi::WMIConnection::with_namespace_path(r"ROOT\StandardCimv2") else { return false };
        let a: Vec<A> = con
            .raw_query("SELECT NdisPhysicalMedium FROM MSFT_NetAdapter WHERE MediaConnectState = 1 AND HardwareInterface = TRUE")
            .unwrap_or_default();
        !a.iter().any(|x| x.ndis_physical_medium == Some(14)) && a.iter().any(|x| x.ndis_physical_medium == Some(9))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_game_server_in_trace() {
        let ev = |id: u32, pid: u32, addr: &str, port: u16| {
            format!("<Event xmlns=\"x\"><System><EventID>{id}</EventID></System><EventData><Data Name=\"PID\">{pid}</Data><Data Name=\"size\">60</Data><Data Name=\"daddr\">{addr}</Data><Data Name=\"saddr\">192.168.1.5</Data><Data Name=\"dport\">{port}</Data></EventData></Event>")
        };
        let mut xml = String::from("<Events>");
        for _ in 0..5 {
            xml += &ev(42, 77, "155.133.248.1", 27015);
        }
        for _ in 0..9 {
            xml += &ev(10, 77, "104.16.1.1", 443); // web traffic of the game
            xml += &ev(42, 99, "8.8.8.8", 53); // another process
            xml += &ev(42, 77, "192.168.1.1", 3074); // LAN
        }
        xml += "</Events>";
        assert_eq!(server_from_xml(&xml, 77), Some((Ipv4Addr::new(155, 133, 248, 1), 27015, true)));
        assert_eq!(server_from_xml(&xml, 1), None);
        assert_eq!(parse_ip("16777343"), Some(Ipv4Addr::new(127, 0, 0, 1)));
        assert!(!is_public(Ipv4Addr::new(100, 70, 1, 1)));
    }

    #[test]
    fn wifi_spikes_and_verdict() {
        crate::i18n::set_language("en");
        // 60 s at 5 pings/s, 3 ms, with spikes at 10 s, 30 s and 50 s.
        let series: Vec<(f64, Option<u32>)> = (0..300)
            .map(|i| {
                let s = i as f64 * 0.2;
                let spike = [10.0, 30.0, 50.0].iter().any(|x| (s - x).abs() < 0.3);
                (s, Some(if spike { 120 } else { 3 }))
            })
            .collect();
        let b = bursts(&spikes(&series));
        assert_eq!(b.len(), 3);
        assert!((period(&b).unwrap() - 20.0).abs() < 1.0);
        assert!(wifi_note(&series, true).unwrap().contains("~20 s"));
        assert!(wifi_note(&series, false).is_none());
        let r = result("router".into(), Ipv4Addr::new(192, 168, 1, 1), &series);
        assert!(verdict(Some(&r), None, None, true).starts_with("Wi-Fi"));
        let calm: Vec<(f64, Option<u32>)> = (0..100).map(|i| (i as f64, Some(20))).collect();
        let c = result("x".into(), Ipv4Addr::new(1, 1, 1, 1), &calm);
        assert!(verdict(Some(&c), Some(&c), Some(&c), false).contains("stable"));
    }
}
