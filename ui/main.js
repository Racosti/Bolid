const { invoke } = window.__TAURI__.core;

const UI = {
  pl: {
    tagline: "Sprawdza, czy Twój komputer jest gotowy do grania.",
    run: "Sprawdź ponownie",
    notice:
      "RigCheck <strong>nic nie zmienia bez Twojej zgody</strong>. Przed każdą zmianą pokazuje, co się zmieni, zapisuje poprzednie ustawienie i pozwala je przywrócić jednym kliknięciem.",
    checking: "Sprawdzam…",
    error: "Błąd",
    why: "Dlaczego to ważne?",
    allGood: "Nie znaleziono nic, co wymaga poprawy.",
    found: (n) => `Znaleziono ${n} ${n === 1 ? "rzecz" : "rzeczy"} do poprawy.`,
    fix: "Napraw…",
    now: "Teraz",
    after: "Po zmianie",
    apply: "Zastosuj",
    cancel: "Anuluj",
    undoHint: "Poprzednie ustawienie zostanie zapisane. Możesz je przywrócić w każdej chwili.",
    changesTitle: "Zmiany wprowadzone przez RigCheck",
    undo: "Cofnij",
    undoAll: "Cofnij wszystko",
    applied: "Zastosowano",
    status: { ok: "W porządku", warn: "Do poprawy", info: "Informacja", unknown: "Nie sprawdzono" },
    category: { hardware: "Sprzęt", windows: "Windows", graphics: "Grafika", programs: "Programy", security: "Bezpieczeństwo" },
  },
  en: {
    tagline: "Checks whether your PC is ready for gaming.",
    run: "Check again",
    notice:
      "RigCheck <strong>changes nothing without your OK</strong>. Before every change it shows what will change, saves the previous setting and lets you restore it with one click.",
    checking: "Checking…",
    error: "Error",
    why: "Why does it matter?",
    allGood: "Nothing needs improving.",
    found: (n) => `Found ${n} ${n === 1 ? "thing" : "things"} to improve.`,
    fix: "Fix…",
    now: "Now",
    after: "After",
    apply: "Apply",
    cancel: "Cancel",
    undoHint: "The previous setting is saved. You can restore it at any time.",
    changesTitle: "Changes made by RigCheck",
    undo: "Undo",
    undoAll: "Undo all",
    applied: "Applied",
    status: { ok: "Good", warn: "Improve", info: "Info", unknown: "Not checked" },
    category: { hardware: "Hardware", windows: "Windows", graphics: "Graphics", programs: "Apps", security: "Security" },
  },
};

let lang = "en";
let busy = false;

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text) e.textContent = text;
  return e;
}

function setSummary(text) {
  document.getElementById("summary").textContent = text;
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
  setSummary(warns === 0 ? s.allGood : s.found(warns));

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
    if (r.fix) {
      const btn = el("button", "fix-btn", s.fix);
      btn.addEventListener("click", () => confirmFix(r));
      card.append(btn);
    }
    if (r.details) {
      const d = el("details");
      d.append(el("summary", null, s.why), el("p", null, r.details));
      card.append(d);
    }
    main.append(card);
  }
}

async function renderChanges() {
  const s = UI[lang];
  const section = document.getElementById("changes");
  const list = document.getElementById("changes-list");
  let changes = [];
  try {
    changes = await invoke("list_changes");
  } catch (e) {
    setSummary(`${s.error}: ${e}`);
  }
  section.hidden = changes.length === 0;
  list.replaceChildren();
  for (const c of changes) {
    const li = el("li");
    const when = new Date(c.applied_at * 1000).toLocaleString(lang);
    const text = el("span", null, `${c.title}: ${c.before} → ${c.after}`);
    const time = el("span", "when", `${s.applied} ${when}`);
    const btn = el("button", "secondary", s.undo);
    btn.addEventListener("click", () => act(() => invoke("revert_fix", { id: c.check_id, lang })));
    li.append(text, time, btn);
    list.append(li);
  }
}

function confirmFix(r) {
  const dlg = document.getElementById("confirm");
  document.getElementById("confirm-title").textContent = r.title;
  document.getElementById("confirm-before").textContent = r.fix.before;
  document.getElementById("confirm-after").textContent = r.fix.after;
  document.getElementById("confirm-note").textContent = r.fix.note;
  const ok = document.getElementById("confirm-ok");
  ok.onclick = () => {
    dlg.close();
    act(() => invoke("apply_fix", { id: r.id, lang }));
  };
  dlg.showModal();
}

// Run an action, then refresh both the checks and the list of changes.
async function act(fn) {
  if (busy) return;
  try {
    await fn();
  } catch (e) {
    setSummary(`${UI[lang].error}: ${e}`);
    await renderChanges();
    return;
  }
  await run();
}

async function run() {
  busy = true;
  const btn = document.getElementById("run");
  btn.disabled = true;
  setSummary(UI[lang].checking);
  try {
    render(await invoke("run_checks", { lang }));
  } catch (e) {
    setSummary(`${UI[lang].error}: ${e}`);
  } finally {
    btn.disabled = false;
    busy = false;
  }
  await renderChanges();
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
  document.getElementById("undo-all").addEventListener("click", () => act(() => invoke("revert_all", { lang })));
  document.getElementById("confirm-cancel").addEventListener("click", () => document.getElementById("confirm").close());
  for (const b of document.querySelectorAll(".lang-btn")) b.addEventListener("click", () => setLang(b.dataset.lang));
  run();
}

init();
