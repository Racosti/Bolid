# Co RigCheck może robić

Lista oparta na tym, co robią podobne programy (Razer Cortex, Hone, Process Lasso,
GameShift) i na poradnikach z 2026 roku. Podzielona uczciwie: co realnie pomaga, co
jest tylko diagnozą, a czego RigCheck nie będzie robić.

Legenda: ✅ jest w wersji 0.1 (tylko odczyt) · 🔜 planowane z podglądem i cofaniem

## 1. Realnie pomaga

| Funkcja | Status | Ile daje | Ryzyko |
|---|---|---|---|
| Wykrycie RAM bez XMP/EXPO | ✅ wykrywa | Często 5–15% FPS w grach zależnych od CPU | Brak (RigCheck tylko informuje, zmiana w BIOS robi użytkownik) |
| Wykrycie pamięci jednokanałowej | ✅ wykrywa | Duże różnice na zintegrowanej grafice | Brak |
| Monitor na 60 Hz zamiast 144 Hz | ✅ wykrywa | Ogromna różnica w płynności | Brak |
| Tryb gry (Game Mode) | ✅ sprawdza, 🔜 włącza | Mniej przycięć przez aktualizacje w tle | Niskie |
| Sprzętowe planowanie GPU (HAGS) | ✅ sprawdza, 🔜 włącza | Niższe opóźnienia, wymagane do Frame Generation | Niskie, wymaga restartu |
| Plan zasilania | ✅ sprawdza, 🔜 przełącza na czas gry | Mała na nowych PC, większa na laptopach i starszych CPU | Niskie (więcej prądu, cieplej) |
| Zamykanie programów w tle | ✅ pokazuje, 🔜 zamyka za zgodą | Zależy od ilości RAM; najwięcej przy 8–16 GB | Niskie, tylko z listy znanych programów |
| Przestarzały sterownik GPU | ✅ pokazuje wersję, 🔜 porównuje z najnowszą | Czasem duża przy nowych grach | Brak |

## 2. Tylko diagnoza (pokazujemy, nie zmieniamy)

- Temperatury CPU/GPU i throttling (przegrzewanie obniża taktowanie).
- Czy gra działa na dedykowanej karcie, a nie na zintegrowanej (laptopy).
- Wolne miejsce na dysku i czy gra jest na SSD.
- Integralność pamięci (VBS/HVCI): pokazujemy kompromis, decyzja należy do użytkownika.

## 3. Czego RigCheck nie będzie robić

| Pomysł | Dlaczego nie |
|---|---|
| „Czyszczenie rejestru” | Brak realnego zysku, ryzyko uszkodzenia systemu |
| Wyłączanie Windows Defendera i zapory | Niebezpieczne, a zysk minimalny |
| Wyłączanie usług systemowych hurtem | Łamie aktualizacje, drukarki, Bluetooth; trudno to później ustalić |
| Zmiany w BIOS / podkręcanie | Ryzyko niestabilności i utraty gwarancji; tylko wskazówki |
| Sterownik jądra | Psuje zaufanie i bywa blokowany przez anti-cheaty |
| „Optymalizacja” TCP/sieci z przepisów z forów | W większości placebo |

## Jak zapewnić, że zmiany są widoczne i łatwe do cofnięcia (wersja 0.2)

1. Przed każdą zmianą: okno „Co się zmieni” z dokładną wartością przed i po.
2. Zapis poprzednich wartości w pliku na dysku użytkownika (czytelny JSON).
3. Punkt przywracania systemu przed pierwszą zmianą.
4. Przycisk „Cofnij wszystko” na głównym ekranie, zawsze widoczny.
5. Dziennik zmian z datą i godziną.
6. Tryb „tylko na czas gry”: zmiany wracają same po zamknięciu gry.

## Jak zdobyć zaufanie

- Otwarty kod i publiczne wydania budowane przez GitHub Actions (każdy widzi, z czego powstał instalator).
- Podpisany instalator (certyfikat code signing, np. przez SignPath dla projektów open source), żeby Windows SmartScreen nie straszył.
- Brak telemetrii i dostępu do internetu.
- Uczciwe opisy: ile daje zmiana i jaki jest koszt.
- Strona z odpowiedzią na pytanie „czy to bezpieczne z anti-cheatem?”.

## Źródła

- [Tier1Settings: Best PC Optimization Tools for Gaming (2026)](https://tier1settings.com/best-pc-optimization-tools-for-gaming/)
- [WindowsForum: Windows 11 gaming tuning guide 2026](https://windowsforum.com/threads/windows-11-gaming-tuning-guide-2026-safe-consistent-performance.401517/)
- [Kingston: Windows 11 PC Performance Features for Gamers](https://www.kingston.com/en/blog/gaming/windows-11-pc-performance-features-for-gamers)
- [GameShift (open source)](https://github.com/lhceist41/GameShift)
- [Hone Optimizer](https://www.Github.com/LightMode00/Hone-Optimizer)
