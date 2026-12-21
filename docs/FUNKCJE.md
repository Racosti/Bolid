# Co Bolid może robić

Lista oparta na tym, co robią podobne programy (Razer Cortex, Hone, Process Lasso,
GameShift) i na poradnikach z 2026 roku. Podzielona uczciwie: co realnie pomaga, co
jest tylko diagnozą, a czego Bolid nie będzie robić.

Legenda: ✅ jest w aplikacji · 🔜 planowane

## 1. Realnie pomaga

| Funkcja | Status | Ile daje | Ryzyko |
|---|---|---|---|
| Wykrycie RAM bez XMP/EXPO | ✅ wykrywa | Często 5–15% FPS w grach zależnych od CPU | Brak (Bolid tylko informuje, zmiana w BIOS robi użytkownik) |
| Wykrycie pamięci jednokanałowej | ✅ wykrywa | Duże różnice na zintegrowanej grafice | Brak |
| Monitor na 60 Hz zamiast 144 Hz | ✅ wykrywa | Ogromna różnica w płynności | Brak |
| Tryb gry (Game Mode) | ✅ sprawdza i włącza | Mniej przycięć przez aktualizacje w tle | Niskie |
| Sprzętowe planowanie GPU (HAGS) | ✅ sprawdza, 🔜 włącza | Niższe opóźnienia, wymagane do Frame Generation | Niskie, wymaga restartu |
| Plan zasilania | ✅ sprawdza i przełącza | Mała na nowych PC, większa na laptopach i starszych CPU | Niskie (więcej prądu, cieplej) |
| Zamykanie programów w tle | ✅ pokazuje i zamyka za zgodą (Optymalizacja na czas gry) | Zależy od ilości RAM; najwięcej przy 8–16 GB | Niskie, tylko z listy znanych programów |
| Przestarzały sterownik GPU | ✅ pokazuje wersję, 🔜 porównuje z najnowszą | Czasem duża przy nowych grach | Brak |
| Laptop na baterii | ✅ wykrywa | Na baterii CPU i GPU dostają często połowę mocy | Brak |
| Gra na HDD / prawie pełny dysk | ✅ wykrywa | Wolniejsze wczytywanie i przycięcia | Brak |
| Nagrywanie w tle (Xbox Game Bar) | ✅ sprawdza i wyłącza | Trochę mocy GPU i dysku | Niskie |
| Optymalizacje gier w oknie | ✅ sprawdza i włącza | Niższe opóźnienia w oknie bez ramki, Auto HDR, VRR | Niskie |
| Przyspieszenie myszy | ✅ pokazuje i wyłącza | Nie zmienia FPS, ale celowanie jest powtarzalne | Brak |
| Programy startujące z Windows | ✅ pokazuje i wyłącza za zgodą (zakładka Autostart, z cofaniem) | Mniej rzeczy w tle przez cały czas | Niskie |

## 1a. Funkcje w stylu ExitLag (wersja 0.3)

Programy takie jak ExitLag łączą optymalizację sieci i „boost FPS”. Bolid robi własne, uczciwe wersje tego, co da się zrobić bez sterowników i bez cudzych serwerów:

| Funkcja | Status | Ile daje | Ryzyko |
|---|---|---|---|
| Test połączenia (ping, jitter, utrata pakietów, router vs internet) | ✅ | Pokazuje, gdzie jest problem: Wi-Fi czy dostawca | Brak (zwykły ping, tylko po kliknięciu) |
| Kabel czy Wi-Fi, programy zajmujące łącze | ✅ wykrywa | Kabel to najpewniejszy sposób na stabilny ping | Brak |
| Optymalizacja na czas gry (jeden przełącznik) | ✅ | Suma powyższych poprawek + zamknięte programy w tle | Niskie; wszystko wraca po wyłączeniu |
| Wyższy priorytet gry | ✅ | Pomaga, gdy coś w tle obciąża CPU; bez obciążenia niewiele | Niskie; nigdy „czas rzeczywisty” |
| Zajęta RAM i największe programy | ✅ wykrywa | Mniej przycięć, gdy RAM się kończy | Brak |
| Widget z temperaturami i użyciem sprzętu | ✅ | Widać throttling i wąskie gardła w trakcie gry | Brak |

