//! Bottleneck detector and parts advice.
//!
//! Two sources, in this order:
//! 1. the user's own measurements (`upgrade::latest_per_game`): when three or
//!    more games agree on what limits this PC, that is the answer;
//! 2. an estimate from published tests (`parts.rs`): how many frames the
//!    processor can prepare against how many the card can draw, for a chosen
//!    resolution and kind of games. The estimate is always called one.
//!
//! The rules for advice are strict on purpose: a part is suggested only if it
//! fits this PC, the other part can keep up with it and the gain is one you
//! would notice. "Keep what you have" is a normal answer. What Bolid can't see
//! (power supply, space in the case, BIOS version on the shelf) is always
//! listed as something to check before buying.
//!
//! `assess` is pure and tested on many PCs; `platform` only reads this one.

use crate::gameperf::Measurement;
use crate::i18n::t;
use crate::parts::{self, BuyGpu, Cpu, Gpu, BUY_CPUS, BUY_GPUS, COMBOS};
use serde::Serialize;

/* ---------- Model (pure) ---------- */

/// Average FPS of an RTX 5090 at 1080p, 1440p and 4K in the test behind `parts::GPUS`.
const TOP_FPS: [f64; 3] = [203.8, 167.3, 110.8];
/// How much faster cards run at low/medium settings than at high/ultra ones,
/// relative to the processor's limit. Fitted to TechSpot's CPU/GPU scaling
/// tests (reviews 3017 and 3193); see the test `agrees_with_published_tests`.
const FAST: f64 = 1.1;
const LOOKS: f64 = 0.9;
/// The weaker part must fall this far behind before Bolid calls it a bottleneck.
const LIMIT: f64 = 0.85;
/// Less than this isn't worth paying for.
const GPU_GAIN: f64 = 0.30;
/// GeForce drivers lean on the processor, so few GeForce cards pass `LIMIT` next
/// to an older one. They may fall this low, and the text then says so. A Radeon
/// may too, but only when it would otherwise be missing next to a GeForce.
const GEFORCE_LIMIT: f64 = 0.75;
/// Intel's LGA1700 on a DDR4 board: Tom's Hardware puts the i7-14700K there level
/// with the Ryzen 7 5800X3D, against 76.4 with DDR5.
const INTEL_DDR4: f64 = 0.94;
const CPU_GAIN: f64 = 0.15;

/// Frames the card can draw, in units of processor score.
fn gpu_cap(g: &Gpu, res: usize, fast: bool) -> f64 {
    g.speed[res] * TOP_FPS[res] / TOP_FPS[0] * if fast { FAST } else { LOOKS }
}

fn geforce(g: &Gpu) -> bool {
    g.name.starts_with("GeForce")
}

/// Frames the processor can prepare. GeForce drivers need more of it, which
/// shows on slower chips (TechSpot 3193: on a Ryzen 5 5500 the RX 9060 XT beats
/// the RTX 5070 by 12%).
fn cpu_cap(c: f64, g: &Gpu) -> f64 {
    if !geforce(g) {
        return c;
    }
    let cost = ((90.0 - c) / (90.0 - 42.0)).clamp(0.0, 1.0) * 0.11;
    c * (1.0 - cost)
}

/// Expected speed of the pair: the lower of the two limits, rounded off a
/// little because not every scene of a game has the same limit.
fn speed(c: f64, g: &Gpu, res: usize, fast: bool) -> f64 {
    let (a, b) = (cpu_cap(c, g), gpu_cap(g, res, fast));
    (a.powi(-4) + b.powi(-4)).powf(-0.25)
}

/// Processor limit against card limit: 1 = even, below = the processor is short.
fn ratio(c: f64, g: &Gpu, res: usize, fast: bool) -> f64 {
    cpu_cap(c, g) / gpu_cap(g, res, fast)
}

/* ---------- This PC ---------- */

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Kind {
    #[default]
    Desktop,
    Laptop,
    /// All-in-one or mini PC: parts can't be swapped like in a tower.
    Compact,
}

#[derive(Debug, Clone, Default)]
pub struct Pc {
    pub cpu: String,
    pub gpus: Vec<String>,
    pub vram_gb: Option<f64>,
    /// 0 = could not be read.
    pub ram_gb: u32,
    /// 3, 4, 5 or 0 = unknown.
    pub ddr: u32,
    pub sticks: u32,
    pub slots: u32,
    pub soldered: bool,
    /// Memory at default speed (XMP/EXPO off).
    pub slow_ram: bool,
    pub board: String,
    pub kind: Kind,
    /// Main screen: width, height, refresh rate.
    pub screen: Option<(u32, u32, u32)>,
}

#[derive(Debug, Clone, Default)]
pub struct Options {
    /// 0 = 1080p, 1 = 1440p, 2 = 4K; None = this PC's screen.
    pub res: Option<usize>,
    /// Shooters and e-sports at low settings, not good-looking games.
    pub fast: bool,
    /// Another part to try instead of the one in this PC (names from `parts`).
    pub cpu: Option<String>,
    pub gpu: Option<String>,
}

