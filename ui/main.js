/* global UI */
const { invoke } = window.__TAURI__.core;

let lang = "en";
const S = () => UI[lang];
const state = {
  page: "home",
  checks: [],
  checkFilter: "all",
  clean: [],
  cleanPicked: null, // Set of ticked group ids; null until the first scan
  startup: [],
  programs: null,
  uninstalled: [], // { id, name } started from RigCheck in this session
  drives: [],
  boost: { active: false, steps: [] },
};
const $ = (id) => document.getElementById(id);

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined && text !== null) e.textContent = text;
  return e;
}

function fmtBytes(n) {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  let v = n || 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  const digits = v >= 100 || i === 0 ? 0 : 1;
  return `${v.toLocaleString(lang, { maximumFractionDigits: digits, minimumFractionDigits: digits })} ${units[i]}`;
}

let toastTimer;
function toast(msg, isErr = false) {
  const t = $("toast");
  t.textContent = msg;
  t.classList.toggle("err", isErr);
  t.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (t.hidden = true), isErr ? 9000 : 5000);
}
const fail = (e) => toast(`${S().error}: ${e}`, true);

// One dialog for every confirmation. Resolves true when the user clicks OK.
function ask({ title, body, note, ok, danger = false }) {
  const dlg = $("ask");
  $("ask-title").textContent = title;
  $("ask-body").replaceChildren(...(body ? [body] : []));
  $("ask-note").textContent = note || "";
  const okBtn = $("ask-ok");
  okBtn.textContent = ok || S().apply;
  okBtn.classList.toggle("danger", danger);
  return new Promise((resolve) => {
    const done = (v) => {
      okBtn.onclick = null;
      $("ask-cancel").onclick = null;
      dlg.onclose = null;
      if (dlg.open) dlg.close();
      resolve(v);
    };
    okBtn.onclick = () => done(true);
    $("ask-cancel").onclick = () => done(false);
    dlg.onclose = () => done(false);
    dlg.showModal();
  });
}

function beforeAfter(before, after) {
  const table = el("table");
  for (const [k, v] of [[S().now, before], [S().after, after]]) {
    const tr = el("tr");
    tr.append(el("th", null, k), el("td", null, v));
    table.append(tr);
  }
  return table;
}

function applyStaticText() {
  document.documentElement.lang = lang;
  for (const e of document.querySelectorAll("[data-i18n]")) {
    const v = S()[e.dataset.i18n];
    if (typeof v === "string") e.textContent = v;
  }
  // Only our own fixed strings go through innerHTML, never data from the system.
  for (const e of document.querySelectorAll("[data-i18n-html]")) e.innerHTML = S()[e.dataset.i18nHtml];
  for (const e of document.querySelectorAll("[data-i18n-title]")) e.title = S()[e.dataset.i18nTitle];
  for (const b of document.querySelectorAll(".lang-btn")) b.classList.toggle("active", b.dataset.lang === lang);
  $("programs-search").placeholder = S().search;
}

/* ---------- Navigation ---------- */

function showPage(name) {
  state.page = name;
  for (const p of document.querySelectorAll(".page")) p.hidden = p.id !== `page-${name}`;
  for (const n of document.querySelectorAll(".nav")) n.classList.toggle("active", n.dataset.page === name);
  if (name === "programs" && state.programs === null) loadPrograms();
  if (name === "disk") loadDrives();
  if (name === "home") pollLive();
}

/* ---------- Checks ---------- */

async function loadChecks() {
  $("checks-summary").textContent = S().checking;
  for (const l of document.querySelectorAll("#qled .led")) l.className = "led busy";
  try {
    state.checks = await invoke("run_checks", { lang });
  } catch (e) {
    fail(e);
  }
  renderChecks();
}

function renderChecks() {
  const s = S();
  const warns = state.checks.filter((r) => r.status === "warn");
  $("checks-summary").textContent = s.found(warns.length);
  $("nav-checks").textContent = warns.length || "";
  renderBoard(warns);

  const order = { warn: 0, info: 1, ok: 2, unknown: 3 };
  const sorted = [...state.checks].sort((a, b) => order[a.status] - order[b.status]);
  const shown = state.checkFilter === "warn" ? sorted.filter((r) => r.status === "warn") : sorted;
  const box = $("results");
  box.replaceChildren(...shown.map(checkCard));
  if (!shown.length) box.append(el("p", "sub", s.noIssues));
}

