<img src="src-tauri/icons/128x128%402x.png" alt="Bolid icon" width="112" height="112">

# Bolid

**Find what slows your games on Windows and fix it in one click. Free, open source, no account, no telemetry.**

### [⬇️ Download Bolid for Windows (.exe installer)](https://github.com/Racosti/Bolid/releases/latest/download/Bolid-setup.exe)

Windows 10/11 · [All releases](https://github.com/Racosti/Bolid/releases) · [Project page](https://dubak.tech/bolid/) · *Formerly RigCheck.*

![Bolid window: 4 things are holding this PC back, with a Fix all button](docs/img/okno-en.webp)

Bolid checks whether your Windows PC is ready for gaming and tells you in plain words what is worth improving.

> ⭐ **Did Bolid help? Leave a star.** It's the easiest way to help other gamers find it.

**Bolid changes nothing without your OK.** It checks first and shows a report. Some settings have a "Fix…" button: a window shows the current value and the value after the change, and nothing happens until you click "Apply". Every change goes to "Change history", where you can undo it one by one or with "Undo all".

What Bolid can fix by itself: Game Mode, background recording, optimizations for windowed games, mouse acceleration, power plan, priority of the running game, display refresh rate, hardware-accelerated GPU scheduling, startup apps and background apps. Most of these are settings of your own account and need no admin rights; the few that do (like GPU scheduling) say so and create a system restore point first. Previous values are saved in a readable file, `%APPDATA%\Bolid\changes.json`, with a history in `log.txt` next to it.

The app is available in English and Polish. It follows your Windows language, and there is an EN/PL switch at the bottom of the left menu.

## Look

A left menu with LEDs like on a motherboard (Check, Games, Cleanup, Startup, Programs, Disk, PC health, Change history, Settings). The first page is the classic Bolid screen: all checks with "Fix…" buttons, game optimization, connection test, widget and the list of changes. Every page fits the window; long lists scroll inside their own box. The dashboard shows the key numbers: how many things to fix, how much can be cleaned, how many programs start with Windows, free space, and live CPU/GPU/RAM usage.

## Cleanup (CCleaner-style, since 0.4)

- **Cleanup**: temporary files (only older than 24 h), error reports and crash dumps, Windows cache, browser cache (Chrome, Edge, Brave, Opera, Opera GX, Vivaldi, Firefox), Discord and the Steam browser, shader cache (unticked by default) and the Recycle Bin (unticked by default). You see the size of each group first, tick what to remove and confirm. Passwords, history, cookies and bookmarks stay. Files in use are skipped, and shortcuts/links to other folders are never followed. Every cleanup is written to `log.txt`. Deleted cache can't be restored, but programs rebuild it themselves, and the app says so before cleaning.
- **Startup**: programs that start with Windows (registry and the Startup folder) with a switch for each. Turning one off works exactly like in Task Manager (the program stays, it just doesn't start), the previous value is saved and you can undo it in Change history. Programs "for all users" need admin rights, so they are shown with a link to Task Manager.
- **Programs**: installed programs with size and date, search and sorting (largest, name, newest). "Uninstall…" runs the program's own uninstaller, the same one Windows Settings uses. Then "Find leftovers" shows folders and registry keys the program left behind: ticked folders go to the Recycle Bin, and registry keys are backed up first (`%APPDATA%\Bolid\backup`) and can be restored in Change history.
- **Disk**: usage of every drive and an analysis of your user folder: the largest folders and files over 100 MB, with a "Show" button that opens them in File Explorer. Bolid deletes nothing here.

What Bolid deliberately doesn't do: "registry cleaning" (it doesn't speed anything up and can break things) and "RAM cleaning".

## Games and diagnostics (0.5 and 0.6)

- **Games**: your Steam, Epic and GOG games with the drive they're on (games on an HDD are flagged). On PCs with two GPUs (e.g. laptops), "Strong GPU…" sets the high-performance GPU for a game, the same as Settings → System → Display → Graphics. It shows which .exe will change, saves the previous setting and can be undone.
- **Add a game** (since 1.1): games installed by Epic or GOG in any folder are recognized, and for anything else (an emulator, a game without a launcher) you start it and pick it from the list.
- **After the game** (since 1.1, with automatic mode on): how long you played, the highest graphics card temperature (NVIDIA), whether its memory ran full, whether Windows logged a crash, and every setting Bolid changed with a check that it really went back. If something did not, there is a "Try again" button. Kept only on your PC.
- **Game smoothness measurement**: you get 10 seconds to return to the game, a sound marks the start and the end, then 30 seconds of measuring the running game: average FPS, 1% low, longest frame and stutters (Intel PresentMon, open source, bundled with the installer; Windows asks for admin approval because only admins can read frame data). It also checks whether the CPU is throttling (Windows counter) and whether an NVIDIA card is slowing down from heat, and points at the likely cause of each hitch. Measure once without and once with Game optimization, and Bolid honestly shows the difference, including when there is none.
- **Game server**: finds the server of the running game, traces the route and pings your router, your provider and the server for 60 seconds, so you can see where the lag comes from.
- **Bottleneck** (since 1.2, replaces "What to upgrade"): shows whether the processor or the graphics card holds the other back, at 1080p, 1440p or 4K, for good-looking or fast games. After you measure three different games, your own measurements decide; before that it is an estimate from published tests, and it says so. It suggests parts that fit your PC (socket, memory type, enough video memory, a processor that can keep up), with a careful range of the expected gain and a list of things to check before buying, such as the power supply and BIOS. "Keep what you have" is a normal answer. You can also try any other pair. Laptops and unknown parts get no guess. Works offline, no shop links.
- **PC health**: game crashes, blue screens, sudden shutdowns, GPU driver resets and hardware errors (WHEA) from the last 30 days, read from the Windows logs with a plain explanation of the most common cause. Read-only. Plus a cooling test that compares CPU performance under load with your first run.
- **Load test** (next to the connection test): measures ping while your connection is busy downloading and uploading (bufferbloat, the "lag when someone is watching Netflix" problem) and gives an A+ to F grade with advice. Only when you click; it uses up to about 500 MB of data (speed.cloudflare.com) and says so before starting.
- **Forum report**: a button on the first page puts your hardware and check results into text you can paste on a forum. No serial numbers or names; nothing is sent.

## Tools

- **Automatic mode** (since 1.0, off by default): switches Game optimization on when a game starts and undoes it when the game closes. You approve the list of steps once, in Settings; nothing on it needs admin approval. While it is on, closing the window leaves Bolid as an icon by the clock (right-click → Quit). It can start with Windows, hidden. If the PC loses power mid-game, Bolid puts the settings back the next time it starts.
- **Updates** (since 1.0): Settings → "Check now" asks GitHub for a newer version. The installer is started only after you click and only if its SHA-256 checksum matches the published one.
- **Game optimization**: one switch that turns on everything that frees resources for the game (high-performance power plan, Game Mode, background recording off, optimizations for windowed games, higher game priority) and closes unneeded background apps (browsers, OneDrive, Spotify, etc.). Before turning it on you see the full list and can untick anything. Turning it off restores everything and relaunches the closed apps. Apps get a normal close request, so they will ask about unsaved files. Game launchers (Steam, Epic, EA, Ubisoft) and Discord are never closed.
- **Connection test**: measures ping, ping spikes (jitter) and packet loss to your router and to large servers (Cloudflare, Google, Quad9), then tells you in plain words where the problem is: your Wi-Fi/home network or your internet provider.
- **On-screen widget**: a small always-on-top window you can drag anywhere (it remembers its position). It shows CPU, GPU, RAM and video memory usage plus temperatures. NVIDIA GPU temperature works out of the box; Windows doesn't expose CPU and AMD/Intel GPU temperatures without an extra driver, so those show "—".

## What it checks

| Check | What it tells you |
|---|---|
| RAM speed | Whether memory runs at default speed (XMP/EXPO off?) and in dual channel |
| Power plan | Whether Windows limits the CPU with a power-saving plan |
| Game Mode | Whether Game Mode is on |
| Hardware GPU scheduling | Whether HAGS is on (needed e.g. for frame generation) |
| Graphics card and display | Driver, and whether a 144 Hz monitor is running at 60 Hz |
| Drives | Whether games are on an SSD and whether a drive is almost full |
| Laptop power | Whether the laptop is gaming on battery, or the charger can't keep up under load |
| Windows version | Whether your Windows still gets updates and new graphics drivers |
| Resizable BAR | Whether a GeForce RTX 30 or newer has it switched on (where to look on AMD and Intel) |
| Background recording | Whether Xbox Game Bar keeps recording in the background |
| Optimizations for windowed games | Whether Windows lowers latency for borderless windowed games |
| Mouse acceleration | Whether "Enhance pointer precision" is on |
| Startup programs | How many programs start with Windows |
| Memory integrity | The security / performance trade-off explained (no push to turn it off) |
| Background apps | Common apps worth closing before playing |
| RAM in use | How much RAM is used and which programs use the most |
| Network connection | Cable or Wi-Fi, adapter speed and apps using bandwidth (torrents, cloud sync) |
| Monitor plugged into the GPU | Whether the monitor cable is in the motherboard (the game then runs on weak integrated graphics) |
| Drive health | Whether any drive reports a SMART warning |
| Games on an SSD | Which games sit on a slow HDD |
| Running game priority | Whether the game has normal priority; it can be raised to "High" |
| Anti-cheat requirements | Secure Boot, TPM, UEFI and VBS status for games like Valorant, CoD or FACEIT, and the state of the new 2023 Secure Boot certificates (Bolid never touches the BIOS) |
| CPU health | Known issues such as affected Intel 13th/14th gen CPUs or an outdated BIOS for your CPU |

The full list of ideas, split into what works and what is a myth: [docs/FUNKCJE.md](docs/FUNKCJE.md) (in Polish).

## Why you can trust it

- **It shows first, then asks.** Every change is visible before it is applied.
- **Everything can be undone.** Previous values are saved (with a second copy in case the file gets damaged), and one button restores the state from before the changes.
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

If Bolid saved you some frustration before a game, [leave a star](https://github.com/Racosti/Bolid) or share an idea in [Issues](https://github.com/Racosti/Bolid/issues).
