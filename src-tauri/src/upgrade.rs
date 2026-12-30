//! "What to upgrade": reads the saved game measurements and says which part
//! holds this PC back most often. Only our own measurements count, there are
//! no shop links and no promised FPS. With fewer than three games measured it
//! says so instead of guessing.

use crate::gameperf::Measurement;
use crate::i18n::t;
use serde::Serialize;

pub const GAMES_NEEDED: usize = 3;

#[derive(Debug, Serialize)]
pub struct Tip {
    /// "cooling", "charger", "ram", "vram", "gpu", "cpu", "cap" or "none".
    pub part: &'static str,
    pub title: String,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct GameRow {
    pub game: String,
    pub at: u64,
    pub bound: String,
    pub limits: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Advice {
    /// The latest usable measurement of each game, newest first.
    pub games: Vec<GameRow>,
    pub needed: usize,
    /// Most important first; empty until enough games are measured.
    pub tips: Vec<Tip>,
}

/// The newest measurement of each game that has a verdict on what limits it.
/// Measurements made on another graphics card than the latest one are left
/// out: they describe a different PC.
pub(crate) fn latest_per_game(history: &[Measurement]) -> Vec<&Measurement> {
    let gpu = history.iter().rev().find_map(|m| m.gpu.as_ref());
    let mut out: Vec<&Measurement> = vec![];
    for m in history.iter().rev() {
        let same_pc = m.gpu.is_none() || m.gpu.as_ref() == gpu;
        if m.bound.is_some() && !m.unfocused && same_pc && !out.iter().any(|o| o.game.eq_ignore_ascii_case(&m.game)) {
            out.push(m);
        }
    }
    out
}

fn hot(m: &Measurement) -> bool {
    // Same limits as the readouts on the Games page.
    m.throttle.cpu_limited_pct >= 20.0 || m.throttle.gpu_thermal_pct.is_some_and(|p| p >= 10.0)
}

pub fn advise(history: &[Measurement]) -> Advice {
    let games = latest_per_game(history);
    let n = games.len();
    let count = |f: &dyn Fn(&Measurement) -> bool| games.iter().filter(|m| f(m)).count();
    let bound = |b: &str| count(&|m| m.bound.as_deref() == Some(b));
    let limit = |l: &str| count(&|m| m.limits.iter().any(|x| x == l));
    let of = |k: usize| t(format!("{k} z {n} zmierzonych gier"), format!("{k} of {n} measured games"));
    let third = |k: usize| k * 3 >= n;
    let most = |k: usize| k * 5 >= n * 3;

    let mut tips = vec![];
    if n >= GAMES_NEEDED {
        let mut tip = |part, title, text| tips.push(Tip { part, title, text });
        let (throttled, charger) = (count(&hot), count(&|m| m.weak_charger == Some(true)));
        if third(throttled) {
            tip(
                "cooling",
                t("Najpierw chłodzenie", "Cooling first"),
                t(
                    format!("Procesor albo karta zwalniały z powodu temperatury lub limitu mocy: {}. Wyczyść kurz, sprawdź wentylatory i pastę, potem zmierz jeszcze raz. Nowa część w tak samo gorącej obudowie też będzie zwalniać.", of(throttled)),
                    format!("The processor or graphics card slowed down because of heat or a power limit: {}. Clean out the dust, check the fans and thermal paste, then measure again. A new part in the same hot case will slow down too.", of(throttled)),
                ),
            );
        }
        if charger > 0 {
            tip("charger", t("Mocniejszy zasilacz laptopa", "A stronger laptop charger"), crate::gameperf::charger_note());
        }
        let (ram, vram, gpu, cpu, cap) = (limit("ram"), limit("vram"), bound("gpu"), bound("cpu"), bound("cap"));
        if third(ram) {
            tip(
                "ram",
                t("Więcej pamięci RAM", "More RAM"),
                t(
                    format!("Brakowało pamięci i Windows sięgał po dysk: {}. Zwykle to najtańsza zmiana. Najpierw sprawdź, czy pomaga zamknięcie przeglądarki.", of(ram)),
                    format!("Memory ran out and Windows used the drive instead: {}. This is usually the cheapest upgrade. First check whether closing the browser helps.", of(ram)),
                ),
            );
        }
        if third(vram) {
            tip(
                "vram",
                t("Karta z większą pamięcią (VRAM)", "A graphics card with more memory (VRAM)"),
                t(
                    format!("Pamięć karty była pełna: {}. Za darmo: zmniejsz jakość tekstur o jeden stopień. Przy zakupie karty patrz na ilość VRAM, nie tylko na model.", of(vram)),
                    format!("The card's memory was full: {}. For free: lower texture quality one step. When buying a card, look at the amount of VRAM, not only the model.", of(vram)),
                ),
            );
        }
        if most(gpu) {
            tip(
                "gpu",
                t("Karta graficzna", "Graphics card"),
                t(
                    format!("To karta wyznaczała liczbę klatek: {}. To normalne przy wysokich detalach. Szybsza karta da więcej klatek, ale najpierw sprawdź DLSS, FSR albo XeSS w ustawieniach gry.", of(gpu)),
                    format!("The graphics card set the frame rate: {}. That's normal at high settings. A faster card gives more frames, but try DLSS, FSR or XeSS in the game's settings first.", of(gpu)),
                ),
            );
        } else if most(cpu) {
            tip(
                "cpu",
                t("Procesor", "Processor"),
                t(
                    format!("Karta czekała na procesor: {}. Nowa karta graficzna niewiele tu zmieni. Przed zakupem sprawdź, czy RAM działa z pełną prędkością (XMP/EXPO, strona Sprawdzenie), bo to bywa przyczyną.", of(cpu)),
                    format!("The graphics card was waiting for the processor: {}. A new graphics card would change little here. Before buying, check that the RAM runs at full speed (XMP/EXPO, Checkup page), as that can be the cause.", of(cpu)),
                ),
            );
        } else if most(cap) {
            tip(
                "cap",
                t("Nic nie kupuj", "Don't buy anything"),
                t(
                    format!("Klatki ograniczał limit FPS albo V-Sync, a nie sprzęt: {}. Komputer ma zapas. Więcej zobaczysz dopiero na monitorze o wyższym odświeżaniu.", of(cap)),
                    format!("An FPS cap or V-Sync held the frames, not the hardware: {}. Your PC has headroom. Only a monitor with a higher refresh rate would show more.", of(cap)),
                ),
            );
        }
        if tips.is_empty() {
            tips.push(Tip {
                part: "none",
                title: t("Brak jednego wąskiego gardła", "No single bottleneck"),
                text: t(
                    "W jednych grach ogranicza karta, w innych procesor. Wymiana jednej części nie poprawi wszystkich. Zdecyduj według gry, na której najbardziej Ci zależy.",
                    "Some games are held back by the graphics card, others by the processor. Replacing one part won't improve them all. Decide by the game you care about most.",
                ),
            });
        }
    }
    Advice {
        games: games
            .iter()
            .map(|m| GameRow { game: m.game.clone(), at: m.at, bound: m.bound.clone().unwrap_or_default(), limits: m.limits.clone() })
            .collect(),
        needed: GAMES_NEEDED,
        tips,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(game: &str, bound: &str, limits: &[&str]) -> Measurement {
        serde_json::from_value(serde_json::json!({
            "at": 1, "game": game, "seconds": 30, "boost": false, "fps": null,
            "throttle": { "samples": 0, "cpu_limited_pct": 0.0, "cpu_min_limit": null, "gpu_thermal_pct": null, "gpu_power_pct": null, "gpu_max_temp": null },
            "notes": [], "gpu": "RTX", "bound": bound, "limits": limits,
        }))
        .unwrap()
    }

    fn parts(h: &[Measurement]) -> Vec<&'static str> {
        advise(h).tips.iter().map(|t| t.part).collect()
    }

    #[test]
    fn needs_three_different_games() {
        let h = vec![m("a", "gpu", &[]), m("b", "gpu", &[]), m("B", "gpu", &[])];
        let a = advise(&h);
        assert!(a.tips.is_empty());
        assert_eq!(a.games.len(), 2);
    }

    #[test]
    fn names_the_part_most_games_wait_for() {
        assert_eq!(parts(&[m("a", "gpu", &[]), m("b", "gpu", &[]), m("c", "cpu", &[])]), ["gpu"]);
        assert_eq!(parts(&[m("a", "cpu", &[]), m("b", "cpu", &[]), m("c", "cpu", &[])]), ["cpu"]);
        assert_eq!(parts(&[m("a", "cap", &[]), m("b", "cap", &[]), m("c", "cpu", &[])]), ["cap"]);
        assert_eq!(parts(&[m("a", "cap", &[]), m("b", "gpu", &[]), m("c", "cpu", &[])]), ["none"]);
    }

    #[test]
    fn cheap_things_come_first() {
        let mut a = m("a", "gpu", &["ram", "vram"]);
        a.throttle.gpu_thermal_pct = Some(40.0);
        assert_eq!(parts(&[a, m("b", "gpu", &[]), m("c", "gpu", &[])]), ["cooling", "ram", "vram", "gpu"]);
    }

    #[test]
    fn old_graphics_card_does_not_count() {
        let mut old = m("a", "gpu", &[]);
        old.gpu = Some("GTX".into());
        assert_eq!(advise(&[old, m("b", "gpu", &[]), m("c", "gpu", &[])]).games.len(), 2);
    }
}