/* ---------- Result ---------- */

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Part {
    pub name: String,
    /// Known to the table, so it can be compared.
    pub known: bool,
    /// Length of the bar, 0-100. None when there is nothing to compare.
    pub pct: Option<u32>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Suggestion {
    /// "free", "ram", "gpu", "cpu", "platform", "set".
    pub kind: &'static str,
    pub title: String,
    pub text: String,
    /// Expected gain in percent, from - to. None = can't be said honestly.
    pub gain: Option<(u32, u32)>,
    /// What to check before buying.
    pub check: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ComboRow {
    pub goal: String,
    pub cpu: &'static str,
    pub gpu: &'static str,
    pub psu: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub cpu: Part,
    pub gpu: Part,
    pub res: usize,
    pub fast: bool,
    /// "cpu", "gpu", "even", "cap", "unknown".
    pub limit: &'static str,
    /// "measured" or "estimate".
    pub source: &'static str,
    pub title: String,
    pub text: String,
    pub suggestions: Vec<Suggestion>,
    pub combos: Vec<ComboRow>,
    /// About prices and new models; the age of the data when it is old.
    pub note: String,
    /// "12.2026"
    pub data: String,
    pub what_if: bool,
}

/// Names for the "try another part" lists.
#[derive(Debug, Serialize)]
pub struct Catalog {
    pub cpus: Vec<&'static str>,
    pub gpus: Vec<&'static str>,
}

pub fn catalog() -> Catalog {
    Catalog { cpus: parts::CPUS.iter().map(|c| c.name).collect(), gpus: parts::GPUS.iter().map(|g| g.name).collect() }
}

/// Resolution group by pixel count, so ultrawides land where they load the card.
fn res_group(w: u32, h: u32) -> usize {
    match w as u64 * h as u64 {
        0..=3_000_000 => 0,
        3_000_001..=5_600_000 => 1,
        _ => 2,
    }
}

fn res_name(r: usize) -> &'static str {
    ["1080p", "1440p", "4K"][r.min(2)]
}

/// A rounded range below the calculated gain: tests are averages and this PC
/// is not the test bench, so the middle of the range stays on the careful side.
fn gain_range(gain: f64) -> Option<(u32, u32)> {
    let round = |v: f64| ((v * 20.0).round() * 5.0) as u32;
    let (lo, hi) = (round(gain * 0.7), round(gain * 1.05));
    (gain > 0.0 && lo > 0).then_some((lo, hi.max(lo + 5)))
}

/* ---------- What fits this PC ---------- */

/// The chipset in a board name: "B450 TOMAHAWK MAX (MS-7C02)" -> "B450".
fn chipset(board: &str) -> String {
    let b = board.to_uppercase();
    const KNOWN: &[&str] = &["A320", "B350", "X370", "B450", "X470", "A520", "B550", "X570", "A620", "H610", "H310", "B360", "B365", "H370", "Z370", "Z390", "H410", "B460", "H470", "Z490", "H510", "B560"];
    KNOWN.iter().find(|c| b.contains(*c)).map(|c| c.to_string()).unwrap_or_default()
}

/// Boards or processors that only do PCIe 3.0. Cards with 8 GB on 8 lanes (all
/// GeForce RTX 5060 / 5060 Ti) lose the most there once their memory is full.
fn pcie3(cpu: &Cpu, chipset: &str) -> bool {
    match cpu.socket {
        "LGA1150" | "LGA1151" => true,
        "LGA1200" => !cpu.name.contains("-11"),
        "AM4" => {
            let old = ["1", "2", "4"].iter().any(|g| cpu.name.rsplit(' ').next().is_some_and(|m| m.starts_with(g)));
            old || cpu.name.ends_with('G') || cpu.name.ends_with("GT") || matches!(cpu.name, "Ryzen 5 5500" | "Ryzen 7 5700")
                || matches!(chipset, "A320" | "B350" | "X370" | "B450" | "X470" | "A520")
        }
        _ => false,
    }
}

fn vendor_built(board: &str) -> bool {
    let b = board.to_uppercase();
    ["DELL", "HP ", "HEWLETT", "LENOVO", "ACER", "FUJITSU", "MEDION"].iter().any(|v| b.starts_with(v))
}

fn hungry(cpu: &str) -> bool {
    ["Core i7", "Core i9", "Ultra 7", "Ultra 9", "Ryzen 9"].iter().any(|k| cpu.contains(k))
}

fn psu_for(gpu: &BuyGpu, cpu: &str) -> u32 {
    gpu.psu + if hungry(cpu) { 100 } else { 0 }
}

fn gpu_checks(b: &BuyGpu, g: &Gpu, cpu: &str, board: &str) -> Vec<String> {
    let w = psu_for(b, cpu);
    let mut v = vec![
        t(
            format!("Zasilacz: co najmniej {w} W dobrej marki i wolne wtyczki 8-pin PCIe. Moc jest na naklejce zasilacza, Bolid jej nie widzi."),
            format!("Power supply: at least {w} W from a good brand, with free 8-pin PCIe plugs. The wattage is on its label, Bolid can't see it."),
        ),
        t(
            "Miejsce w obudowie: porównaj długość karty z danymi obudowy.",
            "Space in the case: compare the card's length with the case's specs.",
        ),
    ];
    if g.vram <= 8 {
        v.push(t(
            "8 GB pamięci to dziś minimum. W części nowych gier trzeba będzie obniżyć tekstury.",
            "8 GB of memory is today's minimum. Some new games will need lower textures.",
        ));
    }
    if vendor_built(board) {
        v.push(oem_note());
    }
    v
}

fn oem_note() -> String {
    t(
        "To gotowy komputer dużej marki. Takie bywają zbudowane z nietypowym zasilaczem, małą obudową i zamkniętym BIOS-em, więc sprawdź dokładny model.",
        "This is a big-brand prebuilt. Those can have an unusual power supply, a small case and a locked BIOS, so check the exact model.",
    )
}

fn new_board_note() -> String {
    t(
        "Nowa płyta oznacza rozebranie komputera. Windows może poprosić o ponowną aktywację, więc najpierw połącz licencję z kontem Microsoft i zrób kopię plików.",
        "A new board means taking the PC apart. Windows may ask to be activated again, so link the licence to your Microsoft account and back up your files first.",
    )
}

fn intel_microcode_note() -> String {
    t(
        "Ta seria Intela miała problem ze stabilnością. BIOS musi mieć mikrokod 0x12B lub nowszy, zanim włożysz procesor.",
        "This Intel series had a stability problem. The BIOS must include microcode 0x12B or newer before you fit the processor.",
    )
}

fn intel_ddr4_board() -> String {
    t(
        "Intel z płytą B760 w wersji DDR4 (sprawdź to w nazwie płyty). Zostaje Twoja pamięć. Na tę podstawkę nie zapowiedziano nowej generacji.",
        "Intel with a B760 board in its DDR4 version (check the board's name). Your memory stays. No new generation has been announced for this socket.",
    )
}

fn intel_new_board(ddr: u32) -> String {
    let ram = if ddr == 5 { t("Twoja pamięć DDR5 zostaje.", "Your DDR5 memory stays.") } else { t("Potrzebna też nowa pamięć DDR5 (2×16 GB).", "It also needs new DDR5 memory (2×16 GB).") };
    t(
        format!("Intel z płytą B860. {ram} Następna generacja Intela będzie miała już inną podstawkę."),
        format!("Intel with a B860 board. {ram} Intel's next generation will use a different socket."),
    )
}

fn cpu_checks(new: &Cpu, chipset: &str, board: &str) -> Vec<String> {
    let mut v = vec![t(
        "Lista procesorów na stronie producenta płyty: znajdź swój model płyty i zaktualizuj BIOS przed wymianą, na starym procesorze.",
        "The processor list on the board maker's site: find your exact board and update the BIOS before the swap, with the old processor still in.",
    )];
    if matches!(chipset, "A320" | "B350" | "X370") {
        v.push(t(
            "Twoja płyta jest z pierwszej serii AM4. Ryzen 5000 działa na niej tylko, jeśli producent wydał nowszy BIOS (AGESA 1.2.0.7).",
            "Your board is from the first AM4 series. Ryzen 5000 works on it only if the maker released a newer BIOS (AGESA 1.2.0.7).",
        ));
    }
    if matches!(chipset, "A320" | "A520" | "A620" | "H610") && (new.name.contains("i7") || new.name.contains("i5-14600K") || new.name.contains("X3D")) {
        v.push(t(
            "To podstawowa płyta. Sprawdź, czy jej zasilanie procesora wystarczy dla tego modelu.",
            "This is a basic board. Check that its processor power stage is enough for this model.",
        ));
    }
    if crate::cpuinfo::intel_vmin_affected(&new.name.replace("Core ", "Core(TM) ")) {
        v.push(intel_microcode_note());
    }
    v.push(t("Chłodzenie: sprawdź, czy obecne pasuje i ma zapas mocy.", "Cooler: check that the current one fits and can handle it."));
    if vendor_built(board) {
        v.push(oem_note());
    }
    v
}

/* ---------- Choosing parts ---------- */

struct Situation<'a> {
    cpu: &'a Cpu,
    gpu: &'a Gpu,
    res: usize,
    fast: bool,
    chipset: String,
    board: &'a str,
}

