//! Known processor/board problems that can damage the CPU or crash games, and
//! whether this PC's BIOS already has the fix. Read-only: RigCheck never
//! updates the BIOS, it only says what to check on the maker's page.

use super::{t, Category, CheckResult, Status};
use crate::cpuinfo::{self, Cpu};

const ID: &str = "cpu_health";
const CAT: Category = Category::Hardware;

fn title() -> String {
    t("Znane usterki procesora i BIOS-u", "Known CPU and BIOS problems")
}

pub fn build(c: &Cpu) -> CheckResult {
    let mut status = Status::Ok;
    let mut found = t("Nie znam problemów dla tego procesora", "No known problems for this processor");
    let mut rec = super::nothing_to_change();
    let mut items = vec![format!("{} · BIOS {} ({})", c.name, c.bios_version, c.bios_date)];
    if let Some(m) = c.microcode {
        items.push(format!("Microcode: 0x{m:X}"));
    }
    if cpuinfo::intel_vmin_affected(&c.name) {
        match c.microcode {
            Some(m) if m >= cpuinfo::INTEL_FIXED_MICROCODE => {
                found = t(format!("Poprawka Intela wgrana (microcode 0x{m:X})"), format!("Intel's fix is installed (microcode 0x{m:X})"));
                rec = t(
                    "Poprawka chroni przed dalszym uszkodzeniem. Jeśli gry nadal się wysypują („out of video memory”, błędy shaderów), procesor mógł już ucierpieć: Intel wydłużył gwarancję tych modeli o 2 lata.",
                    "The fix prevents further damage. If games still crash (\"out of video memory\", shader errors), the CPU may already be affected: Intel extended the warranty for these models by 2 years.",
                );
            }
            m => {
                status = Status::Warn;
                found = t(
                    format!("Stary microcode {}: grozi uszkodzeniem procesora", m.map(|m| format!("0x{m:X}")).unwrap_or_else(|| "?".into())),
                    format!("Old microcode {}: risk of CPU damage", m.map(|m| format!("0x{m:X}")).unwrap_or_else(|| "?".into())),
                );
                rec = t(
                    format!("Zaktualizuj BIOS płyty {} {} ze strony producenta do wersji z microcode 0x12B lub nowszym. RigCheck nie aktualizuje BIOS-u sam.", c.board_maker, c.board_model),
                    format!("Update the BIOS of your {} {} board from the maker's site to a version with microcode 0x12B or newer. RigCheck does not update the BIOS itself.", c.board_maker, c.board_model),
                );
            }
        }
        items.push(t(
            "Procesory Intel 13. i 14. generacji (65 W i więcej) z czasem dostają za wysokie napięcie i zaczynają się wysypywać. Intel naprawił to aktualizacją microcode 0x12B w BIOS.",
            "Intel 13th and 14th gen desktop CPUs (65 W and up) receive too high a voltage over time and start crashing. Intel fixed it with microcode 0x12B in a BIOS update.",
        ));
    } else if cpuinfo::asrock_ryzen9000_old_bios(&c.name, &c.board_maker, &c.bios_version) {
        status = Status::Warn;
        found = t(format!("Stary BIOS {} na płycie ASRock", c.bios_version), format!("Old BIOS {} on an ASRock board", c.bios_version));
        rec = t(
            "Zaktualizuj BIOS do wersji 3.40 lub nowszej ze strony ASRock. W 2025 roku na starszych wersjach zdarzały się spalone procesory Ryzen 9000 (głównie 9800X3D).",
            "Update the BIOS to 3.40 or newer from ASRock's site. In 2025 Ryzen 9000 CPUs (mostly the 9800X3D) burned out on older versions.",
        );
    } else if cpuinfo::ryzen7000x3d_old_bios(&c.name, &c.bios_date) {
        status = Status::Warn;
        found = t(format!("BIOS z {} jest sprzed poprawki napięcia", c.bios_date), format!("BIOS from {} predates the voltage fix", c.bios_date));
        rec = t(
            "Zaktualizuj BIOS do wersji z AGESA 1.0.0.7b lub nowszej. Wcześniej zbyt wysokie napięcie SoC potrafiło spalić procesory Ryzen 7000X3D.",
            "Update the BIOS to a version with AGESA 1.0.0.7b or newer. Before it, too high SoC voltage could burn Ryzen 7000X3D CPUs.",
        );
    }
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: false,
        fix: None,
        status: if c.name.is_empty() { Status::Unknown } else { status },
        found,
        recommendation: rec,
        details: t(
            "RigCheck porównuje model procesora, microcode i wersję BIOS z krótką listą znanych, potwierdzonych przez producentów problemów (Intel 13/14 gen., Ryzen 9000 na ASRock, Ryzen 7000X3D). Aktualizację BIOS robisz sam, według instrukcji producenta płyty.",
            "RigCheck compares the CPU model, microcode and BIOS version with a short list of known problems confirmed by the makers (Intel 13/14th gen, Ryzen 9000 on ASRock, Ryzen 7000X3D). You update the BIOS yourself, following the board maker's instructions.",
        ),
        items,
    }
}

pub fn check() -> CheckResult {
    build(cpuinfo::get())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_old_intel_microcode() {
        crate::i18n::set_language("en");
        let mut c = Cpu { name: "13th Gen Intel(R) Core(TM) i9-13900K".into(), microcode: Some(0x129), board_maker: "ASUS".into(), ..Default::default() };
        assert_eq!(build(&c).status, Status::Warn);
        c.microcode = Some(0x12F);
        assert_eq!(build(&c).status, Status::Ok);
        c.name = "AMD Ryzen 5 5600X".into();
        assert_eq!(build(&c).status, Status::Ok);
        c.name = String::new();
        assert_eq!(build(&c).status, Status::Unknown);
    }
}
