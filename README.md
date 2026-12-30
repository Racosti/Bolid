<img src="src-tauri/icons/128x128%402x.png" alt="Bolid icon" width="112" height="112">

# Bolid

**Find what slows your games on Windows and fix it in one click. Free, open source, no account, no telemetry.**

### [⬇️ Download Bolid for Windows (.exe installer)](https://github.com/Racosti/Bolid/releases/latest/download/Bolid-setup.exe)

Windows 10/11 · [All releases](https://github.com/Racosti/Bolid/releases) · [Project page](https://dubak.tech/bolid/) · *Formerly RigCheck.*

![Bolid window: 4 things are holding this PC back, with a Fix all button](docs/img/okno-en.webp)

Bolid checks whether your Windows PC is ready for gaming and tells you in plain words what is worth improving.

> ⭐ **Did Bolid help? Leave a star.** It's the easiest way to help other gamers find it. You can also [buy me a coffee](https://buymeacoffee.com/dubaktech).

**Bolid changes nothing without your OK.** It checks first and shows a report. Some settings have a "Fix…" button: a window shows the current value and the value after the change, and nothing happens until you click "Apply". Every change goes to "Change history", where you can undo it one by one or with "Undo all".

## Everything Bolid does

The app has nine pages in the left menu. This is all of it, page by page.

| Page | What you can do there |
|---|---|
| **[Check](#check)** | Scan the PC, fix one thing or everything, switch on Game optimization, test the connection, show the widget, copy a forum report |
| **[Games](#games)** | Library, smoothness measurement, after-game report, game server test, bottleneck and parts advice |
| **[Cleanup](#cleanup)** | Remove temporary files and caches |
| **[Startup](#startup)** | Choose what starts with Windows |
| **[Programs](#programs)** | Uninstall programs and find what they left behind |
| **[Disk](#disk)** | See what takes up the space |
| **[PC health](#pc-health)** | Crashes from the last 30 days and a cooling test |
| **[Change history](#change-history)** | Undo one change or all of them |
| **[Settings](#settings)** | Automatic mode, start with Windows, updates |

### Check

The first page runs [24 checks](#the-24-checks) and shows what holds the PC back, with live CPU, GPU and RAM usage next to it.

- **Fix**: a window shows the current value and the value after the change. Nothing happens until you click "Apply".
- **Fix all**: one list with every fix Bolid can make. Untick what you don't want. If something needs your own hands (BIOS, a cable, a driver), the card says so and explains what to do.
- **Game optimization**: one switch for the time you play. High-performance power plan, Game Mode on, background recording off, optimizations for windowed games, higher game priority, and unneeded apps closed (browsers, OneDrive, Spotify and the like). You see the list first and can untick anything. Switching it off restores the settings and starts the closed apps again. Apps get a normal close request, so they will ask about unsaved files. Steam, Epic, EA, Ubisoft and Discord are never closed.
- **Connection test**: ping, ping spikes (jitter) and packet loss to your router and to Cloudflare, Google and Quad9. It tells you whether the problem is your home network or your provider.
- **Load test**: ping while your connection is busy (bufferbloat, the "lag when someone is watching Netflix" problem), with a grade from A+ to F and advice. It uses up to about 500 MB of data and says so before starting.
- **On-screen widget**: a small always-on-top window with CPU, GPU, RAM and video memory usage plus temperatures. Drag it anywhere, it remembers the place. GPU temperature works on NVIDIA cards. Windows doesn't expose CPU and AMD/Intel GPU temperatures without an extra driver, so those show "—".
- **Forum report**: your hardware and check results as text to paste on a forum. No serial numbers or names, and nothing is sent.

### Games

- **Library**: your Steam, Epic and GOG games and the drive each one is on; games on a slow HDD are flagged. Anything else (an emulator, a game without a launcher) you can add yourself.
- **Strong GPU**: on PCs with two graphics cards, such as laptops, choose the fast one for a game. It is the same setting as in Windows, and you can undo it.
- **Measure**: 30 seconds of the running game. You get average FPS, 1% low, longest frame, latency and hitches.
  - *Where the hitches come from*: too little RAM or video memory, loading from disk, shader building, drivers, another program, or a processor or NVIDIA card slowing down.
  - *What limits the game*: the graphics card, the processor or a frame cap, with advice on G-Sync/FreeSync, V-Sync, Reflex and frame limits.
  - *Before and after*: measure with and without Game optimization and Bolid shows the difference, including when there is none. It also notes a new GPU driver or Windows build and running overlays. The last 10 measurements of each game are kept.
  - FPS come from Intel PresentMon (open source, bundled). Windows asks for admin approval, because only admins can read frame data.
- **After the game** (with automatic mode on): how long you played, the highest temperature of an NVIDIA card, whether its memory ran full, whether Windows logged a crash, and whether every setting really went back. Kept only on your PC.
- **Game server**: finds the server of the running game, traces the route, and pings your router, your provider and the server for 60 seconds, so you can see where the lag starts.
- **Bottleneck** (new in 1.2): shows whether the processor or the graphics card holds the other back, at 1080p, 1440p or 4K, for good-looking or fast games.
  - After you measure three different games, your own measurements decide. Before that it is an estimate from published tests, and it says so.
  - It suggests parts that fit your PC (socket, memory type, video memory, a processor that can keep up), from AMD, Intel and NVIDIA, with a careful range of the expected gain and a list of things to check before buying, such as the power supply and BIOS. "Keep what you have" is a normal answer.
  - You can try any other pair of parts and see ready pairs that fit each other. Laptops and unknown parts get no guess. Works offline, no shop links.

### Cleanup

Pick what to remove after seeing the size of each group:

- temporary files (only older than 24 hours), error reports and crash dumps, Windows internet cache
- browser cache: Chrome, Edge, Brave, Opera, Opera GX, Vivaldi, Firefox
- Discord cache and the cache of the Steam browser
- shader cache and the Recycle Bin (both unticked by default)

Passwords, history, cookies and bookmarks stay. Files in use are skipped and links to other folders are never followed. Deleted cache can't be restored, but programs rebuild it themselves, and the app says so before cleaning.

### Startup

Every program that starts with Windows, with a switch. Turning one off works like in Task Manager: the program stays, it just doesn't start. Programs set up "for all users" need admin rights, so they come with a link to Task Manager.

### Programs

Installed programs with size and date, search and sorting. "Uninstall…" runs the program's own uninstaller. Then "Find leftovers" shows folders and registry keys it left behind: ticked folders go to the Recycle Bin, and registry keys are backed up first, so you can put them back.

### Disk

Usage of every drive, plus the largest folders and files over 100 MB in your user folder, with a "Show" button that opens File Explorer. Bolid deletes nothing here.

### PC health

- **Crashes**: game crashes, blue screens, sudden shutdowns, GPU driver resets and hardware errors (WHEA) from the last 30 days, read from the Windows logs, with the most common cause in plain words. Read-only.
- **Cooling**: a 90-second processor load test. Run it now and again in a few months, and Bolid shows whether cooling got worse.

### Change history

Everything Bolid changed and you have not undone yet. Undo one item or use "Undo all". Previous values are in a readable file, `%APPDATA%\Bolid\changes.json`, with a second copy in case it gets damaged and a log in `log.txt` next to it.

### Settings

Everything here is off until you switch it on.

- **Automatic mode**: Game optimization switches on when a game starts and is undone when it closes. You approve the list of steps once, and none of them needs admin approval. While it is on, closing the window leaves Bolid as an icon by the clock (right-click → Quit). If the PC loses power mid-game, the settings go back the next time Bolid starts.
- **Start with Windows**: hidden by the clock, needed only for automatic mode.
- **Updates**: "Check now" asks GitHub for a newer version, or Bolid can check at every start. The installer runs only after you click, and only if its SHA-256 checksum matches the published one.

The app is in English and Polish. It follows your Windows language, and there is an EN/PL switch at the bottom of the left menu.

## The 24 checks

**Fix** means Bolid can change it for you. The rest it explains, and tells you what to do.

| Check | What it tells you | Fix |
|---|---|:---:|
| RAM speed | Whether memory runs at default speed (XMP/EXPO off?) and in dual channel | |
| CPU health | Known issues such as affected Intel 13th/14th gen CPUs or an outdated BIOS for your CPU | |
| Cores for games | Whether games land on the right cores (Ryzen X3D with two chiplets, Intel P- and E-cores) | ✔ |
| RAM in use | How much RAM is used and which programs use the most | ✔ |
| Drives | Whether games are on an SSD and whether a drive is almost full | ✔ |
| Drive health | Whether any drive reports a SMART warning | |
| Games on an SSD | Which games sit on a slow HDD | |
| Laptop power | Whether the laptop is gaming on battery, or the charger can't keep up under load | |
| Windows version | Whether your Windows still gets updates and new graphics drivers | |
| Power plan | Whether Windows limits the CPU with a power-saving plan | ✔ |
| Game Mode | Whether Game Mode is on | ✔ |
| Background recording | Whether Xbox Game Bar keeps recording in the background | ✔ |
| Hardware GPU scheduling | Whether HAGS is on (needed e.g. for frame generation) | ✔ |
| Optimizations for windowed games | Whether Windows lowers latency for borderless windowed games | ✔ |
| Graphics card and display | Driver, and whether a 144 Hz monitor is running at 60 Hz | ✔ |
| Monitor plugged into the GPU | Whether the monitor cable is in the motherboard (the game then runs on weak integrated graphics) | |
| Resizable BAR | Whether a GeForce RTX 30 or newer has it switched on (where to look on AMD and Intel) | |
| Network connection | Cable or Wi-Fi, adapter speed and apps using bandwidth (torrents, cloud sync) | ✔ |
| Mouse acceleration | Whether "Enhance pointer precision" is on | ✔ |
| Memory integrity | The security / performance trade-off explained (no push to turn it off) | |
| Anti-cheat requirements | Secure Boot, TPM, UEFI and VBS status for games like Valorant, CoD or FACEIT, and the 2023 Secure Boot certificates | |
| Background apps | Common apps worth closing before playing | ✔ |
| Running game priority | Whether the game has normal priority; it can be raised to "High" | ✔ |
| Startup programs | How many programs start with Windows | ✔ |

Most fixes change settings of your own account and need no admin rights. Hardware GPU scheduling does: Windows asks for permission, and Bolid creates a system restore point first if System Protection is on. A new refresh rate goes back by itself after 15 seconds unless you confirm the picture is fine.

What Bolid deliberately doesn't do: "registry cleaning" (it doesn't speed anything up and can break things), "RAM cleaning", driver updaters and BIOS changes.

The full list of ideas, split into what works and what is a myth: [docs/FUNKCJE.md](docs/FUNKCJE.md) (in Polish).

## Why you can trust it

- **It shows first, then asks.** Every change is visible before it is applied.
- **Every settings change can be undone.** Previous values are saved (with a second copy in case the file gets damaged), and one button restores the state from before the changes.
- **It sends no data.** No telemetry and no account. Network traffic happens only when you click a network test or check for updates. The update check can also run each time Bolid starts, but only if you switch that on in Settings; it is a plain request to GitHub with no data about you or your PC.
- **No kernel drivers and no BIOS tweaking.**
- **No "+200 FPS" promises.** Every setting comes with an honest description of what it really gives.
- **Open source.** Anyone can check what the app does.

## Download (Windows 10/11)

1. Click **[Download Bolid-setup.exe](https://github.com/Racosti/Bolid/releases/latest/download/Bolid-setup.exe)** (always the latest version) or open the **[Releases](https://github.com/Racosti/Bolid/releases/latest)** page.
2. Run the downloaded file.
3. Windows may show "Windows protected your PC" because the installer doesn't have a paid signature yet. Click **More info → Run anyway**.

The `.msi` file is the same app, handy for admins. A new installer appears in Releases automatically when the version number on the `main` branch changes; a published one is never replaced by itself.

## For developers

The app is written in Rust + [Tauri 2](https://tauri.app). The UI is plain HTML/CSS/JS in `ui/`, the logic is in `src-tauri/src/checks/` (one file per check).

```sh
npm install
npm run dev      # run in development mode (Windows)
npm run build    # build the installer
```

License: MIT.

If Bolid saved you some frustration before a game, [leave a star](https://github.com/Racosti/Bolid), share an idea in [Issues](https://github.com/Racosti/Bolid/issues) or [buy me a coffee](https://buymeacoffee.com/dubaktech). Bolid stays free either way.