// The dashboard and the sidebar LEDs: one LED per area, lit amber when a check there needs fixing.
const AREAS = ["hardware", "windows", "graphics", "programs", "network"];
const areaOf = (cat) => (cat === "security" ? "windows" : cat);
const LED_AREA = { hardware: ["hardware", "graphics"], windows: ["windows"], programs: ["programs"], network: ["network"] };

function setDot(id, status) {
  $(`dot-${id}`).className = `dot ${status || ""}`;
}

function renderBoard(warns) {
  const s = S();
  const [strong, rest] = s.headline(warns.length);
  const h = $("headline");
  const em = el("em", null, strong);
  h.replaceChildren(em, document.createTextNode(rest));
  h.classList.toggle("good", warns.length === 0);

  const trace = $("trace");
  trace.replaceChildren();
  for (const a of AREAS) {
    const inArea = state.checks.filter((r) => areaOf(r.category) === a);
    const bad = inArea.filter((r) => r.status === "warn");
    const node = el("button", `node ${bad.length ? "warn" : inArea.length ? "ok" : ""}`);
    const pad = el("span", "pad");
    pad.append(el("i"));
    const sample = inArea.find((r) => r.status === "ok") || inArea[0];
    const summary = bad.length ? s.nodeWarn(bad.length) : sample ? sample.found : "—";
    const r = el("span", "r", summary);
    r.title = summary;
    node.append(pad, el("span", "n", s.area[a]), r);
    node.addEventListener("click", () => {
      state.checkFilter = bad.length ? "warn" : "all";
      for (const x of document.querySelectorAll(".seg-btn")) x.classList.toggle("active", x.dataset.filter === state.checkFilter);
      renderChecks();
      $("checks-summary").scrollIntoView({ behavior: "smooth", block: "start" });
    });
    trace.append(node);
  }

  for (const box of document.querySelectorAll("#qled > div")) {
    const cats = LED_AREA[box.dataset.area];
    const inArea = state.checks.filter((r) => cats.includes(areaOf(r.category)));
    const warn = inArea.some((r) => r.status === "warn");
    box.querySelector(".led").className = `led ${warn ? "warn" : inArea.length ? "ok" : ""}`;
  }
  setDot("home", warns.length ? "warn" : "ok");
}

// One card per check, with the same content as before: what was found, what to do,
// the details, the fix button and "why it matters".
function checkCard(r) {
  const s = S();
  const card = el("article", `check-card ${r.status}`);
  const head = el("div", "check-head");
  head.append(el("span", `dot ${r.status}`), el("h3", null, r.title), el("span", "tag", s.category[r.category]));
  card.append(head, el("p", "found", r.found));
  if (r.recommendation) card.append(el("p", "rec", r.recommendation));
  if (r.items.length) {
    const ul = el("ul");
    for (const i of r.items) ul.append(el("li", null, i));
    card.append(ul);
  }
  if (r.fix) {
    const btn = el("button", "small fix-btn", s.fix);
    btn.addEventListener("click", () => confirmFix(r));
    card.append(btn);
  }
  if (r.details) {
    const d = el("details");
    d.append(el("summary", null, s.whyQ), el("p", null, r.details));
    card.append(d);
  }
  return card;
}

async function confirmFix(r) {
  const ok = await ask({
    title: r.title,
    body: beforeAfter(r.fix.before, r.fix.after),
    note: [r.fix.note, S().undoHint].filter(Boolean).join(" "),
  });
  if (!ok) return;
  try {
    await invoke("apply_fix", { id: r.id, lang });
    toast(S().done);
  } catch (e) {
    fail(e);
  }
  await Promise.all([loadChecks(), loadChanges(), refreshBoost()]);
}

/* ---------- Game optimization ---------- */

async function refreshBoost() {
  const s = S();
  try {
    state.boost = await invoke("boost_state", { lang });
  } catch (e) {
    fail(e);
  }
  const b = state.boost;
  const btn = $("boost-btn");
  $("boost-card").classList.toggle("on", b.active);
  $("boost-title").textContent = s.boostTitle;
  $("boost-status").textContent = b.active ? s.boostOn : b.steps.length ? s.boostOff : s.boostNothing;
  btn.textContent = b.active ? s.boostDisable : s.boostEnable;
  btn.classList.toggle("secondary", b.active);
  btn.disabled = !b.active && b.steps.length === 0;
  $("boost-power").disabled = btn.disabled;
}

