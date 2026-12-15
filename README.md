# RigCheck

### [⬇️ Pobierz RigCheck dla Windows (instalator .exe)](https://github.com/Racosti/RigCheck/releases/latest/download/RigCheck-setup.exe)

Wszystkie wersje: [Releases](https://github.com/Racosti/RigCheck/releases) · Windows 10/11

RigCheck sprawdza, czy Twój komputer z Windows jest gotowy do grania, i mówi
prostym językiem, co warto poprawić.

**RigCheck nic nie zmienia bez Twojej zgody.** Najpierw sprawdza i pokazuje raport. Przy części ustawień jest przycisk „Napraw…”: okno pokazuje wartość teraz i po zmianie, a dopiero po kliknięciu „Zastosuj” coś się zmienia. Każda zmiana trafia do „Historii zmian”, skąd możesz ją cofnąć pojedynczo albo przyciskiem „Cofnij wszystko”.

Co RigCheck umie naprawić sam: Tryb gry, nagrywanie w tle, optymalizacje gier w oknie, przyspieszenie myszy, plan zasilania, priorytet uruchomionej gry. Wszystko to są ustawienia Twojego konta, więc nie trzeba uprawnień administratora. Poprzednie wartości są zapisane w czytelnym pliku `%APPDATA%\RigCheck\changes.json`, a historia w `log.txt` obok.

Aplikacja działa po polsku i po angielsku. Język wybiera się sam według języka Windows, a przełącznik PL/EN jest na dole menu po lewej.

> **English:** RigCheck checks whether your Windows PC is ready for gaming and explains in plain words what to improve. It changes nothing without your OK: every fix shows a before/after preview, saves the old value and can be undone one by one or all at once. The app is available in Polish and English and follows your Windows language.

## Wygląd

Menu po lewej z diodami jak na płycie głównej (Sprawdzenie, Czyszczenie, Autostart, Programy, Dysk, Historia zmian). Pierwsza strona to dotychczasowy ekran RigCheck: wszystkie sprawdzenia z przyciskami „Napraw…”, optymalizacja na czas gry, test połączenia, widget i lista zmian. Każda strona mieści się w oknie; długie listy przewijają się tylko w swoim polu. Pulpit pokazuje najważniejsze liczby: ile rzeczy do poprawy, ile można wyczyścić, ile programów startuje z Windows, ile wolnego miejsca, oraz użycie CPU/GPU/RAM na żywo.

## Porządki (w stylu CCleanera, wersja 0.4)

- **Czyszczenie**: pliki tymczasowe (tylko starsze niż 24 h), raporty błędów i zrzuty awarii, pamięć podręczna Windows, pamięć podręczna przeglądarek (Chrome, Edge, Brave, Opera, Opera GX, Vivaldi, Firefox), Discorda i przeglądarki Steam, pamięć shaderów (domyślnie odznaczona) i Kosz (domyślnie odznaczony). Najpierw widzisz rozmiar każdej grupy, zaznaczasz, co usunąć, i potwierdzasz. Hasła, historia, ciasteczka i zakładki zostają. Pliki w użyciu są pomijane, a skróty/łącza do innych folderów nigdy nie są śledzone. Każde czyszczenie trafia do `log.txt`. Usuniętej pamięci podręcznej nie da się przywrócić, ale programy odtwarzają ją same, i aplikacja mówi to przed czyszczeniem.
- **Autostart**: lista programów startujących z Windows (rejestr i folder Autostart) z przełącznikiem przy każdym. Wyłączenie działa dokładnie jak w Menedżerze zadań (program zostaje, tylko nie startuje), poprzednia wartość jest zapisana i zmianę cofniesz w Historii zmian. Programy „dla wszystkich użytkowników” wymagają administratora, więc są pokazane z odnośnikiem do Menedżera zadań.
- **Programy**: zainstalowane programy z rozmiarem i datą, wyszukiwarka, sortowanie (największe, nazwa, najnowsze). „Odinstaluj…” uruchamia własny deinstalator programu, ten sam, którego używają Ustawienia Windows. Potem „Szukaj resztek” pokazuje foldery i klucze rejestru, które zostały po programie: zaznaczone foldery trafiają do Kosza, a klucze rejestru są najpierw zapisywane w kopii zapasowej (`%APPDATA%\RigCheck\backup`) i można je przywrócić w Historii zmian.
- **Dysk**: zajętość każdego dysku i analiza Twojego folderu użytkownika: największe foldery i pliki ponad 100 MB z przyciskiem „Pokaż” w Eksploratorze. RigCheck niczego tu nie usuwa.

Czego RigCheck świadomie nie robi: „czyszczenia rejestru” (nie przyspiesza komputera, a może coś zepsuć) i „czyszczenia RAM”.

## Narzędzia

- **Optymalizacja na czas gry**: jeden przełącznik, który włącza wszystko, co zwalnia zasoby dla gry (plan wysokiej wydajności, Tryb gry, wyłączone nagrywanie w tle, optymalizacje gier w oknie, wyższy priorytet gry) i zamyka zbędne programy w tle (przeglądarki, OneDrive, Spotify itp.). Przed włączeniem widzisz pełną listę i możesz odznaczyć, co chcesz. Wyłączenie przywraca wszystko, a zamknięte programy uruchamia ponownie. Programy dostają zwykłą prośbę o zamknięcie, więc zapytają o niezapisane pliki. Launchery gier (Steam, Epic, EA, Ubisoft) i Discord nie są zamykane.
- **Test połączenia**: mierzy ping, skoki pingu (jitter) i utratę pakietów do Twojego routera i do dużych serwerów (Cloudflare, Google, Quad9), a potem mówi prostym językiem, gdzie jest problem: w Wi-Fi/sieci domowej czy u dostawcy internetu.
- **Widget na ekranie**: małe okienko zawsze na wierzchu, które możesz przeciągnąć w dowolne miejsce (zapamiętuje pozycję). Pokazuje użycie CPU, GPU, RAM i pamięci karty oraz temperatury. Temperatura karty NVIDIA działa od razu; temperatury procesora i kart AMD/Intel Windows nie udostępnia bez dodatkowego sterownika, więc wtedy widać „—”.

## Co sprawdza

| Sprawdzenie | Co mówi |
|---|---|
| Taktowanie RAM | Czy pamięć działa na domyślnej prędkości (XMP/EXPO wyłączone?) i czy jest w trybie dwukanałowym |
| Plan zasilania | Czy Windows nie ogranicza procesora trybem oszczędzania energii |
| Tryb gry | Czy Game Mode jest włączony |
| Sprzętowe planowanie GPU | Czy HAGS jest włączone (potrzebne m.in. do generowania klatek) |
| Karta graficzna i ekran | Sterownik i czy monitor 144 Hz nie działa na 60 Hz |
| Dyski | Czy gry są na SSD i czy dysk nie jest prawie pełny |
| Zasilanie laptopa | Czy laptop nie gra na baterii |
| Nagrywanie w tle | Czy Xbox Game Bar nie nagrywa ciągle w tle |
| Optymalizacje gier w oknie | Czy Windows obniża opóźnienia gier w oknie bez ramki |
| Przyspieszenie myszy | Czy „Zwiększ precyzję wskaźnika” jest włączone |
| Programy przy starcie | Ile programów startuje razem z Windows |
| Integralność pamięci | Informacja o kompromisie bezpieczeństwo / wydajność (bez nacisku na wyłączanie) |
| Programy w tle | Lista typowych programów, które warto zamknąć przed grą |
| Zajęta pamięć RAM | Ile RAM jest zajęte i które programy zajmują najwięcej |
| Połączenie sieciowe | Kabel czy Wi-Fi, prędkość karty i programy zajmujące łącze (torrenty, chmura) |
| Priorytet uruchomionej gry | Czy gra ma normalny priorytet; można go podnieść do „Wysoki” |

Pełna lista pomysłów, z podziałem na to, co działa, a co jest mitem: [docs/FUNKCJE.md](docs/FUNKCJE.md).

## Dlaczego możesz mu zaufać

- **Najpierw pokazuje, potem pyta.** Każda przyszła zmiana będzie widoczna przed zastosowaniem.
- **Wszystko da się cofnąć.** Poprzednie wartości są zapisywane, a jeden przycisk przywraca stan sprzed zmian.
- **Nie wysyła żadnych danych.** Brak telemetrii i brak konta. Jedyny ruch w sieci to zwykły ping, i to tylko po kliknięciu „Sprawdź połączenie”.
- **Bez sterowników jądra i bez grzebania w BIOS-ie.**
- **Bez obietnic typu „+200 FPS”.** Przy każdym ustawieniu jest uczciwy opis, ile realnie daje.
- **Otwarty kod.** Każdy może sprawdzić, co robi aplikacja.

## Pobieranie (Windows 10/11)

1. Kliknij **[Pobierz RigCheck-setup.exe](https://github.com/Racosti/RigCheck/releases/latest/download/RigCheck-setup.exe)** (zawsze najnowsza wersja) albo wejdź w zakładkę **[Releases](https://github.com/Racosti/RigCheck/releases/latest)**.
2. Uruchom pobrany plik.
3. Windows może pokazać „System Windows ochronił ten komputer”, bo instalator nie ma jeszcze płatnego podpisu. Kliknij **Więcej informacji → Uruchom mimo to**.

Plik `.msi` to ta sama aplikacja, przydatna dla administratorów. Nowa wersja instalatora pojawia się w Releases sama po każdej zmianie w gałęzi `main` (można też ręcznie: **Actions → Release → Run workflow**).

> **English:** [download RigCheck-setup.exe](https://github.com/Racosti/RigCheck/releases/latest/download/RigCheck-setup.exe) (always the latest version) or browse the **Releases** page. RigCheck is Windows-only.

## Dla programistów

Aplikacja jest w Rust + [Tauri 2](https://tauri.app). Interfejs to zwykły HTML/CSS/JS w folderze `ui/`, logika w `src-tauri/src/checks/` (jeden plik na jedno sprawdzenie).

```sh
npm install
npm run dev      # uruchom w trybie deweloperskim (Windows)
npm run build    # zbuduj instalator
```

Licencja: MIT.
