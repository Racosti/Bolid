const { invoke } = window.__TAURI__.core;

const UI = {
  pl: {
    tagline: "Sprawdza, czy Twój komputer jest gotowy do grania.",
    run: "Sprawdź ponownie",
    notice: "Ta wersja <strong>niczego nie zmienia</strong> w Twoim systemie. Tylko czyta ustawienia i pokazuje, co warto poprawić.",
    checking: "Sprawdzam…",
    error: "Błąd",
    why: "Dlaczego to ważne?",
    allGood: "Nie znaleziono nic, co wymaga poprawy.",
    found: (n) => `Znaleziono ${n} ${n === 1 ? "rzecz" : "rzeczy"} do poprawy.`,
    status: { ok: "W porządku", warn: "Do poprawy", info: "Informacja", unknown: "Nie sprawdzono" },
    category: { hardware: "Sprzęt", windows: "Windows", graphics: "Grafika", programs: "Programy", security: "Bezpieczeństwo" },
  },
  en: {
    tagline: "Checks whether your PC is ready for gaming.",
    run: "Check again",
    notice: "This version <strong>changes nothing</strong> on your system. It only reads settings and shows what is worth improving.",
    checking: "Checking…",
    error: "Error",
    why: "Why does it matter?",
    allGood: "Nothing needs improving.",
    found: (n) => `Found ${n} ${n === 1 ? "thing" : "things"} to improve.`,
    status: { ok: "Good", warn: "Improve", info: "Info", unknown: "Not checked" },
    category: { hardware: "Hardware", windows: "Windows", graphics: "Graphics", programs: "Apps", security: "Security" },
  },
};

let lang = "en";
let lastResults = null;

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text) e.textContent = text;
  return e;
}

function applyStaticText() {
  const s = UI[lang];
  document.documentElement.lang = lang;
  for (const e of document.querySelectorAll("[data-i18n]")) e.textContent = s[e.dataset.i18n];
  // Only our own fixed strings go through innerHTML, never data from the system.
  for (const e of document.querySelectorAll("[data-i18n-html]")) e.innerHTML = s[e.dataset.i18nHtml];
  for (const b of document.querySelectorAll(".lang-btn")) b.classList.toggle("active", b.dataset.lang === lang);
}

function render(results) {
  const s = UI[lang];
  const main = document.getElementById("results");
  main.replaceChildren();

  const warns = results.filter((r) => r.status === "warn").length;
  document.getElementById("summary").textContent = warns === 0 ? s.allGood : s.found(warns);

  // Warnings first, then the rest.
  const order = { warn: 0, info: 1, ok: 2, unknown: 3 };
  const sorted = [...results].sort((a, b) => order[a.status] - order[b.status]);

  for (const r of sorted) {
    const card = el("article", `card ${r.status}`);
    const head = el("div", "card-head");
    head.append(el("span", "badge", s.status[r.status]), el("h2", null, r.title), el("span", "category", s.category[r.category]));
    card.append(head);
    card.append(el("p", "found", r.found));
    if (r.recommendation) card.append(el("p", "rec", r.recommendation));
    if (r.items.length) {
      const ul = el("ul");
      for (const i of r.items) ul.append(el("li", null, i));
      card.append(ul);
    }
    if (r.details) {
      const d = el("details");
      d.append(el("summary", null, s.why), el("p", null, r.details));
      card.append(d);
    }
    main.append(card);
  }
}

async function run() {
  const btn = document.getElementById("run");
  btn.disabled = true;
  document.getElementById("summary").textContent = UI[lang].checking;
  try {
    lastResults = await invoke("run_checks", { lang });
    render(lastResults);
  } catch (e) {
    document.getElementById("summary").textContent = `${UI[lang].error}: ${e}`;
  } finally {
    btn.disabled = false;
  }
}

async function setLang(newLang) {
  lang = newLang;
  localStorage.setItem("lang", lang);
  applyStaticText();
  await run(); // check texts come from the backend in the chosen language
}

async function init() {
  // User's own choice wins; otherwise follow the Windows language.
  const saved = localStorage.getItem("lang");
  lang = saved || (await invoke("system_language").catch(() => "en"));
  applyStaticText();
  document.getElementById("run").addEventListener("click", run);
  for (const b of document.querySelectorAll(".lang-btn")) b.addEventListener("click", () => setLang(b.dataset.lang));
  run();
}

init();
