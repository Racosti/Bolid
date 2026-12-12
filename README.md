# RigCheck

RigCheck sprawdza, czy Twój komputer z Windows jest gotowy do grania, i mówi
prostym językiem, co warto poprawić.

**Wersja 0.1 niczego nie zmienia w systemie.** Tylko czyta ustawienia i pokazuje raport.

## Co sprawdza

| Sprawdzenie | Co mówi |
|---|---|
| Taktowanie RAM | Czy pamięć działa na domyślnej prędkości (XMP/EXPO wyłączone?) i czy jest w trybie dwukanałowym |
| Plan zasilania | Czy Windows nie ogranicza procesora trybem oszczędzania energii |
| Tryb gry | Czy Game Mode jest włączony |
| Sprzętowe planowanie GPU | Czy HAGS jest włączone (potrzebne m.in. do generowania klatek) |
| Karta graficzna i ekran | Sterownik i czy monitor 144 Hz nie działa na 60 Hz |
| Integralność pamięci | Informacja o kompromisie bezpieczeństwo / wydajność (bez nacisku na wyłączanie) |
| Programy w tle | Lista typowych programów, które warto zamknąć przed grą |

Pełna lista pomysłów, z podziałem na to, co działa, a co jest mitem: [docs/FUNKCJE.md](docs/FUNKCJE.md).

## Dlaczego możesz mu zaufać

- **Najpierw pokazuje, potem pyta.** Każda przyszła zmiana będzie widoczna przed zastosowaniem.
- **Wszystko da się cofnąć.** Poprzednie wartości są zapisywane, a jeden przycisk przywraca stan sprzed zmian.
- **Nie wysyła żadnych danych.** Brak telemetrii, brak konta, brak internetu.
- **Bez sterowników jądra i bez grzebania w BIOS-ie.**
- **Bez obietnic typu „+200 FPS”.** Przy każdym ustawieniu jest uczciwy opis, ile realnie daje.
- **Otwarty kod.** Każdy może sprawdzić, co robi aplikacja.

## Pobieranie

Każda zmiana w gałęzi `main` buduje instalator w zakładce **Actions → Build → Artifacts → RigCheck-windows**.

## Dla programistów

Aplikacja jest w Rust + [Tauri 2](https://tauri.app). Interfejs to zwykły HTML/CSS/JS w folderze `ui/`, logika w `src-tauri/src/checks/` (jeden plik na jedno sprawdzenie).

```sh
npm install
npm run dev      # uruchom w trybie deweloperskim (Windows)
npm run build    # zbuduj instalator
```

Licencja: MIT.