Czego z ExitLag Bolid **nie** robi i dlaczego:

| Pomysł | Dlaczego nie |
|---|---|
| Przekierowanie ruchu przez własne serwery (multi-path) | Wymaga płatnej sieci serwerów i przepuszczania Twojego ruchu przez cudze maszyny. Sprzeczne z zasadą „brak internetu i telemetrii”. |
| „Czyszczenie RAM” | Tylko przenosi dane na dysk; zwykle pogarsza płynność. Zamiast tego pokazujemy, co zajmuje pamięć. |
| Wyłączanie algorytmu Nagle'a, NetworkThrottlingIndex, „TCP Optimizer” | Gry i tak wysyłają pakiety bez opóźnienia; zysk w testach jest w granicach błędu, a zmiany wymagają administratora. |
| Zmiana rozdzielczości zegara systemowego | Na Windows 11 działa inaczej niż kiedyś, efekt niepewny. |

## 1b. Porządki w stylu CCleanera (wersja 0.4)

Na podstawie modułów CCleanera (Health Check, Custom Clean, Uninstall, Startup, Disk Analyzer) i BleachBit, w wersjach, które są bezpieczne i realnie pomagają:

| Funkcja | Status | Ile daje | Ryzyko |
|---|---|---|---|
| Czyszczenie plików tymczasowych, raportów błędów, pamięci podręcznej Windows | ✅ z podglądem rozmiaru | Zwykle od kilkuset MB do kilku GB miejsca | Niskie; tylko pliki starsze niż 24 h w folderach Temp, pliki w użyciu pomijane |
| Pamięć podręczna przeglądarek, Discorda, przeglądarki Steam | ✅ | Często 1–5 GB | Niskie; hasła, historia i ciasteczka zostają |
| Pamięć shaderów GPU | ✅ domyślnie odznaczone | Pomaga tylko przy zacięciach po zmianie sterownika | Pierwsze uruchomienie gier wolniejsze |
| Opróżnianie Kosza | ✅ domyślnie odznaczone | Zależy od Kosza | Nie da się odzyskać plików |
| Menedżer autostartu | ✅ jak w Menedżerze zadań, z cofaniem | Szybszy start, mniej programów w tle | Niskie |
| Lista programów i deinstalator | ✅ uruchamia deinstalator programu | Miejsce na dysku | Decyzja użytkownika |
| Analiza dysku (największe foldery i pliki) | ✅ tylko pokazuje | Widać, co zajmuje miejsce | Brak |

Czego z CCleanera Bolid nie robi: **czyszczenia rejestru** (Microsoft go nie wspiera, brak zysku wydajności, ryzyko uszkodzeń), **„aktualizatora sterowników”** (sterowniki tylko od producenta), **bezpiecznego wymazywania dysków** i **usuwania punktów przywracania**.

## 2. Pomysły na kolejne wersje

Wybrane z researchu (Razer Cortex, Hone, Process Lasso, poradniki Windows Central i Microsoft):

- **Automatyczne wyłączenie optymalizacji po zamknięciu gry** (teraz wyłącza się ją ręcznie).
- **Wykrywanie uruchomionej gry** (Steam, Epic, GOG) i automatyczne włączanie trybu gry.
- **Porównanie sterownika GPU z najnowszym** od NVIDIA/AMD/Intel.
- **Temperatury i throttling** w trakcie gry (wymaga zewnętrznej biblioteki, bez sterownika jądra).
- **Czy gra używa właściwej karty** na laptopach z dwiema kartami.
- **Wyszukiwarka duplikatów plików** i **zadania harmonogramu przy starcie** w zakładce Autostart.
- **Raport do udostępnienia**: zrzut wyników do wklejenia na forum lub Discord, gdy ktoś prosi o pomoc.