impl Situation<'_> {
    fn now(&self) -> f64 {
        speed(self.cpu.score, self.gpu, self.res, self.fast)
    }

    /// Cards that fit next to processor `c`, with their expected gain over today.
    fn cards(&self, c: &Cpu) -> Vec<(&'static BuyGpu, &'static Gpu, f64)> {
        let strict = self.cards_within(c, LIMIT);
        // Next to a GeForce that the processor holds back a little, a Radeon may be held back as much.
        if strict.iter().any(|x| geforce(x.1)) && !strict.iter().any(|x| !geforce(x.1)) {
            return self.cards_within(c, GEFORCE_LIMIT);
        }
        strict
    }

    fn cards_within(&self, c: &Cpu, radeon_limit: f64) -> Vec<(&'static BuyGpu, &'static Gpu, f64)> {
        let need = [8, 12, 16][self.res];
        BUY_GPUS
            .iter()
            .filter_map(|b| Some((b, parts::gpu(b.name)?)))
            .filter(|(_, g)| g.vram >= need && g.vram >= self.gpu.vram)
            // Never from one 8 GB card to another.
            .filter(|(_, g)| g.vram > 8 || self.gpu.vram < 8)
            .filter(|(_, g)| !(g.vram <= 8 && geforce(g) && pcie3(c, &self.chipset)))
            .filter(|(_, g)| ratio(c.score, g, self.res, self.fast) >= if geforce(g) { GEFORCE_LIMIT } else { radeon_limit })
            .map(|(b, g)| (b, g, speed(c.score, g, self.res, self.fast) / self.now() - 1.0))
            .filter(|(_, _, gain)| *gain >= GPU_GAIN)
            .collect()
    }

    /// Processors for `socket` worth having, cheapest sensible one first and
    /// the strongest after it if it adds something.
    fn chips(&self, socket: &str, factor: f64, measured: bool) -> Vec<(&'static Cpu, f64)> {
        let mut all: Vec<(&'static Cpu, f64, f64)> = BUY_CPUS
            .iter()
            .filter_map(|(n, price)| Some((parts::cpu(n)?, *price)))
            .filter(|(c, _)| c.socket == socket && c.score * factor >= self.cpu.score * 1.15)
            .map(|(c, price)| (c, price, speed(c.score * factor, self.gpu, self.res, self.fast) / self.now() - 1.0))
            .filter(|(_, _, gain)| measured || *gain >= CPU_GAIN)
            .collect();
        all.sort_by(|a, b| a.1.total_cmp(&b.1));
        let Some(best) = all.iter().map(|x| x.2).reduce(f64::max) else { return vec![] };
        // When the user's own games prove the limit but the estimate doesn't see it, go by processor speed.
        let value = |x: &(&'static Cpu, f64, f64)| if measured && best < CPU_GAIN { x.0.score / 100.0 } else { 1.0 + x.2 };
        let top = all.iter().map(value).fold(0.0, f64::max);
        let first = all.iter().position(|x| value(x) >= top * 0.92).unwrap_or(0);
        let mut out = vec![(all[first].0, all[first].2)];
        // A cheaper step that already gives most of it comes first.
        if let Some(low) = all[..first].iter().rfind(|x| value(x) >= top * 0.75 && x.1 <= all[first].1 * 0.6) {
            out.insert(0, (low.0, low.2));
        }
        out
    }

    /// Why a brand has no card on the list: too much for the processor, or no clear step up.
    fn brand_missing(&self, nvidia: bool) -> String {
        let fits = |g: &Gpu| g.vram >= [9, 12, 16][self.res].max(self.gpu.vram);
        let held_back = BUY_GPUS
            .iter()
            .filter_map(|b| parts::gpu(b.name))
            .any(|g| geforce(g) == nvidia && fits(g) && speed(self.cpu.score, g, self.res, self.fast) / self.now() - 1.0 >= GPU_GAIN);
        let brand = if nvidia { "NVIDIA" } else { "AMD" };
        if held_back {
            t(
                format!("Marki {brand} tu nie ma, bo kartę dającą wyraźny zysk za mocno ograniczałby Twój procesor."),
                format!("There is no {brand} card here: your processor would hold back too much of any that gives a clear gain."),
            )
        } else {
            t(
                format!("Marki {brand} tu nie ma, bo żadna jej opłacalna karta nie da Ci wyraźnego zysku."),
                format!("There is no {brand} card here: none that is worth its price gives you a clear gain."),
            )
        }
    }

    fn gpu_suggestions(&self) -> Vec<Suggestion> {
        let cards = self.cards(self.cpu);
        let perf = |g: &Gpu| speed(self.cpu.score, g, self.res, self.fast);
        let value = |x: &&(&BuyGpu, &Gpu, f64)| perf(x.1) / x.0.price;
        let best = |f: &dyn Fn(&Gpu) -> bool| cards.iter().filter(|x| f(x.1)).max_by(|a, b| value(a).total_cmp(&value(b)));
        // The best card of each brand with room in memory, the better value first.
        let mut picks: Vec<&(&BuyGpu, &Gpu, f64)> =
            [best(&|g| g.vram > 8 && !geforce(g)), best(&|g| g.vram > 8 && geforce(g))].into_iter().flatten().collect();
        picks.sort_by(|a, b| value(b).total_cmp(&value(a)));
        let brands = picks.len();
        // One clearly stronger than both.
        let top = picks.iter().map(|x| perf(x.1)).fold(0.0, f64::max);
        if brands > 0 {
            picks.extend(best(&|g| g.vram > 8 && perf(g) >= top * 1.15));
        }
        // A cheaper 8 GB card goes last and says why.
        let cheapest = picks.iter().map(|x| x.0.price).reduce(f64::min).unwrap_or(f64::MAX);
        picks.extend(cards.iter().filter(|x| x.1.vram <= 8 && x.0.price < cheapest * 0.9).max_by(|a, b| value(a).total_cmp(&value(b))));
        let one_brand = picks.iter().all(|x| geforce(x.1)) || picks.iter().all(|x| !geforce(x.1));
        picks
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let (b, g, gain) = **x;
                let mut text = if g.vram <= 8 {
                    t("Najtańsza karta, która ma tu sens.", "The cheapest card that makes sense here.")
                } else if i == 0 {
                    t("Najlepszy stosunek wydajności do ceny dla Twojego procesora i ekranu.", "Best performance for the money with your processor and screen.")
                } else if i < brands && geforce(g) {
                    t("Najlepszy wybór od NVIDII: masz DLSS i zwykle szybszy ray tracing.", "The best pick from NVIDIA: you get DLSS and usually faster ray tracing.")
                } else if i < brands {
                    t("Najlepszy wybór od AMD.", "The best pick from AMD.")
                } else {
                    t("Mocniejszy krok.", "A stronger step.")
                };
                // Against the best value on the list, not against a price that will change.
                if i > 0 && value(x) < value(&picks[0]) * 0.85 {
                    text.push(' ');
                    text.push_str(&t("Płacisz za nią wyraźnie więcej za tę samą liczbę klatek.", "You pay clearly more for the same number of frames."));
                }
                if ratio(self.cpu.score, g, self.res, self.fast) < LIMIT {
                    text.push(' ');
                    text.push_str(&t("Twój procesor nie wykorzysta jej w pełni.", "Your processor won't use all of it."));
                }
                if i == 0 && one_brand {
                    text.push(' ');
                    text.push_str(&self.brand_missing(!geforce(g)));
                }
                Suggestion {
                    kind: "gpu",
                    title: g.name.to_string(),
                    text,
                    gain: gain_range(gain),
                    check: gpu_checks(b, g, self.cpu.name, self.board),
                }
            })
            .collect()
    }

    fn cpu_suggestions(&self, ddr: u32, measured: bool) -> Vec<Suggestion> {
        let same = self.chips(self.cpu.socket, 1.0, measured);
        if !same.is_empty() {
            let several = same.len() > 1;
            return same
                .into_iter()
                .enumerate()
                .map(|(i, (c, gain))| Suggestion {
                    kind: "cpu",
                    title: c.name.to_string(),
                    text: {
                        let role = match (several, i) {
                            (false, _) => String::new(),
                            (_, 0) => t("Tańszy krok. ", "The cheaper step. "),
                            _ => t("Mocniejszy krok. ", "The stronger step. "),
                        };
                        // Say why the other maker is not on the list.
                        let other = if i > 0 {
                            String::new()
                        } else if c.socket.starts_with("AM") {
                            t(" Procesor Intela wymagałby nowej płyty.", " An Intel processor would need a new board.")
                        } else {
                            t(" Procesor AMD wymagałby nowej płyty.", " An AMD processor would need a new board.")
                        };
                        t(
                            format!("{role}Pasuje do Twojej podstawki {}: zostaje płyta i pamięć, wymieniasz tylko procesor.{other}", c.socket),
                            format!("{role}Fits your {} socket: the board and memory stay, only the processor changes.{other}", c.socket),
                        )
                    },
                    gain: gain_range(gain),
                    check: cpu_checks(c, &self.chipset, self.board),
                })
                .collect();
        }
        // A new board is a big expense: only from a clearly dated processor.
        if self.cpu.score >= 62.0 {
            return vec![];
        }
        let mut out = vec![];
        let mut swap = |c: &'static Cpu, gain: f64, text: String| {
            let mut check = vec![new_board_note()];
            if c.socket == "LGA1700" {
                check.push(intel_microcode_note());
            }
            check.push(t("Chłodzenie: sprawdź, czy ma mocowanie do nowej podstawki.", "Cooler: check that it has a mount for the new socket."));
            if vendor_built(self.board) {
                check.push(oem_note());
            }
            out.push(Suggestion { kind: "platform", title: c.name.to_string(), text, gain: gain_range(gain), check });
        };
        if ddr == 4 && self.cpu.socket != "AM4" {
            if let Some((c, gain)) = self.chips("AM4", 1.0, measured).pop() {
                swap(
                    c,
                    gain,
                    t(
                        "Z płytą B550. Zostaje Twoja pamięć DDR4, a przy obecnych cenach DDR5 to najtańsza droga. Podstawka AM4 nie dostanie już szybszych procesorów.",
                        "With a B550 board. Your DDR4 memory stays, and at today's DDR5 prices that is the cheapest way. The AM4 socket won't get faster processors any more.",
                    ),
                );
            }
        }
        if ddr == 4 && self.cpu.socket != "LGA1700" {
            if let Some((c, gain)) = self.chips("LGA1700", INTEL_DDR4, measured).pop() {
                swap(c, gain, intel_ddr4_board());
            }
        }
        if let Some((c, gain)) = self.chips("AM5", 1.0, measured).pop() {
            let ram = if ddr == 5 {
                t("Twoja pamięć DDR5 zostaje.", "Your DDR5 memory stays.")
            } else {
                t("Potrzebna też nowa pamięć DDR5 (2×16 GB).", "It also needs new DDR5 memory (2×16 GB).")
            };
            swap(
                c,
                gain,
                t(
                    format!("Z płytą B650 lub B850. {ram} Droższa droga, ale na tę podstawkę wyjdą jeszcze nowe procesory."),
                    format!("With a B650 or B850 board. {ram} The dearer way, but this socket will still get new processors."),
                ),
            );
        }
        // With DDR4 in hand the LGA1700 way above is the cheaper Intel one.
        if ddr != 4 {
            if let Some((c, gain)) = self.chips("LGA1851", 1.0, measured).pop() {
                swap(c, gain, intel_new_board(ddr));
            }
        }
        out
    }

    /// Processor and card together, when either one alone would be held back by the other.
    /// One with a Radeon and one with a GeForce; on a new board also AMD and Intel.
    fn set_suggestions(&self, ddr: u32) -> Vec<Suggestion> {
        let on = |socket: &str, factor: f64| -> Vec<(&'static Cpu, f64)> {
            BUY_CPUS
                .iter()
                .filter_map(|(n, p)| Some((parts::cpu(n)?, *p)))
                .filter(|(c, _)| c.socket == socket && c.score * factor >= self.cpu.score * 1.15)
                .collect()
        };
        let own = on(self.cpu.socket, 1.0);
        let new_board = own.is_empty();
        // Same rule as in `cpu_suggestions`: a new board only from a clearly dated processor.
        if new_board && self.cpu.score >= 62.0 {
            return vec![];
        }
        let (amd, intel) = match (new_board, ddr) {
            (false, _) => (own.clone(), own),
            (_, 4) => (on("AM4", 1.0), on("LGA1700", INTEL_DDR4)),
            _ => (on("AM5", 1.0), on("LGA1851", 1.0)),
        };
        let both = [(amd, false), (intel, true)];
        let find = |least: f64| -> Vec<Suggestion> {
            both.iter().filter_map(|(chips, nvidia)| self.best_set(chips, *nvidia, new_board, ddr, least)).collect()
        };
        let mut sets = find(0.4);
        if sets.len() == 1 {
            // One set is worth it: show the other brand too, even if it gains a little less.
            let wide = find(GPU_GAIN);
            if wide.len() == 2 {
                return wide;
            }
            let radeon = sets[0].title.contains("Radeon");
            let brand = if radeon { "NVIDIA" } else { "AMD" };
            sets[0].text.push_str(&t(
                format!(" Zestawu z kartą {brand} tu nie ma, bo żaden nie da Ci wyraźnego zysku."),
                format!(" There is no set with an {brand} card here: none gives you a clear gain."),
            ));
        }
        sets
    }

    fn best_set(&self, chips: &[(&'static Cpu, f64)], nvidia: bool, new_board: bool, ddr: u32, least: f64) -> Option<Suggestion> {
        let mut best: Option<(f64, &Cpu, &BuyGpu, &Gpu, f64)> = None;
        for (c, cp) in chips {
            for (b, g, gain) in self.cards(c) {
                let v = (1.0 + gain) / (cp + b.price);
                if g.vram > 8 && geforce(g) == nvidia && gain >= least && ratio(c.score, g, self.res, self.fast) >= LIMIT && best.is_none_or(|x| v > x.0) {
                    best = Some((v, c, b, g, gain));
                }
            }
        }
        let (_, c, b, g, gain) = best?;
        let mut check = gpu_checks(b, g, c.name, "");
        let why = t(
            "Sama szybsza karta marnowałaby się przy obecnym procesorze, dlatego ma sens dopiero para.",
            "A faster card alone would be wasted on the current processor, so only the pair makes sense.",
        );
        let how = if new_board {
            check.push(new_board_note());
            if c.socket == "LGA1700" {
                check.push(intel_microcode_note());
            }
            match c.socket {
                "AM4" => t("Do tego płyta B550. Twoja pamięć DDR4 zostaje.", "Plus a B550 board. Your DDR4 memory stays."),
                "LGA1700" => intel_ddr4_board(),
                "LGA1851" => intel_new_board(ddr),
                _ if ddr == 5 => t("Do tego płyta B650 lub B850. Twoja pamięć DDR5 zostaje.", "Plus a B650 or B850 board. Your DDR5 memory stays."),
                _ => t("Do tego płyta B650 lub B850 i pamięć DDR5 (2×16 GB), czyli w praktyce nowy komputer.", "Plus a B650 or B850 board and DDR5 memory (2×16 GB), so in practice a new PC."),
            }
        } else {
            check.extend(cpu_checks(c, &self.chipset, self.board));
            t(
                format!("Procesor pasuje do Twojej podstawki {}. Możesz kupić najpierw jedno, potem drugie.", c.socket),
                format!("The processor fits your {} socket. You can buy one first and the other later.", c.socket),
            )
        };
        Some(Suggestion {
            kind: "set",
            title: format!("{} + {}", c.name, g.name),
            text: format!("{why} {how}"),
            gain: gain_range(gain),
            check,
        })
    }
}

fn ram_suggestions(pc: &Pc, vram: Option<u32>) -> Vec<Suggestion> {
    let mut out = vec![];
    if pc.soldered || pc.ram_gb == 0 {
        return out;
    }
    let s = |kind, title: String, text: String, check: Vec<String>| Suggestion { kind, title, text, gain: None, check };
    let kind = if pc.ddr > 0 { format!("DDR{}", pc.ddr) } else { "RAM".into() };
    let fit = || {
        vec![t(
            format!("Musi być {kind}. Najpewniej działa para z jednego opakowania; dokładanie innego modelu czasem powoduje błędy."),
            format!("It must be {kind}. A pair from one box is safest; mixing in another model sometimes causes errors."),
        )]
    };
    if pc.slow_ram && pc.kind == Kind::Desktop {
        out.push(s(
            "free",
            t("Za darmo: włącz XMP lub EXPO", "Free: turn on XMP or EXPO"),
            t(
                "Pamięć działa z domyślną prędkością. Włączenie profilu w BIOS przyspiesza procesor w grach i nic nie kosztuje. Zrób to przed zakupami.",
                "Memory runs at its default speed. Turning on the profile in the BIOS speeds up the processor in games and costs nothing. Do it before buying anything.",
            ),
            vec![],
        ));
    }
    if pc.ram_gb < 15 {
        out.push(s(
            "ram",
            t(format!("Pamięć: z {} do 16 GB", pc.ram_gb), format!("Memory: from {} to 16 GB", pc.ram_gb)),
            t(
                "Nowe gry potrzebują 16 GB, a przy mniejszej ilości mocno się przycinają (test TechSpot, 2026). To pierwsza rzecz do wymiany.",
                "New games need 16 GB, and with less they stutter badly (TechSpot test, 2026). This is the first thing to change.",
            ),
            fit(),
        ));
    } else if pc.sticks == 1 && pc.slots != 1 {
        out.push(s(
            "ram",
            t("Druga kość pamięci", "A second memory stick"),
            t(
                "Pamięć pracuje na jednym kanale. W teście TechSpot (Ryzen 7 9700X, 2025) dwie kości dały średnio około 12% klatek więcej w 1080p. Procesory X3D tracą na jednej kości mniej.",
                "Memory runs in a single channel. In TechSpot's test (Ryzen 7 9700X, 2025) two sticks gave about 12% more frames on average at 1080p. X3D processors lose less with one stick.",
            ),
            fit(),
        ));
    } else if pc.ram_gb < 24 && vram.is_some_and(|v| v <= 8 && v > 0) {
        out.push(s(
            "ram",
            t("Pamięć 32 GB, ale bez pośpiechu", "32 GB of memory, but no hurry"),
            t(
                "Przy karcie z 8 GB część danych gry trafia do zwykłej pamięci. W części gier 32 GB wyraźnie zmniejsza przycięcia. Pamięć jest teraz droga, więc kup ją tylko, jeśli widzisz przycięcia.",
                "With an 8 GB card some game data goes to normal memory. In some games 32 GB clearly reduces stutter. Memory is expensive now, so buy it only if you see stutter.",
            ),
            fit(),
        ));
    }
    out
}

/* ---------- The verdict ---------- */

/// What the user's own measurements say, once three games are measured.
fn measured(history: &[Measurement]) -> Option<(&'static str, usize, usize)> {
    let games = crate::upgrade::latest_per_game(history);
    let n = games.len();
    if n < crate::upgrade::GAMES_NEEDED {
        return None;
    }
    ["gpu", "cpu", "cap"].into_iter().find_map(|b| {
        let k = games.iter().filter(|m| m.bound.as_deref() == Some(b)).count();
        (k * 5 >= n * 3).then_some((b, k, n))
    })
}

fn months_old(year: u32, month: u32) -> i64 {
    (year as i64 - parts::DATA_DATE.0 as i64) * 12 + month as i64 - parts::DATA_DATE.1 as i64
}

fn note(year: u32, month: u32) -> String {
    if months_old(year, month) > 6 {
        return t(
            "Dane o częściach mają ponad pół roku. Mogły wyjść nowsze modele, a ceny się zmienić. Zaktualizuj Bolid albo sprawdź świeże testy przed zakupem.",
            "The parts data is over six months old. Newer models may be out and prices may have changed. Update Bolid or check recent tests before buying.",
        );
    }
    t(
        "Koniec 2026: karty i pamięci są bardzo drogie, więc jeśli gry działają dobrze, nie wymieniaj nic na siłę. Nowe procesory AMD (na AM5) i Intela są spodziewane w 2027.",
        "Late 2026: cards and memory are very expensive, so if your games run well, don't replace anything just because. New AMD (for AM5) and Intel processors are expected in 2027.",
    )
}

fn best_gpu(pc: &Pc) -> (String, Option<&'static Gpu>) {
    let real: Vec<&String> = pc.gpus.iter().filter(|g| !crate::games::is_virtual_gpu(g)).collect();
    let known = real
        .iter()
        .filter_map(|n| Some((n.to_string(), parts::find_gpu(n, pc.vram_gb)?)))
        .max_by(|a, b| a.1.speed[0].total_cmp(&b.1.speed[0]));
    // A separate card the table doesn't know beats guessing from another adapter.
    let strange = real.iter().find(|n| crate::checks::monitor_gpu::is_discrete_gpu(n) && parts::find_gpu(n, None).is_none());
    match (known, strange, real.first()) {
        (_, Some(s), _) => (s.to_string(), None),
        (Some((n, g)), _, _) => (n, Some(g)),
        // Strix Halo ("Radeon 8060S") has graphics as fast as a real card.
        (None, None, Some(n)) if n.contains("8060S") || n.contains("8050S") => (n.to_string(), None),
        (None, None, Some(n)) => (n.to_string(), Some(&parts::IGPU)),
        (None, None, None) => (String::new(), None),
    }
}

/// `today`: (year, month), for the age of the data.
pub fn assess(pc: &Pc, history: &[Measurement], opt: &Options, today: (u32, u32)) -> Report {
    let what_if = opt.cpu.is_some() || opt.gpu.is_some();
    let mut pc = pc.clone();
    if let Some(c) = opt.cpu.as_deref().and_then(parts::cpu) {
        // Another processor may mean another board, so nothing is claimed about it.
        if parts::find_cpu(&pc.cpu).is_none_or(|own| own.socket != c.socket) {
            pc.board.clear();
            pc.ddr = 0;
        }
        pc.cpu = c.name.into();
    }
    if let Some(g) = opt.gpu.as_deref().and_then(parts::gpu) {
        pc.gpus = vec![g.name.into()];
        pc.vram_gb = Some(g.vram as f64);
    }
    if what_if {
        pc.kind = Kind::Desktop;
    }
    let native = pc.screen.map(|(w, h, _)| res_group(w, h));
    let res = opt.res.or(native).unwrap_or(0).min(2);
    let fast = opt.fast;

    let cpu = parts::find_cpu(&pc.cpu);
    let (gpu_name, gpu) = best_gpu(&pc);
    let desktop = pc.kind == Kind::Desktop;
    // Laptop chips share names with desktop ones but not their speed.
    let pair = cpu.zip(gpu).filter(|_| desktop);

    let est = pair.map(|(c, g)| {
        let q = ratio(c.score, g, res, fast);
        let limit = if q < LIMIT { "cpu" } else if q > 1.0 / LIMIT { "gpu" } else { "even" };
        (limit, q)
    });
    let own = if what_if { None } else { measured(history) };
    let (limit, source) = match (own, est) {
        (Some((b, ..)), _) => (b, "measured"),
        (None, Some((l, _))) => (l, "estimate"),
        (None, None) => ("unknown", "estimate"),
    };

    let (title, mut text) = verdict(limit, own, est.map(|e| e.1), res, fast, pc.kind, pc.soldered, cpu.is_some(), gpu.is_some());
    if let (Some((b, ..)), Some((e, _))) = (own, est) {
        if (b == "cpu" && e == "gpu") || (b == "gpu" && e == "cpu") {
            text.push(' ');
            text.push_str(&t(
                "Z testów części wychodzi odwrotnie, ale pomiar na Twoim komputerze jest ważniejszy. Taka różnica bywa skutkiem ustawień gry albo programów w tle.",
                "Published tests of these parts point the other way, but a measurement on your PC counts more. Such a gap can come from game settings or background apps.",
            ));
        }
    }

    let vram = gpu.map(|g| g.vram);
    let mut suggestions = if what_if { vec![] } else { ram_suggestions(&pc, vram) };
    if let Some((c, g)) = pair {
        let s = Situation { cpu: c, gpu: g, res, fast, chipset: chipset(&pc.board), board: &pc.board };
        let by_measure = source == "measured";
        match limit {
            "gpu" => {
                let cards = s.gpu_suggestions();
                if cards.is_empty() {
                    suggestions.extend(s.set_suggestions(pc.ddr));
                }
                suggestions.extend(cards);
            }
            "cpu" => suggestions.extend(s.cpu_suggestions(pc.ddr, by_measure)),
            "even" => {
                let cards = s.gpu_suggestions();
                if cards.is_empty() {
                    suggestions.extend(s.set_suggestions(pc.ddr));
                }
                suggestions.extend(cards);
            }
            _ => {}
        }
        if !suggestions.iter().any(|x| matches!(x.kind, "gpu" | "cpu" | "platform" | "set")) && limit != "cap" {
            suggestions.push(keep(limit, c, g, res, fast));
        }
    }

    let pct = |v: f64| v.round().clamp(3.0, 100.0) as u32;
    let bars = est.map(|(_, q)| if q >= 1.0 { (100, pct(100.0 / q)) } else { (pct(100.0 * q), 100) });
    let tidy = |known: Option<&'static str>, raw: &str| match known {
        Some(n) if !n.is_empty() => n.to_string(),
        _ if raw.trim().is_empty() => t("nie odczytano", "not read"),
        _ => raw.split_whitespace().collect::<Vec<_>>().join(" "),
    };
    Report {
        cpu: Part { name: tidy(cpu.map(|c| c.name), &pc.cpu), known: cpu.is_some(), pct: bars.map(|b| b.0) },
        gpu: Part { name: tidy(gpu.map(|g| g.name), &gpu_name), known: gpu.is_some(), pct: bars.map(|b| b.1) },
        res,
        fast,
        limit,
        source,
        title,
        text,
        suggestions,
        combos: combos(),
        note: note(today.0, today.1),
        data: format!("{:02}.{}", parts::DATA_DATE.1, parts::DATA_DATE.0),
        what_if,
    }
}