async function boostClick() {
  const s = S();
  try {
    if (state.boost.active) {
      await invoke("boost_off", { lang });
      toast(s.undone);
    } else {
      const ul = el("ul");
      for (const st of state.boost.steps) {
        const label = el("label");
        const box = el("input");
        box.type = "checkbox";
        box.checked = true;
        box.value = st.id;
        const text = el("span");
        text.append(el("strong", null, st.title), el("span", "step-detail", `${st.before} → ${st.after}`));
        if (st.note) text.append(el("span", "step-detail", st.note));
        label.append(box, text);
        const li = el("li");
        li.append(label);
        ul.append(li);
      }
      const body = el("div");
      body.append(el("p", "sub", s.boostIntro), ul);
      if (!(await ask({ title: s.boostTitle, body, note: s.boostUndo, ok: s.boostApply }))) return;
      const ids = [...ul.querySelectorAll("input:checked")].map((b) => b.value);
      if (!ids.length) return;
      await invoke("boost_on", { ids, lang });
      toast(s.done);
    }
  } catch (e) {
    fail(e);
  }
  await Promise.all([refreshBoost(), loadChanges(), loadChecks()]);
}

/* ---------- Live meters ---------- */

let liveTimer;
function setMeter(id, pct) {
  const v = pct == null ? null : Math.round(pct);
  const e = $(`v-${id}`);
  e.textContent = v == null ? "—" : `${v}%`;
  e.classList.toggle("warn", v >= 90);
}

async function pollLive() {
  clearTimeout(liveTimer);
  if (state.page !== "home" || document.hidden) return;
  try {
    const h = await invoke("hw_stats");
    setMeter("cpu", h.cpu_pct);
    setMeter("ram", h.ram_pct);
    const pct = h.gpu_pct == null ? "—" : `${Math.round(h.gpu_pct)}%`;
    const temp = h.gpu_temp == null ? null : `${Math.round(h.gpu_temp)}°C`;
    $("v-extra").textContent = S().gpuLine(null, pct, temp);
    $("v-extra").title = h.gpu_name || "";
  } catch {
    // Live readings are a nice-to-have; ignore a missed tick.
  }
  liveTimer = setTimeout(pollLive, 2000);
}

async function refreshWidgetBtn(open) {
  if (open === undefined) open = await invoke("widget_open").catch(() => false);
  $("widget-btn").textContent = open ? S().widgetHide : S().widgetShow;
}

/* ---------- Cleaner ---------- */

async function loadClean() {
  $("clean-go").disabled = true;
  $("clean-go").textContent = S().scanning;
  try {
    state.clean = await invoke("clean_scan", { lang });
  } catch (e) {
    fail(e);
  }
  if (state.cleanPicked === null) state.cleanPicked = new Set(state.clean.filter((c) => c.default_on).map((c) => c.id));
  renderClean();
}

function renderClean() {
  const s = S();
  const list = $("clean-list");
  const max = Math.max(1, ...state.clean.map((c) => c.size));
  list.replaceChildren();
  for (const c of state.clean) {
    const li = el("li");
    const label = el("label", "row-label");
    const box = el("input");
    box.type = "checkbox";
    box.checked = state.cleanPicked.has(c.id);
    box.disabled = c.size === 0;
    box.addEventListener("change", () => {
      if (box.checked) state.cleanPicked.add(c.id);
      else state.cleanPicked.delete(c.id);
      updateCleanTotals();
    });
    const main = el("div", "main");
    main.append(el("div", "title", c.title), el("div", "line wrap", c.note));
    if (c.busy) main.append(el("div", "line wrap", s.cleanBusy(c.busy)));
    label.append(box, main);
    li.append(label);
    const bar = el("div", "size-bar");
    const b = el("span", "bar");
    const fill = el("span");
    fill.style.width = `${(100 * c.size) / max}%`;
    b.append(fill);
    bar.append(b);
    li.append(bar, el("span", "num", fmtBytes(c.size)));
    list.append(li);
  }
  updateCleanTotals();
}