## 3. Tylko diagnoza (pokazujemy, nie zmieniamy)

- Temperatury CPU/GPU i throttling (przegrzewanie obniża taktowanie): ✅ widget, temperatura GPU dla kart NVIDIA.
- Czy gra działa na dedykowanej karcie, a nie na zintegrowanej (laptopy).
- Wolne miejsce na dysku i czy gra jest na SSD.
- Integralność pamięci (VBS/HVCI): pokazujemy kompromis, decyzja należy do użytkownika.

## 4. Czego Bolid nie będzie robić

| Pomysł | Dlaczego nie |
|---|---|
| „Czyszczenie rejestru” | Brak realnego zysku, ryzyko uszkodzenia systemu |
| Wyłączanie Windows Defendera i zapory | Niebezpieczne, a zysk minimalny |
| Wyłączanie usług systemowych hurtem | Łamie aktualizacje, drukarki, Bluetooth; trudno to później ustalić |
| Zmiany w BIOS / podkręcanie | Ryzyko niestabilności i utraty gwarancji; tylko wskazówki |
| Sterownik jądra | Psuje zaufanie i bywa blokowany przez anti-cheaty |
| „Optymalizacja” TCP/sieci z przepisów z forów | W większości placebo (szczegóły w sekcji 1a) |

## Jak zapewnić, że zmiany są widoczne i łatwe do cofnięcia

1. ✅ Przed każdą zmianą: okno „Co się zmieni” z dokładną wartością przed i po.
2. ✅ Zapis poprzednich wartości w pliku na dysku użytkownika (czytelny JSON).
3. ✅ Punkt przywracania systemu przed zmianami wymagającymi administratora (np. HAGS).
4. ✅ Lista zmian i przycisk „Cofnij wszystko” na głównym ekranie.
5. ✅ Dziennik zmian z datą i godziną.
6. ✅ Tryb automatyczny (1.0): zmiany włączają się z grą i wracają same po jej zamknięciu.

## Jak zdobyć zaufanie

- Otwarty kod i publiczne wydania budowane przez GitHub Actions (każdy widzi, z czego powstał instalator).
- Podpisany instalator (certyfikat code signing, np. przez SignPath dla projektów open source), żeby Windows SmartScreen nie straszył.
- Brak telemetrii. Internet tylko po kliknięciu: test połączenia i sprawdzenie aktualizacji (przy starcie tylko, jeśli ktoś to włączy).
- Uczciwe opisy: ile daje zmiana i jaki jest koszt.
- Strona z odpowiedzią na pytanie „czy to bezpieczne z anti-cheatem?”.

## Źródła

- [Tier1Settings: Best PC Optimization Tools for Gaming (2026)](https://tier1settings.com/best-pc-optimization-tools-for-gaming/)
- [WindowsForum: Windows 11 gaming tuning guide 2026](https://windowsforum.com/threads/windows-11-gaming-tuning-guide-2026-safe-consistent-performance.401517/)
- [Kingston: Windows 11 PC Performance Features for Gamers](https://www.kingston.com/en/blog/gaming/windows-11-pc-performance-features-for-gamers)
- [GameShift (open source)](https://github.com/lhceist41/GameShift)
- [Microsoft: Optimizations for windowed games](https://support.microsoft.com/topic/3f006843-2c7e-4ed0-9a5e-f9389e535952)
- [Windows Central: 21 tweaks for gaming performance](https://www.windowscentral.com/microsoft/windows-11/my-top-21-ways-to-improve-windows-11-to-increase-gaming-performance-without-hardware-upgrade)
- [Online Tech Tips: FPS, latency and display checks](https://www.online-tech-tips.com/pc-gaming-performance-settings-windows-11-fps)
- [Hone Optimizer](https://www.Github.com/LightMode00/Hone-Optimizer)