fn keep(limit: &str, c: &Cpu, g: &Gpu, res: usize, fast: bool) -> Suggestion {
    let text = if limit == "cpu" {
        t(
            format!("Na podstawkę {} nie ma dziś procesora, który dałby tu wyraźny zysk. Podnieś ustawienia grafiki albo rozdzielczość: karta ma zapas i nie stracisz klatek.", c.socket),
            format!("There is no processor for the {} socket today that would clearly help here. Raise graphics settings or resolution: the card has headroom, so you won't lose frames.", c.socket),
        )
    } else if ratio(c.score, g, res, fast) > 1.0 / LIMIT && g.speed[res] >= 50.0 {
        t(
            "Masz mocną kartę. Szybsze kosztują dziś dużo więcej, niż dają. Poczekaj na nową generację.",
            "You have a strong card. Faster ones cost far more today than they give. Wait for the next generation.",
        )
    } else {
        t(
            "Żadna pojedyncza wymiana nie da tu wyraźnego zysku za rozsądne pieniądze.",
            "No single swap gives a clear gain here for reasonable money.",
        )
    };
    Suggestion { kind: "keep", title: t("Zostaw to, co masz", "Keep what you have"), text, gain: None, check: vec![] }
}

#[allow(clippy::too_many_arguments)]
fn verdict(limit: &str, own: Option<(&str, usize, usize)>, q: Option<f64>, res: usize, fast: bool, kind: Kind, soldered: bool, cpu: bool, gpu: bool) -> (String, String) {
    let r = res_name(res);
    let games = if fast { t("szybkich grach na niskich detalach", "fast games at low settings") } else { t("ładnych grach na wysokich detalach", "good-looking games at high settings") };
    // "about 70%", rounded to tens: more digits would pretend to know more.
    let share = |x: f64| ((x * 10.0).round() * 10.0) as u32;
    let title = match limit {
        "cpu" => t("Ogranicza procesor", "The processor is the bottleneck"),
        "gpu" => t("Ogranicza karta graficzna", "The graphics card is the limit"),
        "even" => t("Dobrze dobrana para", "A well-matched pair"),
        "cap" => t("Nic nie ogranicza: działa limit klatek", "No bottleneck: a frame limit is active"),
        _ if kind == Kind::Laptop => t("Laptop: potrzebny pomiar", "Laptop: a measurement is needed"),
        _ => t("Nie da się oszacować", "Can't be estimated"),
    };
    let text = match (own, limit) {
        (Some((_, k, n)), _) => {
            let base = t(format!("Tak wyszło w {k} z {n} zmierzonych gier na tym komputerze."), format!("That is the result in {k} of {n} games measured on this PC."));
            let more = match limit {
                "cpu" => t("Karta czekała na procesor. Szybsza karta niewiele tu zmieni.", "The card was waiting for the processor. A faster card would change little."),
                "gpu" => t("To normalne: tak ma być, gdy grasz na wysokich detalach. Wymieniaj kartę tylko, jeśli brakuje Ci klatek.", "That's normal and how it should be at high settings. Replace the card only if you lack frames."),
                _ => t("Komputer ma zapas. Nic nie kupuj.", "The PC has headroom. Don't buy anything."),
            };
            format!("{base} {more}")
        }
        (None, "cpu") => {
            let s = share(q.unwrap_or(1.0));
            t(
                format!("Szacunek: w {r}, w {games}, procesor wykorzysta około {s}% możliwości tej karty. Szybsza karta niewiele tu zmieni."),
                format!("Estimate: at {r}, in {games}, the processor can use about {s}% of what this card can do. A faster card would change little."),
            )
        }
        (None, "gpu") => t(
            format!("Szacunek: w {r}, w {games}, procesor ma zapas, a liczbę klatek wyznacza karta. To normalne i zdrowe. Wymieniaj ją tylko, jeśli brakuje Ci klatek."),
            format!("Estimate: at {r}, in {games}, the processor has headroom and the card sets the frame rate. That is normal and healthy. Replace it only if you lack frames."),
        ),
        (None, "even") => t(
            format!("Szacunek: w {r}, w {games}, procesor i karta mają podobne możliwości. Żadna część nie marnuje drugiej."),
            format!("Estimate: at {r}, in {games}, the processor and the card are about equally fast. Neither wastes the other."),
        ),
        _ => match (kind, cpu, gpu) {
            // Soldered memory can't be swapped, so it must not be offered.
            (Kind::Laptop, ..) if soldered => t(
                "Szybkość części laptopa zależy od limitu mocy, więc z samej nazwy byłoby to zgadywanie. Zmierz trzy gry w zakładce Pomiar. Procesor, grafika i pamięć są tu na stałe, wymienić da się najwyżej dysk.",
                "How fast laptop parts are depends on their power limit, so the name alone would be guessing. Measure three games on the Measure tab. The processor, graphics and memory are fixed here; only the drive can be swapped at most.",
            ),
            (Kind::Laptop, ..) => t(
                "Szybkość części laptopa zależy od limitu mocy, więc z samej nazwy byłoby to zgadywanie. Zmierz trzy gry w zakładce Pomiar. Procesora i karty w laptopie się nie wymienia, najwyżej pamięć i dysk.",
                "How fast laptop parts are depends on their power limit, so the name alone would be guessing. Measure three games on the Measure tab. A laptop's processor and card can't be swapped, only memory and the drive at most.",
            ),
            (Kind::Compact, ..) => t(
                "To mały albo zintegrowany komputer, w którym zwykle nie da się wymienić procesora ani karty. Zmierz trzy gry w zakładce Pomiar, żeby zobaczyć, co ogranicza.",
                "This is a small or all-in-one PC where the processor and card usually can't be swapped. Measure three games on the Measure tab to see the limit.",
            ),
            (_, false, true) => t(
                "Bolid nie zna wydajności tego procesora i nie chce zgadywać. Zmierz trzy gry w zakładce Pomiar albo wybierz podobny model z listy.",
                "Bolid doesn't know how fast this processor is and won't guess. Measure three games on the Measure tab or pick a similar model from the list.",
            ),
            (_, true, false) => t(
                "Bolid nie zna wydajności tej karty i nie chce zgadywać. Zmierz trzy gry w zakładce Pomiar albo wybierz podobny model z listy.",
                "Bolid doesn't know how fast this card is and won't guess. Measure three games on the Measure tab or pick a similar model from the list.",
            ),
            _ => t(
                "Bolid nie zna wydajności tych części i nie chce zgadywać. Zmierz trzy gry w zakładce Pomiar albo wybierz podobne modele z listy.",
                "Bolid doesn't know how fast these parts are and won't guess. Measure three games on the Measure tab or pick similar models from the list.",
            ),
        },
    };
    (title, text)
}