function pickedClean() {
  return state.clean.filter((c) => state.cleanPicked.has(c.id) && c.size > 0);
}

function updateCleanTotals() {
  const s = S();
  const total = state.clean.reduce((a, c) => a + c.size, 0);
  const files = state.clean.reduce((a, c) => a + c.files, 0);
  const picked = pickedClean().reduce((a, c) => a + c.size, 0);
  setDot("clean", total >= 1024 ** 3 ? "warn" : "ok");
  $("nav-clean").textContent = total >= 100 * 1024 * 1024 ? fmtBytes(total) : "";
  const go = $("clean-go");
  go.disabled = picked === 0;
  go.textContent = picked ? s.cleanGo(fmtBytes(picked)) : s.cleanNothing;
}

async function cleanGo() {
  const s = S();
  const picked = pickedClean();
  const ul = el("ul");
  for (const c of picked) {
    const li = el("li");
    li.append(el("strong", null, `${c.title}: ${fmtBytes(c.size)}`));
    ul.append(li);
  }
  if (!(await ask({ title: s.cleanAskTitle, body: ul, note: s.cleanAskNote, ok: s.cleanAskOk, danger: true }))) return;
  $("clean-go").disabled = true;
  $("clean-go").textContent = s.scanning;
  try {
    const r = await invoke("clean_run", { ids: picked.map((c) => c.id), lang });
    const banner = $("clean-result");
    banner.textContent = s.cleanDone(fmtBytes(r.freed), r.deleted, r.skipped);
    banner.hidden = false;
  } catch (e) {
    fail(e);
  }
  await Promise.all([loadClean(), loadDrives()]);
}

/* ---------- Startup ---------- */

async function loadStartup() {
  try {
    state.startup = await invoke("startup_list", { lang });
  } catch (e) {
    fail(e);
  }
  renderStartup();
}

function renderStartup() {
  const s = S();
  const on = state.startup.filter((e) => e.enabled).length;
  const all = state.startup.length;
  $("startup-summary").textContent = s.startupSummary(on, all);
  setDot("startup", on > 10 ? "warn" : "ok");
  $("nav-startup").textContent = on || "";
  const list = $("startup-list");
  list.replaceChildren();
  for (const e of state.startup) {
    const li = el("li");
    const sw = el("label", "switch");
    const box = el("input");
    box.type = "checkbox";
    box.checked = e.enabled;
    box.disabled = !e.can_toggle;
    box.title = e.enabled ? s.startupOn : s.startupOff;
    box.addEventListener("change", () => {
      box.checked = e.enabled; // nothing changes until the user confirms
      toggleStartup(e);
    });
    sw.append(box, el("span"));
    const main = el("div", "main");
    main.append(el("div", "title", e.name), el("div", "line", e.command));
    main.title = e.command;
    li.append(sw, main, el("span", e.can_toggle ? "tag" : "tag warn", e.can_toggle ? e.location : `${e.location} · ${s.needsAdmin}`));
    list.append(li);
  }
  if (!all) list.append(el("li", "empty", s.startupEmpty));
}

async function toggleStartup(e) {
  const s = S();
  const enable = !e.enabled;
  const ok = await ask({
    title: enable ? s.startupAskOn(e.name) : s.startupAskOff(e.name),
    body: beforeAfter(e.enabled ? s.startupOn : s.startupOff, enable ? s.startupOn : s.startupOff),
    note: `${s.startupNote} ${s.undoHint}`,
  });
  if (!ok) return;
  try {
    await invoke("startup_set", { id: e.id, enable, lang });
    toast(s.done);
  } catch (err) {
    fail(err);
  }
  await Promise.all([loadStartup(), loadChanges()]);
}

/* ---------- Programs ---------- */

async function loadPrograms() {
  $("programs-summary").textContent = S().scanning;
  try {
    state.programs = await invoke("programs_list");
  } catch (e) {
    state.programs = [];
    fail(e);
  }
  renderPrograms();
}

