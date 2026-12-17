# Bolid

**Sprawdź, co spowalnia gry na Twoim PC, i napraw to jednym kliknięciem. Za darmo, bez konta, bez telemetrii.**
*Find what slows your games on Windows and fix it in one click. Free, open source, no account, no telemetry.*

### [⬇️ Pobierz Bolid dla Windows (instalator .exe)](https://github.com/Racosti/Bolid/releases/latest/download/Bolid-setup.exe)

Windows 10/11 · [Wszystkie wersje](https://github.com/Racosti/Bolid/releases) · [Strona projektu](https://dubak.tech/bolid/) · *Dawniej RigCheck (formerly RigCheck).*

![Okno Bolida: 4 rzeczy hamują ten komputer, przycisk Napraw wszystko](docs/img/okno-pl.webp)

Bolid sprawdza, czy Twój komputer z Windows jest gotowy do grania, i mówi
prostym językiem, co warto poprawić.

> ⭐ **Bolid Ci pomógł? Zostaw gwiazdkę.** To najprostszy sposób, żeby inni gracze go znaleźli.
> *Did Bolid help? A star helps other gamers find it.*

**Bolid nic nie zmienia bez Twojej zgody.** Najpierw sprawdza i pokazuje raport. Przy części ustawień jest przycisk „Napraw…”: okno pokazuje wartość teraz i po zmianie, a dopiero po kliknięciu „Zastosuj” coś się zmienia. Każda zmiana trafia do „Historii zmian”, skąd możesz ją cofnąć pojedynczo albo przyciskiem „Cofnij wszystko”.

Co Bolid umie naprawić sam: Tryb gry, nagrywanie w tle, optymalizacje gier w oknie, przyspieszenie myszy, plan zasilania, priorytet uruchomionej gry. Wszystko to są ustawienia Twojego konta, więc nie trzeba uprawnień administratora. Poprzednie wartości są zapisane w czytelnym pliku `%APPDATA%\Bolid\changes.json`, a historia w `log.txt` obok.

Aplikacja działa po polsku i po angielsku. Język wybiera się sam według języka Windows, a przełącznik PL/EN jest na dole menu po lewej.

> **English:** Bolid checks whether your Windows PC is ready for gaming and explains in plain words what to improve. It changes nothing without your OK: every fix shows a before/after preview, saves the old value and can be undone one by one or all at once. The app is available in Polish and English and follows your Windows language.

<details><summary>English screenshot</summary>

![Bolid window in English](docs/img/okno-en.webp)

</details>

## Wygląd

Menu po lewej z diodami jak na płycie głównej (Sprawdzenie, Gry, Czyszczenie, Autostart, Programy, Dysk, Awarie, Historia zmian). Pierwsza strona to dotychczasowy ekran Bolida: wszystkie sprawdzenia z przyciskami „Napraw…”, optymalizacja na czas gry, test połączenia, widget i lista zmian. Każda strona mieści się w oknie; długie listy przewijają się tylko w swoim polu. Pulpit pokazuje najważniejsze liczby: ile rzeczy do poprawy, ile można wyczyścić, ile programów startuje z Windows, ile wolnego miejsca, oraz użycie CPU/GPU/RAM na żywo.

## Porządki (w stylu CCleanera, wersja 0.4)

- **Czyszczenie**: pliki tymczasowe (tylko starsze niż 24 h), raporty błędów i zrzuty awarii, pamięć podręczna Windows, pamięć podręczna przeglądarek (Chrome, Edge, Brave, Opera, Opera GX, Vivaldi, Firefox), Discorda i przeglądarki Steam, pamięć shaderów (domyślnie odznaczona) i Kosz (domyślnie odznaczony). Najpierw widzisz rozmiar każdej grupy, zaznaczasz, co usunąć, i potwierdzasz. Hasła, historia, ciasteczka i zakładki zostają. Pliki w użyciu są pomijane, a skróty/łącza do innych folderów nigdy nie są śledzone. Każde czyszczenie trafia do `log.txt`. Usuniętej pamięci podręcznej nie da się przywrócić, ale programy odtwarzają ją same, i aplikacja mówi to przed czyszczeniem.
- **Autostart**: lista programów startujących z Windows (rejestr i folder Autostart) z przełącznikiem przy każdym. Wyłączenie działa dokładnie jak w Menedżerze zadań (program zostaje, tylko nie startuje), poprzednia wartość jest zapisana i zmianę cofniesz w Historii zmian. Programy „dla wszystkich użytkowników” wymagają administratora, więc są pokazane z odnośnikiem do Menedżera zadań.
- **Programy**: zainstalowane programy z rozmiarem i datą, wyszukiwarka, sortowanie (największe, nazwa, najnowsze). „Odinstaluj…” uruchamia własny deinstalator programu, ten sam, którego używają Ustawienia Windows. Potem „Szukaj resztek” pokazuje foldery i klucze rejestru, które zostały po programie: zaznaczone foldery trafiają do Kosza, a klucze rejestru są najpierw zapisywane w kopii zapasowej (`%APPDATA%\Bolid\backup`) i można je przywrócić w Historii zmian.
- **Dysk**: zajętość każdego dysku i analiza Twojego folderu użytkownika: największe foldery i pliki ponad 100 MB z przyciskiem „Pokaż” w Eksploratorze. Bolid niczego tu nie usuwa.

Czego Bolid świadomie nie robi: „czyszczenia rejestru” (nie przyspiesza komputera, a może coś zepsuć) i „czyszczenia RAM”.

## Nowe w wersji 0.5 (z researchu forów)

- **Gry**: lista gier ze Steam, Epic i GOG z dyskiem, na którym leżą (gry na HDD są oznaczone). W komputerze z dwiema kartami (np. laptop) przycisk „Mocna karta…” ustawia grze kartę o wysokiej wydajności, tak samo jak Ustawienia → System → Ekran → Grafika. Pokazuje, który plik .exe się zmieni, zapisuje poprzednie ustawienie i da się to cofnąć.
- **Pomiar płynności gry**: 30 sekund pomiaru uruchomionej gry: średnie FPS, 1% low, najdłuższa klatka i przycięcia (Intel PresentMon, open source, dołączony do instalatora; Windows pyta o zgodę administratora, bo tylko admin może czytać dane o klatkach). Przy okazji sprawdza, czy procesor zwalnia (licznik Windows) i czy karta NVIDIA zwalnia z gorąca. Zmierz raz bez i raz z Optymalizacją na czas gry, a Bolid uczciwie pokaże różnicę, także gdy jej nie ma.
- **Awarie**: awarie gier, niebieskie ekrany, nagłe wyłączenia, resety sterownika karty i błędy sprzętu (WHEA) z ostatnich 30 dni, odczytane z dzienników Windows, z prostym wyjaśnieniem najczęstszej przyczyny. Tylko odczyt.
- **Test pod obciążeniem** (przy teście połączenia): mierzy ping, gdy łącze jest zajęte pobieraniem i wysyłaniem (tzw. bufferbloat, czyli lagi „gdy ktoś ogląda Netflixa”), i daje ocenę A+–F z radą. Tylko po kliknięciu, zużywa do ok. 500 MB danych (speed.cloudflare.com) i mówi to przed startem.
- **Raport na forum**: przycisk na pierwszej stronie składa sprzęt i wyniki sprawdzeń w tekst do wklejenia na forum. Bez numerów seryjnych i nazw; nic nie jest wysyłane.
- Nowe sprawdzenia: **monitor podłączony do płyty głównej zamiast do karty**, **stan zdrowia dysków** (SMART przez Windows) i **gry na dysku HDD**.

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
| Monitor podłączony do karty | Czy kabel monitora nie jest w płycie głównej (gra wtedy działa na słabej grafice zintegrowanej) |
| Stan zdrowia dysków | Czy któryś dysk nie zgłasza ostrzeżenia SMART |
| Gry na dysku SSD | Które gry leżą na wolnym dysku HDD |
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

1. Kliknij **[Pobierz Bolid-setup.exe](https://github.com/Racosti/Bolid/releases/latest/download/Bolid-setup.exe)** (zawsze najnowsza wersja) albo wejdź w zakładkę **[Releases](https://github.com/Racosti/Bolid/releases/latest)**.
2. Uruchom pobrany plik.
3. Windows może pokazać „System Windows ochronił ten komputer”, bo instalator nie ma jeszcze płatnego podpisu. Kliknij **Więcej informacji → Uruchom mimo to**.

Plik `.msi` to ta sama aplikacja, przydatna dla administratorów. Nowa wersja instalatora pojawia się w Releases sama po każdej zmianie w gałęzi `main` (można też ręcznie: **Actions → Release → Run workflow**).

> **English:** [download Bolid-setup.exe](https://github.com/Racosti/Bolid/releases/latest/download/Bolid-setup.exe) (always the latest version) or browse the **Releases** page. Bolid is Windows-only.

## Dla programistów

Aplikacja jest w Rust + [Tauri 2](https://tauri.app). Interfejs to zwykły HTML/CSS/JS w folderze `ui/`, logika w `src-tauri/src/checks/` (jeden plik na jedno sprawdzenie).

```sh
npm install
npm run dev      # uruchom w trybie deweloperskim (Windows)
npm run build    # zbuduj instalator
```

Licencja: MIT.

Jeśli Bolid oszczędził Ci trochę nerwów przed grą, [zostaw gwiazdkę](https://github.com/Racosti/Bolid) albo zgłoś pomysł w [Issues](https://github.com/Racosti/Bolid/issues).