fn combos() -> Vec<ComboRow> {
    COMBOS
        .iter()
        .map(|c| ComboRow {
            goal: format!(
                "{}, {}",
                res_name(c.res),
                if c.fast { t("szybkie gry", "fast games") } else { t("wysokie detale", "high settings") }
            ),
            cpu: c.cpu,
            gpu: c.gpu,
            psu: BUY_GPUS.iter().find(|b| b.name == c.gpu).map_or(0, |b| psu_for(b, c.cpu)),
        })
        .collect()
}

/* ---------- Reading this PC ---------- */

/// (year, month) from the system clock.
fn today() -> (u32, u32) {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as i64;
    // Civil date from days since 1970 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mp = (5 * (doe - (365 * yoe + yoe / 4 - yoe / 100)) + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    ((yoe + era * 400 + i64::from(month <= 2)) as u32, month as u32)
}

pub fn report(opt: &Options) -> Report {
    static PC: std::sync::Mutex<Option<Pc>> = std::sync::Mutex::new(None);
    // The hardware is read once per opening of the tab, not on every click.
    let pc = {
        let mut kept = PC.lock().unwrap_or_else(|e| e.into_inner());
        if kept.is_none() || (opt.cpu.is_none() && opt.gpu.is_none() && opt.res.is_none()) {
            *kept = Some(platform::read());
        }
        kept.clone().unwrap_or_default()
    };
    assess(&pc, &crate::gameperf::history(), opt, today())
}