function renderPrograms() {
  const s = S();
  const all = state.programs || [];
  const total = all.reduce((a, p) => a + (p.size || 0), 0);
  $("programs-summary").textContent = s.programsSummary(all.length, fmtBytes(total));
  const q = $("programs-search").value.trim().toLowerCase();
  const sort = $("programs-sort").value;
  let shown = all.filter((p) => !q || p.name.toLowerCase().includes(q) || p.publisher.toLowerCase().includes(q));
  shown = [...shown].sort((a, b) => {
    if (sort === "size") return (b.size || 0) - (a.size || 0);
    if (sort === "date") return (b.installed || "").localeCompare(a.installed || "");
    return a.name.localeCompare(b.name, lang);
  });
  const max = Math.max(1, ...all.map((p) => p.size || 0));
  const list = $("programs-list");
  list.replaceChildren();
  for (const p of shown) {
    const li = el("li");
    const main = el("div", "main");
    main.append(el("div", "title", p.name));
    main.append(el("div", "line", [p.publisher, p.version, p.installed].filter(Boolean).join(" · ")));
    const bar = el("div", "size-bar");
    const b = el("span", "bar");
    const fill = el("span");
    fill.style.width = `${(100 * (p.size || 0)) / max}%`;
    b.append(fill);
    bar.append(b);
    const btn = el("button", "secondary small", s.uninstall);
    btn.disabled = !p.can_uninstall;
    btn.addEventListener("click", () => uninstall(p));
    li.append(main, bar, el("span", "num", p.size ? fmtBytes(p.size) : "—"), btn);
    list.append(li);
  }
  if (!shown.length) list.append(el("li", "empty", s.programsEmpty));
}

async function uninstall(p) {
  const s = S();
  const ok = await ask({ title: s.uninstallAsk(p.name), note: s.uninstallNote, ok: s.uninstallOk, danger: true });
  if (!ok) return;
  try {
    await invoke("program_uninstall", { id: p.id, lang });
    toast(s.uninstallStarted);
    state.uninstalled = [...state.uninstalled.filter((u) => u.id !== p.id), { id: p.id, name: p.name }];
    renderLeftoverBar();
  } catch (e) {
    fail(e);
  }
}

// After an uninstall: offer to look for what the program left behind.
function renderLeftoverBar() {
  const s = S();
  const bar = $("leftover-bar");
  bar.hidden = state.uninstalled.length === 0;
  bar.replaceChildren(el("span", null, s.leftoverBar));
  for (const u of state.uninstalled) {
    const btn = el("button", "small", s.leftoverFind(u.name));
    btn.addEventListener("click", () => findLeftovers(u));
    bar.append(btn);
  }
}

async function findLeftovers(u) {
  const s = S();
  let items;
  try {
    items = await invoke("leftovers_scan", { id: u.id, lang });
  } catch (e) {
    fail(e);
    return;
  }
  if (!items.length) {
    toast(s.leftoverNone(u.name));
    state.uninstalled = state.uninstalled.filter((x) => x.id !== u.id);
    renderLeftoverBar();
    return;
  }
  const ul = el("ul");
  for (const i of items) {
    const li = el("li", i.can_remove ? null : "off");
    const label = el("label");
    const box = el("input");
    box.type = "checkbox";
    box.value = i.id;
    box.checked = i.can_remove;
    box.disabled = !i.can_remove;
    const text = el("span");
    const kind = i.kind === "dir" ? s.folder : s.regKey;
    text.append(el("strong", null, `${kind}${i.size ? ` · ${fmtBytes(i.size)}` : ""}`), el("span", "step-detail", i.path), el("span", "step-detail", i.note));
    label.append(box, text);
    li.append(label);
    ul.append(li);
  }
  const ok = await ask({ title: s.leftoverTitle(u.name), body: ul, note: s.leftoverNote, ok: s.leftoverOk, danger: true });
  if (!ok) return;
  const picked = [...ul.querySelectorAll("input:checked")].map((b) => b.value);
  if (!picked.length) return;
  try {
    const r = await invoke("leftovers_remove", { id: u.id, items: picked, lang });
    toast(s.leftoverDone(r.dirs, r.keys) + (r.failed.length ? `\n${s.leftoverFailed(r.failed.join(", "))}` : ""), r.failed.length > 0);
    state.uninstalled = state.uninstalled.filter((x) => x.id !== u.id);
    renderLeftoverBar();
  } catch (e) {
    fail(e);
  }
  await Promise.all([loadChanges(), loadPrograms()]);
}

