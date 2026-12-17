//! Programs that start automatically with Windows (Run keys).

use super::{t, Category, CheckResult, Status};

const ID: &str = "startup_apps";
const CAT: Category = Category::Programs;

fn title() -> String {
    t("Programy uruchamiane przy starcie", "Startup apps")
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    use winreg::{
        enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
        RegKey,
    };
    let sources = [
        (
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Run",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Run",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run",
        ),
    ];
    let mut names: Vec<String> = vec![];
    for (root, path) in sources {
        if let Ok(key) = RegKey::predef(root).open_subkey(path) {
            names.extend(
                key.enum_values()
                    .filter_map(|v| v.ok())
                    .map(|(name, _)| name),
            );
        }
    }
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    let n = names.len();
    let fixable = n > 10 && !crate::autostart::optional_names().is_empty();
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable,
        fix: None,
        status: if n > 10 { Status::Warn } else { Status::Info },
        found: t(format!("Programów startujących z Windows: {n}"), format!("Apps starting with Windows: {n}")),
        recommendation: if n > 10 {
            t(
                "Sporo programów startuje z systemem. „Napraw” wyłączy te z bezpiecznej listy (chmura, komunikatory, launchery), resztę przejrzysz w zakładce Autostart. Da się to cofnąć.",
                "Quite a few apps start with Windows. \"Fix\" switches off the ones on a safe list (cloud sync, chat, launchers); review the rest on the Startup page. Can be undone.",
            )
        } else {
            super::nothing_to_change()
        },
        details: t(
            "Każdy taki program zajmuje pamięć i procesor przez cały czas, także w trakcie gry. Nie wyłączaj sterowników audio, karty graficznej ani antywirusa.",
            "Each of these apps uses memory and CPU all the time, including while gaming. Don't disable audio or graphics drivers or your antivirus.",
        ),
        items: names,
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::windows_only(ID, title(), CAT)
}