/// SMBIOS chassis types: laptops, and small or all-in-one PCs.
fn kind_of(chassis: &[u16], system_type: u16, gpus: &[String]) -> Kind {
    let any = |t: &[u16]| chassis.iter().any(|c| t.contains(c));
    if system_type == 2 || any(&[8, 9, 10, 11, 14, 30, 31, 32]) || gpus.iter().any(|g| g.contains("Laptop GPU") || g.contains("Max-Q")) {
        Kind::Laptop
    } else if any(&[13, 35, 36]) {
        Kind::Compact
    } else {
        Kind::Desktop
    }
}

#[cfg(windows)]
mod platform {
    use super::Pc;
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Module {
        capacity: Option<u64>,
        configured_clock_speed: Option<u32>,
        #[serde(rename = "SMBIOSMemoryType")]
        kind: Option<u32>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Slots {
        memory_devices: Option<u32>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Video {
        name: Option<String>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Chassis {
        chassis_types: Option<Vec<u16>>,
    }
    #[derive(Deserialize)]
    struct System {
        #[serde(rename = "PCSystemType")]
        kind: Option<u16>,
    }

    pub fn read() -> Pc {
        let c = crate::cpuinfo::get();
        let mut pc = Pc { cpu: c.name.clone(), board: format!("{} {}", c.board_maker, c.board_model), screen: screen(), ..Default::default() };
        pc.vram_gb = sysinfo::Gpus::new_with_refreshed_list()
            .ok()
            .and_then(|g| g.iter().filter_map(|g| g.total_memory()).max())
            .map(|b| b as f64 / 1024f64.powi(3));
        let Ok(con) = crate::checks::wmi() else { return pc };
        pc.gpus = con.raw_query::<Video>("SELECT Name FROM Win32_VideoController").unwrap_or_default().into_iter().filter_map(|v| v.name).collect();
        let ram: Vec<Module> = con.raw_query("SELECT Capacity, ConfiguredClockSpeed, SMBIOSMemoryType FROM Win32_PhysicalMemory").unwrap_or_default();
        pc.ram_gb = (ram.iter().filter_map(|m| m.capacity).sum::<u64>() >> 30) as u32;
        pc.sticks = ram.len() as u32;
        let kind = ram.first().and_then(|m| m.kind).unwrap_or(0);
        pc.soldered = crate::checks::memory::is_soldered_lpddr(kind);
        pc.ddr = match kind {
            24 => 3,
            26 => 4,
            34 => 5,
            _ => 0,
        };
        let speed = ram.iter().filter_map(|m| m.configured_clock_speed).min().unwrap_or(0);
        pc.slow_ram = speed > 0 && crate::checks::memory::is_jedec_default(speed, pc.ddr);
        pc.slots = con
            .raw_query::<Slots>("SELECT MemoryDevices FROM Win32_PhysicalMemoryArray")
            .unwrap_or_default()
            .iter()
            .filter_map(|s| s.memory_devices)
            .sum();
        let chassis: Vec<u16> = con
            .raw_query::<Chassis>("SELECT ChassisTypes FROM Win32_SystemEnclosure")
            .unwrap_or_default()
            .into_iter()
            .filter_map(|c| c.chassis_types)
            .flatten()
            .collect();
        let system = con
            .raw_query::<System>("SELECT PCSystemType FROM Win32_ComputerSystem")
            .ok()
            .and_then(|v| v.into_iter().next())
            .and_then(|s| s.kind)
            .unwrap_or(0);
        pc.kind = super::kind_of(&chassis, system, &pc.gpus);
        pc
    }

    /// Runs on the Windows build machine: every query must be readable, so a
    /// wrong field type can't hide behind a default value.
    #[test]
    fn queries_can_be_read() {
        let con = crate::checks::wmi().unwrap();
        con.raw_query::<Video>("SELECT Name FROM Win32_VideoController").unwrap();
        con.raw_query::<Module>("SELECT Capacity, ConfiguredClockSpeed, SMBIOSMemoryType FROM Win32_PhysicalMemory").unwrap();
        con.raw_query::<Slots>("SELECT MemoryDevices FROM Win32_PhysicalMemoryArray").unwrap();
        con.raw_query::<Chassis>("SELECT ChassisTypes FROM Win32_SystemEnclosure").unwrap();
        assert!(!con.raw_query::<System>("SELECT PCSystemType FROM Win32_ComputerSystem").unwrap().is_empty());
        let pc = read();
        assert!(!pc.cpu.is_empty());
        super::assess(&pc, &[], &super::Options::default(), super::today());
    }

    /// Current mode of the main display.
    fn screen() -> Option<(u32, u32, u32)> {
        use windows_sys::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
        // SAFETY: zeroed DEVMODEW with dmSize set, as the API requires.
        unsafe {
            let mut dm: DEVMODEW = std::mem::zeroed();
            dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
            (EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut dm) != 0 && dm.dmPelsWidth > 0)
                .then_some((dm.dmPelsWidth, dm.dmPelsHeight, dm.dmDisplayFrequency))
        }
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn read() -> super::Pc {
        super::Pc::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: (u32, u32) = (2026, 12);

    fn pc(cpu: &str, gpu: &str) -> Pc {
        Pc {
            cpu: cpu.into(),
            gpus: vec![gpu.into()],
            vram_gb: None,
            ram_gb: 32,
            ddr: 4,
            sticks: 2,
            slots: 4,
            screen: Some((1920, 1080, 144)),
            ..Default::default()
        }
    }

    fn run(p: &Pc, res: usize, fast: bool) -> Report {
        assess(p, &[], &Options { res: Some(res), fast, ..Default::default() }, NOW)
    }

    fn names(r: &Report) -> Vec<(&'static str, String)> {
        r.suggestions.iter().map(|s| (s.kind, s.title.clone())).collect()
    }

    fn game(name: &str, bound: &str) -> Measurement {
        serde_json::from_value(serde_json::json!({
            "at": 1, "game": name, "seconds": 30, "boost": false, "fps": null,
            "throttle": { "samples": 0, "cpu_limited_pct": 0.0, "cpu_min_limit": null, "gpu_thermal_pct": null, "gpu_power_pct": null, "gpu_max_temp": null },
            "notes": [], "gpu": "X", "bound": bound, "limits": [],
        }))
        .unwrap()
    }

    /// The worst error of the model is 11 points; a change that makes it worse fails here.
    /// The model against numbers from TechSpot's scaling tests at 1080p.
    #[test]
    fn agrees_with_published_tests() {
        let v = |c: &str, g: &str| speed(parts::cpu(c).unwrap().score, parts::gpu(g).unwrap(), 0, true);
        let (x3d, old, r76, r56, r55) = ("Ryzen 7 9800X3D", "Ryzen 5 7600X", "Ryzen 5 7600", "Ryzen 5 5600", "Ryzen 5 5500");
        let (n5070, a9060) = ("GeForce RTX 5070", "Radeon RX 9060 XT 8GB");
        for (what, got, want) in [
            // Review 3017, medium: 9800X3D over 7600X.
            ("5090: 9800X3D / 7600X", v(x3d, "GeForce RTX 5090") / v(old, "GeForce RTX 5090"), 1.37),
            ("5080: 9800X3D / 7600X", v(x3d, "GeForce RTX 5080") / v(old, "GeForce RTX 5080"), 1.20),
            ("9070: 9800X3D / 7600X", v(x3d, "Radeon RX 9070") / v(old, "Radeon RX 9070"), 1.08),
            ("9060 XT: 9800X3D / 7600X", v(x3d, a9060) / v(old, a9060), 1.05),
            // Review 3193: RTX 5070 over RX 9060 XT 8GB on slower and slower processors.
            ("9800X3D: 5070 / 9060 XT", v(x3d, n5070) / v(x3d, a9060), 1.37),
            ("7600: 5070 / 9060 XT", v(r76, n5070) / v(r76, a9060), 1.07),
            ("5600: 5070 / 9060 XT", v(r56, n5070) / v(r56, a9060), 0.96),
            ("5500: 5070 / 9060 XT", v(r55, n5070) / v(r55, a9060), 0.89),
        ] {
            eprintln!("{what}: model {got:.2}, test {want:.2}");
            assert!((got - want).abs() <= 0.12, "{what}: model {got:.2}, test {want:.2}");
        }
    }

    #[test]
    fn verdicts_people_agree_on() {
        for (c, g, res, fast, want) in [
            ("Ryzen 7 9800X3D", "GeForce RTX 3060", 0, true, "gpu"),
            ("Ryzen 7 9800X3D", "GeForce RTX 5090", 2, false, "gpu"),
            ("Core i5-6500", "GeForce RTX 4070", 0, true, "cpu"),
            ("Ryzen 5 2600", "GeForce RTX 3080", 0, false, "cpu"),
            ("Ryzen 5 3600", "GeForce RTX 4090", 1, false, "cpu"),
            ("Ryzen 5 5600", "GeForce RTX 4060", 0, false, "gpu"),
            ("Ryzen 5 5600", "Radeon RX 9070 XT", 0, true, "cpu"),
            ("Ryzen 5 5600", "Radeon RX 9070 XT", 2, false, "gpu"),
            ("Core i5-12400F", "GeForce GTX 1060 6GB", 0, true, "gpu"),
            ("Core i7-7700K", "GeForce GTX 1080", 0, false, "gpu"),
            ("Ryzen 7 5800X3D", "Radeon RX 9070 XT", 1, false, "gpu"),
        ] {
            assert_eq!(run(&pc(&format!("AMD {c}").replace("AMD Core", "Intel Core"), g), res, fast).limit, want, "{c} + {g} {res} {fast}");
        }
    }

    /// Every processor with every card, at every resolution: no silly advice.
    #[test]
    fn no_silly_advice_for_any_pair() {
        for c in parts::CPUS {
            for g in parts::GPUS {
                for res in 0..3 {
                    for (fast, ddr) in [(false, 4), (true, 5)] {
                        let mut p = pc(c.name, g.name);
                        p.ddr = ddr;
                        let r = run(&p, res, fast);
                        let ctx = format!("{} + {} @{} fast={fast}: {:?}", c.name, g.name, res_name(res), names(&r));
                        assert!(["cpu", "gpu", "even"].contains(&r.limit), "{ctx}");
                        assert!(!r.suggestions.is_empty() && r.suggestions.len() <= 4, "{ctx}");
                        assert!(r.cpu.pct == Some(100) || r.gpu.pct == Some(100), "{ctx}");
                        for (i, s) in r.suggestions.iter().enumerate() {
                            assert!(r.suggestions[..i].iter().all(|o| o.title != s.title), "twice: {ctx}");
                            if let Some((lo, hi)) = s.gain {
                                assert!(lo >= 10 && hi > lo, "gain {lo}-{hi}: {ctx}");
                            }
                            match s.kind {
                                "gpu" => {
                                    let n = parts::gpu(&s.title).unwrap();
                                    assert_ne!(r.limit, "cpu", "a card for a processor-bound PC: {ctx}");
                                    assert!(n.speed[res] > g.speed[res] * 1.25 && n.vram >= g.vram, "not an upgrade: {ctx}");
                                    assert!(n.vram >= [8, 12, 16][res], "too little memory: {ctx}");
                                    let loose = geforce(n) || r.suggestions.iter().any(|x| x.title.contains("GeForce"));
                                    assert!(ratio(c.score, n, res, fast) >= if loose { GEFORCE_LIMIT } else { LIMIT }, "the processor can't keep up: {ctx}");
                                    assert!(!s.check.is_empty(), "{ctx}");
                                }
                                "cpu" => {
                                    let n = parts::cpu(&s.title).unwrap();
                                    assert_eq!(n.socket, c.socket, "wrong socket: {ctx}");
                                    assert_eq!(r.limit, "cpu", "a processor for a card-bound PC: {ctx}");
                                    assert!(n.score >= c.score * 1.15, "{ctx}");
                                }
                                "platform" => {
                                    let n = parts::cpu(&s.title).unwrap();
                                    assert_ne!(n.socket, c.socket, "{ctx}");
                                    assert_eq!(r.limit, "cpu", "{ctx}");
                                    assert!(c.score < 62.0, "a new board for a good processor: {ctx}");
                                    assert!(!["AM4", "LGA1700"].contains(&n.socket) || ddr == 4, "DDR4 board for DDR5 memory: {ctx}");
                                }
                                "set" => {
                                    let (nc, ng) = s.title.split_once(" + ").unwrap();
                                    let ns = parts::cpu(nc).unwrap().socket;
                                    assert!(ns == c.socket || (c.score < 62.0 && if ddr == 4 { ["AM4", "LGA1700"] } else { ["AM5", "LGA1851"] }.contains(&ns)), "{ctx}");
                                    assert!(parts::gpu(ng).unwrap().speed[res] > g.speed[res], "{ctx}");
                                }
                                "keep" => assert_eq!(r.suggestions.len(), 1, "keep and buy at once: {ctx}"),
                                k => panic!("{k}: {ctx}"),
                            }
                        }
                    }
                }
            }
        }
    }

    /// Owner, 2026-12-30: not only AMD in the suggestions.
    #[test]
    fn both_brands_are_offered() {
        for (c, g, res) in [
            ("Ryzen 5 5600", "GeForce RTX 3060", 0), ("Core i5-12400", "GeForce RTX 3060 Ti", 1), ("Ryzen 7 9800X3D", "GeForce RTX 3080", 2),
            ("Ryzen 5 3600", "GeForce GTX 1660 Super", 0), ("Ryzen 5 7600", "Radeon RX 6700 XT", 1),
        ] {
            let n = names(&run(&pc(c, g), res, false));
            assert!(n.iter().any(|x| x.1.contains("GeForce")) && n.iter().any(|x| x.1.contains("Radeon")), "{c} + {g}: {n:?}");
        }
        for ddr in [3, 4, 5] {
            let n = names(&run(&Pc { ddr, ..pc("Core i5-9400F", "GeForce RTX 4070") }, 0, true));
            assert!(n.iter().any(|x| x.1.starts_with("Core")) && n.iter().any(|x| x.1.starts_with("Ryzen")), "DDR{ddr}: {n:?}");
        }
        for pair in COMBOS.chunks(2) {
            assert!(pair[0].cpu.starts_with("Ryzen") && pair[1].cpu.starts_with("Core") && geforce(parts::gpu(pair[1].gpu).unwrap()));
        }
    }

    #[test]
    fn a_missing_brand_is_explained() {
        for c in parts::CPUS {
            for g in parts::GPUS {
                for res in 0..3 {
                    for fast in [false, true] {
                        let mut all = run(&pc(c.name, g.name), res, fast).suggestions;
                        all.retain(|x| ["gpu", "set"].contains(&x.kind));
                        let has = |b: &str| all.iter().any(|x| x.title.contains(b));
                        let told = all.iter().any(|x| ["tu nie ma, bo", "There is no"].iter().any(|m| x.text.contains(m)));
                        assert_eq!(told, has("Radeon") != has("GeForce"), "{} + {} @{res}", c.name, g.name);
                    }
                }
            }
        }
    }

    #[test]
    fn faster_part_never_makes_it_slower() {
        for res in 0..3 {
            for fast in [false, true] {
                for c in parts::CPUS {
                    let mut cards: Vec<&Gpu> = parts::GPUS.iter().filter(|g| g.name.starts_with("Radeon")).collect();
                    cards.sort_by(|a, b| a.speed[res].total_cmp(&b.speed[res]));
                    for w in cards.windows(2) {
                        assert!(speed(c.score, w[1], res, fast) >= speed(c.score, w[0], res, fast) - 1e-9);
                    }
                }
                for g in parts::GPUS {
                    for s in 20..100 {
                        assert!(speed(s as f64 + 1.0, g, res, fast) >= speed(s as f64, g, res, fast));
                    }
                }
            }
        }
    }

    #[test]
    fn ready_pairs_are_really_matched() {
        for c in COMBOS {
            let (cpu, gpu) = (parts::cpu(c.cpu).unwrap(), parts::gpu(c.gpu).unwrap());
            let q = ratio(cpu.score, gpu, c.res, c.fast);
            assert!(q >= LIMIT, "{} holds back {}: {q:.2}", c.cpu, c.gpu);
            assert!(gpu.vram >= [8, 12, 16][c.res]);
        }
        assert!(combos().iter().all(|c| c.psu >= 550));
    }

    #[test]
    fn measurements_beat_the_estimate() {
        let p = pc("AMD Ryzen 7 9800X3D 8-Core Processor", "NVIDIA GeForce RTX 3060");
        let two = [game("a", "cpu"), game("b", "cpu")];
        let r = assess(&p, &two, &Options::default(), NOW);
        assert_eq!((r.limit, r.source), ("gpu", "estimate"), "two games are not enough");
        let three = [game("a", "cpu"), game("b", "cpu"), game("c", "cpu")];
        let r = assess(&p, &three, &Options::default(), NOW);
        assert_eq!((r.limit, r.source), ("cpu", "measured"));
        assert_eq!(names(&r)[0].0, "keep", "nothing faster worth buying for this socket");
        let cap = [game("a", "cap"), game("b", "cap"), game("c", "cap")];
        let r = assess(&p, &cap, &Options::default(), NOW);
        assert_eq!(r.limit, "cap");
        assert!(r.suggestions.is_empty(), "a frame limit is no reason to buy anything");
        // Another pair is about parts, not about this PC's measurements.
        let o = Options { gpu: Some("GeForce RTX 5090".into()), ..Default::default() };
        assert_eq!(assess(&p, &three, &o, NOW).source, "estimate");
        // Measured processor limit that the estimate misses: advice without a made-up gain.
        let p = pc("AMD Ryzen 5 5600 6-Core Processor", "NVIDIA GeForce RTX 3060");
        let r = assess(&p, &three, &Options::default(), NOW);
        assert_eq!(r.limit, "cpu");
        assert!(r.suggestions.iter().all(|s| s.kind == "cpu" && s.gain.is_none()), "{:?}", r.suggestions);
    }

    #[test]
    fn laptops_and_unknown_parts_get_no_guess() {
        let mut p = pc("11th Gen Intel(R) Core(TM) i7-1185G7 @ 3.00GHz", "Intel(R) Iris(R) Xe Graphics");
        p.kind = Kind::Laptop;
        p.soldered = true;
        let r = run(&p, 0, false);
        assert_eq!((r.limit, r.cpu.pct, r.suggestions.len()), ("unknown", None, 0));
        assert!(!r.text.contains("only memory") && !r.text.contains("najwyżej pamięć"), "soldered memory can't be swapped: {}", r.text);
        // A gaming laptop from before "Laptop GPU" was in the name.
        let mut p = pc("Intel(R) Core(TM) i7-7700HQ CPU @ 2.80GHz", "NVIDIA GeForce GTX 1060");
        p.kind = Kind::Laptop;
        p.ram_gb = 8;
        p.sticks = 1;
        let r = run(&p, 0, false);
        assert_eq!(r.limit, "unknown");
        assert_eq!(names(&r).len(), 1);
        assert_eq!(r.suggestions[0].kind, "ram");
        for (c, g) in [("AMD Ryzen Threadripper 3960X 24-Core Processor", "NVIDIA GeForce RTX 4070"), ("AMD Ryzen 5 5600X 6-Core Processor", "NVIDIA GeForce RTX 9999"), ("", ""), ("AMD Ryzen 5 5600X", "NVIDIA RTX A2000")] {
            let r = run(&pc(c, g), 0, false);
            assert_eq!((r.limit, r.suggestions.len()), ("unknown", 0), "{c} {g}");
            assert!(!r.cpu.name.is_empty() && !r.gpu.name.is_empty());
        }
        // Nothing read at all.
        assert_eq!(assess(&Pc::default(), &[], &Options::default(), NOW).limit, "unknown");
    }

    #[test]
    fn picks_the_card_games_use() {
        let mut p = pc("AMD Ryzen 7 7700X 8-Core Processor", "");
        p.gpus = vec!["AMD Radeon(TM) Graphics".into(), "NVIDIA GeForce RTX 4070".into(), "Parsec Virtual Display Adapter".into()];
        assert_eq!(run(&p, 0, false).gpu.name, "GeForce RTX 4070");
        // Only built-in graphics on a desktop: any card is a big step.
        p.gpus.truncate(1);
        let r = run(&p, 0, false);
        assert_eq!(r.limit, "gpu");
        assert_eq!(r.gpu.name, "AMD Radeon(TM) Graphics");
        assert!(r.suggestions.iter().all(|s| s.kind == "gpu"));
    }

    #[test]
    fn memory_advice() {
        let kinds = |f: &dyn Fn(&mut Pc)| {
            let mut p = pc("Ryzen 5 5600", "GeForce RTX 4070");
            f(&mut p);
            run(&p, 0, true).suggestions.iter().filter(|s| matches!(s.kind, "ram" | "free")).map(|s| s.kind).collect::<Vec<_>>()
        };
        assert!(kinds(&|_| ()).is_empty());
        assert_eq!(kinds(&|p| p.ram_gb = 8), ["ram"]);
        assert_eq!(kinds(&|p| p.sticks = 1), ["ram"]);
        assert!(kinds(&|p| (p.sticks, p.slots) = (1, 1)).is_empty(), "no slot for a second stick");
        assert_eq!(kinds(&|p| p.slow_ram = true), ["free"]);
        assert!(kinds(&|p| p.ram_gb = 0).is_empty(), "not read is not zero");
        assert!(kinds(&|p| (p.ram_gb, p.soldered) = (8, true)).is_empty());
    }

    #[test]
    fn board_and_brand_warnings() {
        let text = |board: &str, cpu: &str, gpu: &str, fast| {
            let mut p = pc(cpu, gpu);
            p.board = board.into();
            run(&p, 0, fast).suggestions.iter().flat_map(|s| s.check.clone()).collect::<Vec<_>>().join(" ")
        };
        assert!(text("ASRock AB350M Pro4", "Ryzen 5 2600", "Radeon RX 6800 XT", true).contains("1.2.0.7"));
        assert!(!text("MSI B550 TOMAHAWK", "Ryzen 5 3600", "Radeon RX 6800 XT", true).contains("1.2.0.7"));
        assert!(text("ASUS PRIME B660", "Core i5-12400", "Radeon RX 7900 XTX", true).contains("0x12B"));
        assert!(text("Dell Inc. 0KV3RP", "Core i5-12400", "GeForce GTX 1650", false).contains("BIOS") || text("Dell Inc. 0KV3RP", "Core i5-12400", "GeForce GTX 1650", false).contains("8-pin"));
        // PCIe 3.0: no 8 GB GeForce on 8 lanes.
        let r = run(&Pc { board: "MSI B450 TOMAHAWK".into(), ..pc("Ryzen 5 5600", "GeForce GTX 1060 6GB") }, 0, false);
        assert!(r.suggestions.iter().all(|s| s.title != "GeForce RTX 5060 Ti 8GB"));
    }

    #[test]
    fn small_helpers() {
        assert_eq!([res_group(1920, 1080), res_group(2560, 1440), res_group(3440, 1440), res_group(3840, 2160), res_group(2560, 1080)], [0, 1, 1, 2, 0]);
        assert_eq!(gain_range(0.5), Some((35, 55)));
        assert_eq!(gain_range(0.0), None);
        assert_eq!(kind_of(&[3], 1, &[]), Kind::Desktop);
        assert_eq!(kind_of(&[10], 1, &[]), Kind::Laptop);
        assert_eq!(kind_of(&[3], 2, &[]), Kind::Laptop);
        assert_eq!(kind_of(&[13], 1, &[]), Kind::Compact);
        assert_eq!(kind_of(&[], 0, &["NVIDIA GeForce RTX 4060 Laptop GPU".into()]), Kind::Laptop);
        assert_eq!(months_old(2027, 7), 7);
        assert_ne!(note(2027, 7), note(2027, 6));
        let (y, m) = today();
        assert!(y >= 2026 && (1..=12).contains(&m));
    }

    /// `cargo test show_advice -- --ignored --nocapture` prints advice for typical PCs, to read by eye.
    #[test]
    #[ignore]
    fn show_advice() {
        let (mut radeon_only, mut all) = (0, 0);
        for c in parts::CPUS {
            for g in parts::GPUS {
                for res in 0..3 {
                    let n = names(&run(&pc(c.name, g.name), res, false));
                    let has = |b: &str| n.iter().any(|x| x.1.contains(b));
                    all += usize::from(has("Radeon") || has("GeForce"));
                    radeon_only += usize::from(has("Radeon") != has("GeForce"));
                }
            }
        }
        eprintln!("one brand only: {radeon_only} of {all}");
        for (c, g, res, fast, ddr) in [
            ("Ryzen 5 5600", "GeForce RTX 3060", 0, false, 4), ("Ryzen 5 5600", "GeForce RTX 3060", 0, true, 4), ("Ryzen 5 3600", "GeForce GTX 1660 Super", 0, false, 4),
            ("Ryzen 5 2600", "Radeon RX 580", 0, false, 4), ("Ryzen 5 2600", "GeForce RTX 3070", 0, true, 4), ("Core i5-9400F", "GeForce GTX 1660", 0, false, 4),
            ("Core i5-9400F", "GeForce RTX 4060 Ti", 0, true, 4), ("Core i7-8700K", "GeForce GTX 1080 Ti", 1, false, 4), ("Core i5-10400F", "GeForce RTX 3060 Ti", 0, true, 4),
            ("Core i5-12400F", "GeForce RTX 4070", 1, false, 4), ("Core i5-12400F", "GeForce RTX 4070 Ti", 0, true, 4), ("Core i7-13700K", "GeForce RTX 4080", 2, false, 5),
            ("Ryzen 5 7600", "Radeon RX 7800 XT", 1, false, 5), ("Ryzen 5 7600", "Radeon RX 7900 XT", 0, true, 5), ("Ryzen 7 7800X3D", "GeForce RTX 4070 Super", 1, false, 5),
            ("Ryzen 7 9800X3D", "GeForce RTX 5090", 2, false, 5), ("Ryzen 7 9800X3D", "GeForce RTX 3080", 2, false, 5), ("Ryzen 7 5800X3D", "GeForce RTX 5090", 0, true, 4),
            ("Core i5-4460", "GeForce GTX 970", 0, false, 3), ("Core i7-4790K", "GeForce RTX 2070", 0, true, 3), ("Core Ultra 7 265K", "GeForce RTX 5070 Ti", 0, true, 5), ("Ryzen 5 5500", "GeForce RTX 5060", 0, true, 4),
            ("Ryzen 5 5600", "Radeon RX 9070 XT", 0, false, 4), ("Ryzen 5 3600", "Radeon RX 6700 XT", 0, true, 4),
        ] {
            let r = run(&Pc { ddr, ..pc(c, g) }, res, fast);
            eprintln!("\n{c} + {g} @{} {} => {} (CPU {:?} GPU {:?})", res_name(res), if fast { "fast" } else { "looks" }, r.limit, r.cpu.pct.unwrap(), r.gpu.pct.unwrap());
            for s in &r.suggestions {
                eprintln!("   {:8} {} {:?}", s.kind, s.title, s.gain);
            }
        }
    }
}