/* ---------- Disk ---------- */

async function loadDrives() {
  try {
    state.drives = await invoke("drives");
  } catch (e) {
    fail(e);
  }
  const s = S();
  const box = $("drives");
  box.replaceChildren();
  for (const d of state.drives) {
    const card = el("div", "card drive");
    const used = 1 - d.free / d.total;
    const title = el("div", "card-title");
    title.append(el("h2", null, `${d.mount} ${d.name || ""}`.trim()), el("span", "tag", d.kind || ""));
    const bar = el("span", "bar");
    const fill = el("span", used > 0.9 ? "bad" : used > 0.8 ? "warn" : null);
    fill.style.width = `${Math.round(used * 100)}%`;
    bar.append(fill);
    card.append(title, bar, el("span", "sub", s.diskFree(fmtBytes(d.free), fmtBytes(d.total))));
    box.append(card);
  }
  // Sidebar LED: the system drive (or the first one).
  const sys = state.drives.find((d) => /^c:/i.test(d.mount)) || state.drives[0];
  if (sys) setDot("disk", sys.free / sys.total < 0.1 ? "warn" : "ok");
}

function sizedRow(item, max) {
  const li = el("li");
  const main = el("div", "main");
  main.append(el("div", "title", item.name), el("div", "line", item.path));
  main.title = item.path;
  const bar = el("div", "size-bar");
  const b = el("span", "bar");
  const fill = el("span");
  fill.style.width = `${(100 * item.size) / max}%`;
  b.append(fill);
  bar.append(b);
  const btn = el("button", "secondary small", S().show);
  btn.addEventListener("click", () => invoke("reveal", { path: item.path, lang }).catch(fail));
  li.append(main, bar, el("span", "num", fmtBytes(item.size)), btn);
  return li;
}

async function diskScan() {
  const s = S();
  const btn = $("disk-scan");
  btn.disabled = true;
  btn.textContent = s.diskScanning;
  try {
    const u = await invoke("disk_usage");
    const fmax = Math.max(1, ...u.folders.map((f) => f.size));
    $("disk-folders").replaceChildren(...u.folders.map((f) => sizedRow(f, fmax)));
    const max = Math.max(1, ...u.files.map((f) => f.size));
    $("disk-files").replaceChildren(...u.files.map((f) => sizedRow(f, max)));
    if (!u.files.length) $("disk-files").append(el("li", "empty", s.diskNoFiles));
    $("disk-usage").hidden = false;
    if (u.partial) toast(s.diskPartial);
  } catch (e) {
    fail(e);
  } finally {
    btn.disabled = false;
    btn.textContent = s.diskScan;
  }
}

/* ---------- Network ---------- */

async function runNetTest() {
  const s = S();
  const btn = $("net-btn");
  btn.disabled = true;
  btn.textContent = s.netRunning;
  try {
    const res = await invoke("network_test", { lang });
    $("net-verdict").textContent = res.verdict;
    const rows = $("net-rows");
    rows.replaceChildren();
    const ms = (v) => (v == null ? "—" : `${Math.round(v)} ms`);
    for (const r of res.targets) {
      const tr = el("tr");
      tr.append(
        el("td", null, `${r.name} (${r.address})`),
        el("td", null, ms(r.avg_ms)),
        el("td", (r.jitter_ms ?? 0) >= 10 ? "bad" : null, ms(r.jitter_ms)),
        el("td", r.loss_pct >= 2 ? "bad" : null, `${Math.round(r.loss_pct)}%`),
        el("td", null, r.min_ms == null ? "—" : `${r.min_ms}–${r.max_ms} ms`),
      );
      rows.append(tr);
    }
    $("net-result").hidden = false;
  } catch (e) {
    fail(e);
  } finally {
    btn.disabled = false;
    btn.textContent = s.netRun;
  }
}

/* ---------- Change history ---------- */

function changeRow(c) {
  const s = S();
  const li = el("li");
  const main = el("div", "main");
  main.append(el("div", "title", c.title), el("div", "line", `${c.before} → ${c.after}`));
  const when = new Date(c.applied_at * 1000).toLocaleString(lang);
  const btn = el("button", "secondary small", s.undo);
  btn.addEventListener("click", () => undo(() => invoke("revert_fix", { id: c.check_id, lang })));
  li.append(main, el("span", "tag", `${s.applied} ${when}`), btn);
  return li;
}

