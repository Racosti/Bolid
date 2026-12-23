// Small always-on-top hardware monitor. Reads values from Bolid itself,
// nothing leaves the computer.
const { invoke } = window.__TAURI__.core;

// The user's own choice wins; otherwise the Windows language, like in the main window.
let lang = localStorage.getItem("lang");
if (!lang) invoke("system_language").then((l) => (lang = l)).catch(() => {});

const pct = (v) => (v == null ? "—" : `${Math.round(v)}%`);
const gb = (v) => (v == null ? "—" : `${v.toFixed(1)} GB`);

function temp(id, v) {
  const e = document.getElementById(id);
  e.textContent = v == null ? "—" : `${Math.round(v)}°C`;
  e.className = v == null ? "" : v >= 90 ? "very-hot" : v >= 80 ? "hot" : "";
  // Explain the dash on hover: no driver, no reading.
  const pl = (localStorage.getItem("lang") || lang) === "pl";
  e.title = v == null ? (pl ? "Windows nie udostępnia tej temperatury bez dodatkowego sterownika." : "Windows doesn't expose this temperature without an extra driver.") : "";
}

async function tick() {
  try {
    const s = await invoke("hw_stats");
    document.getElementById("cpu").textContent = pct(s.cpu_pct);
    document.getElementById("gpu").textContent = pct(s.gpu_pct);
    document.getElementById("ram").textContent = pct(s.ram_pct);
    document.getElementById("ram-gb").textContent = `${s.ram_used_gb.toFixed(1)}/${Math.round(s.ram_total_gb)} GB`;
    document.getElementById("vram").textContent = gb(s.vram_used_gb);
    temp("cpu-temp", s.cpu_temp);
    temp("gpu-temp", s.gpu_temp);
  } catch (_) {
    // Keep the last values; try again on the next tick.
  }
}

document.getElementById("close").addEventListener("click", () => invoke("toggle_widget"));
tick();
setInterval(tick, 1500);