async function loadChanges() {
  const s = S();
  let changes = [];
  try {
    changes = await invoke("list_changes");
  } catch (e) {
    fail(e);
  }
  const newest = [...changes].reverse();
  $("nav-history").textContent = changes.length || "";
  setDot("history", changes.length ? "info" : "");
  $("undo-all").disabled = changes.length === 0;
  const list = $("changes-list");
  list.replaceChildren(...newest.map(changeRow));
  if (!changes.length) list.append(el("li", "empty", s.changesEmpty));
  // The main page shows the same list, like before, whenever there is anything to undo.
  $("home-changes").hidden = changes.length === 0;
  $("home-changes-list").replaceChildren(...newest.map(changeRow));
}

async function undo(fn) {
  try {
    await fn();
    toast(S().undone);
  } catch (e) {
    fail(e);
  }
  await Promise.all([loadChanges(), loadChecks(), refreshBoost(), loadStartup()]);
}

/* ---------- Window (our own title bar) ---------- */

function setupWindow() {
  const win = window.__TAURI__.window.getCurrentWindow();
  const maxIcon = async () => {
    const max = await win.isMaximized().catch(() => false);
    document.body.classList.toggle("maximized", max);
    $("win-max").title = max ? S().winRestore : S().winMax;
  };
  $("win-min").addEventListener("click", () => win.minimize().catch(fail));
  $("win-max").addEventListener("click", () => win.toggleMaximize().then(maxIcon).catch(fail));
  $("win-close").addEventListener("click", () => win.close().catch(fail));
  win.onResized(maxIcon);
  maxIcon();
}

/* ---------- Start ---------- */

function loadAll() {
  loadChecks();
  loadClean();
  loadStartup();
  loadDrives();
  loadChanges();
  refreshBoost();
  refreshWidgetBtn();
  if (state.programs !== null) loadPrograms();
}

async function setLang(newLang) {
  lang = newLang;
  localStorage.setItem("lang", lang);
  applyStaticText();
  loadAll(); // texts about this PC come from the backend in the chosen language
}

async function init() {
  // The user's own choice wins; otherwise follow the Windows language.
  lang = localStorage.getItem("lang") || (await invoke("system_language").catch(() => "en"));
  applyStaticText();
  setupWindow();

  for (const n of document.querySelectorAll(".nav")) n.addEventListener("click", () => showPage(n.dataset.page));
  for (const t of document.querySelectorAll("[data-go]")) t.addEventListener("click", () => showPage(t.dataset.go));
  for (const b of document.querySelectorAll("[data-open]"))
    b.addEventListener("click", () => invoke("open_windows", { page: b.dataset.open, lang }).catch(fail));
  for (const b of document.querySelectorAll(".lang-btn")) b.addEventListener("click", () => setLang(b.dataset.lang));
  for (const b of document.querySelectorAll(".seg-btn"))
    b.addEventListener("click", () => {
      state.checkFilter = b.dataset.filter;
      for (const x of document.querySelectorAll(".seg-btn")) x.classList.toggle("active", x === b);
      renderChecks();
    });

  $("rescan").addEventListener("click", loadAll);
  $("boost-btn").addEventListener("click", boostClick);
  $("boost-power").addEventListener("click", boostClick);
  $("home-undo-all").addEventListener("click", () => undo(() => invoke("revert_all", { lang })));
  $("widget-btn").addEventListener("click", async () => {
    try {
      await refreshWidgetBtn(await invoke("toggle_widget"));
    } catch (e) {
      fail(e);
    }
  });
  $("clean-scan").addEventListener("click", () => {
    $("clean-result").hidden = true;
    loadClean();
  });
  $("clean-go").addEventListener("click", cleanGo);
  $("programs-search").addEventListener("input", renderPrograms);
  $("programs-sort").addEventListener("change", renderPrograms);
  $("disk-scan").addEventListener("click", diskScan);
  $("net-btn").addEventListener("click", runNetTest);
  $("undo-all").addEventListener("click", () => undo(() => invoke("revert_all", { lang })));
  document.addEventListener("visibilitychange", pollLive);

  showPage("home");
  loadAll();
}

init();
