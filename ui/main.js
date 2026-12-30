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
  uninstalled: [], // { id, name } started from Bolid in this session
  drives: [],
  boost: { active: false, steps: [] },
  games: null, // { games, gpus, can_choose_gpu }
  crashes: null,
  perf: [], // saved measurements, oldest first
  watch: null, // graphics driver / Windows build now vs. last measurement
  cooling: null, // cooling log
  upgrade: null, // what the saved measurements say about parts
  bottleneck: null, // last bottleneck report
  sessions: [], // after-game reports, newest first
  settings: null, // { version, auto, autorun, check_updates }
  update: null, // last answer about a newer version
  installing: false, // an update is being downloaded
  hidden: false, // started or sent to the tray
  net: null, // last connection test, for the forum report
  load: null, // last loaded (bufferbloat) test, for the forum report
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
// `info`: nothing to confirm, only a button that closes it.
function ask({ title, body, note, ok, cancel, danger = false, info = false }) {
  const dlg = $("ask");
  $("ask-title").textContent = title;
  $("ask-body").replaceChildren(...(body ? [body] : []));
  $("ask-note").textContent = note || "";
  const okBtn = $("ask-ok");
  okBtn.textContent = ok || S().apply;
  $("ask-cancel").textContent = cancel || S().cancel;
  $("ask-cancel").hidden = info;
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
  for (const e of document.querySelectorAll("[data-i18n-label]")) e.setAttribute("aria-label", S()[e.dataset.i18nLabel]);
  $("programs-search").placeholder = S().search;
  setHealthSub();
}

/* ---------- Navigation ---------- */

function showPage(name) {
  state.page = name;
  for (const p of document.querySelectorAll(".page")) p.hidden = p.id !== `page-${name}`;
  for (const n of document.querySelectorAll(".nav")) n.classList.toggle("active", n.dataset.page === name);
  if (name === "programs" && state.programs === null) loadPrograms();
  if (name === "disk") loadDrives();
  if (name === "games" && state.games === null) loadGames();
  if (name === "crashes" && state.crashes === null) loadCrashes();
  if (name === "settings") loadSettings();
  if (name === "home") pollLive();
}

/* ---------- Checks ---------- */

async function loadChecks() {
  $("checks-summary").textContent = S().checking;
  for (const l of document.querySelectorAll("#qled .led")) l.className = "led busy";
  try {
    state.checks = await invoke("run_checks", { lang });
  } catch (e) {
    state.checks = []; // old results would look like fresh ones
    fail(e);
  }
  renderChecks();
}

function renderChecks() {
  const s = S();
  const warns = state.checks.filter((r) => r.status === "warn");
  const unread = state.checks.filter((r) => r.status === "unknown").length;
  const failed = !state.checks.length;
  $("checks-summary").textContent = failed ? s.checksFailed : !warns.length && unread ? s.foundUnread(unread) : s.found(warns.length);
  $("nav-checks").textContent = warns.length || "";
  renderBoard(warns, unread, failed);

  const order = { warn: 0, info: 1, ok: 2, unknown: 3 };
  const sorted = [...state.checks].sort((a, b) => order[a.status] - order[b.status]);
  const shown = state.checkFilter === "warn" ? sorted.filter((r) => r.status === "warn") : sorted;
  renderFixAll();
  const box = $("results");
  box.replaceChildren(...shown.map(checkCard));
  if (!shown.length && !failed) box.append(el("p", "sub", s.noIssues));
}

// The dashboard and the sidebar LEDs: one LED per area, lit amber when a check there needs fixing.
const AREAS = ["hardware", "windows", "graphics", "programs", "network"];
const areaOf = (cat) => (cat === "security" ? "windows" : cat);
const LED_AREA = { hardware: ["hardware", "graphics"], windows: ["windows"], programs: ["programs"], network: ["network"] };

// The part of the PC each area stands for, drawn as a simple outline.
const PART_ICON = {
  hardware: '<svg viewBox="0 0 84 54"><rect x="12" y="4" width="54" height="40" rx="4"/><rect class="fill" x="25" y="14" width="28" height="20" rx="2"/><path d="M18 44v6M28 44v6M38 44v6M48 44v6M58 44v6"/></svg>',
  windows: '<svg viewBox="0 0 84 54"><path class="fill" d="M22 6h18v18H22zM44 6h18v18H44zM22 28h18v18H22zM44 28h18v18H44z"/></svg>',
  graphics: '<svg viewBox="0 0 84 54"><rect x="2" y="8" width="80" height="32" rx="5"/><circle cx="26" cy="24" r="10"/><circle cx="58" cy="24" r="10"/><path d="M10 40v8h28v-8"/></svg>',
  programs: '<svg viewBox="0 0 84 54"><rect x="12" y="4" width="60" height="42" rx="5"/><path d="M12 15h60M22 25h30M22 33h20"/></svg>',
  network: '<svg viewBox="0 0 84 54"><path d="M42 50V30M24 50h36M14 20a40 40 0 0 1 56 0M24 28a26 26 0 0 1 36 0"/></svg>',
};

function setDot(id, status) {
  $(`dot-${id}`).className = `dot ${status || ""}`;
}

// "Fine" only when something was really read: an area where every check failed stays grey.
function areaState(checks) {
  if (checks.some((r) => r.status === "warn")) return "warn";
  return checks.some((r) => r.status !== "unknown") ? "ok" : "";
}

function renderBoard(warns, unread, failed) {
  const s = S();
  const [strong, rest] = failed ? s.headlineFailed : !warns.length && unread ? s.headlineUnread : s.headline(warns.length);
  const h = $("headline");
  const em = el("em", null, strong);
  h.replaceChildren(em, document.createTextNode(rest));
  h.classList.toggle("good", warns.length === 0 && !failed);
  $("trace").closest(".post").classList.toggle("hot", warns.length > 0);

  const trace = $("trace");
  trace.replaceChildren();
  for (const a of AREAS) {
    const inArea = state.checks.filter((r) => areaOf(r.category) === a);
    const bad = inArea.filter((r) => r.status === "warn");
    const node = el("button", `node ${areaState(inArea)}`);
    const pad = el("span", "pad");
    // Our own fixed SVG markup only, never data from the system.
    pad.innerHTML = PART_ICON[a];
    const sample = inArea.find((r) => r.status === "ok") || inArea.find((r) => r.status !== "unknown");
    const summary = bad.length ? s.nodeWarn(bad.length) : sample ? sample.found : inArea.length ? s.nodeUnread : "—";
    const r = el("span", "r", summary);
    r.title = summary;
    node.append(pad, el("span", "n", s.area[a]), r);
    node.addEventListener("click", () => {
      state.checkFilter = bad.length ? "warn" : "all";
      for (const x of document.querySelectorAll(".seg-btn[data-filter]")) x.classList.toggle("active", x.dataset.filter === state.checkFilter);
      renderChecks();
      $("checks-summary").scrollIntoView({ behavior: "smooth", block: "start" });
    });
    trace.append(node);
  }

  for (const box of document.querySelectorAll("#qled > div")) {
    const cats = LED_AREA[box.dataset.area];
    const inArea = state.checks.filter((r) => cats.includes(areaOf(r.category)));
    box.querySelector(".led").className = `led ${areaState(inArea)}`;
  }
  setDot("home", failed ? "" : warns.length ? "warn" : "ok");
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
  const action = fixAction(r);
  if (action) {
    const btn = el("button", "small fix-btn", action.label);
    btn.addEventListener("click", action.run);
    card.append(btn);
  } else if (r.status === "warn") {
    // No button: BIOS, hardware, a cable or a driver. Say so instead of leaving it unclear.
    card.append(el("p", "manual", s.manualFix));
  }
  if (r.details) {
    const d = el("details");
    d.append(el("summary", null, s.whyQ), el("p", null, r.details));
    card.append(d);
  }
  return card;
}

// What the "Fix" button on a card does: an undoable fix from the backend, or
// for a nearly full drive the cleaner's safe groups.
function fixAction(r) {
  const s = S();
  if (r.fix) return { label: r.fix.admin ? s.fixAdmin : s.fix, run: () => confirmFix(r) };
  if (r.id === "storage" && r.status === "warn") return { label: s.freeSpace, run: quickClean };
  if (r.id === "windows_version" && r.status === "warn") return { label: s.openUpdate, run: () => invoke("open_windows", { page: "windows_update", lang }).catch(fail) };
  return null;
}

async function confirmFix(r) {
  const ok = await ask({
    title: r.title,
    body: beforeAfter(r.fix.before, r.fix.after),
    note: [r.fix.note, S().undoHint].filter(Boolean).join(" "),
    ok: S().fixNow,
  });
  if (!ok) return;
  try {
    await invoke("apply_fix", { id: r.id, lang });
    toast(S().done);
  } catch (e) {
    fail(e);
  }
  await confirmDisplay();
  await Promise.all([loadChecks(), loadChanges(), refreshBoost()]);
}

// After a new refresh rate: "keep it?". Without an answer the backend puts the
// old one back after 15 s (the screen may have gone dark), and this closes too.
async function confirmDisplay() {
  if (!(await invoke("display_pending").catch(() => false))) return;
  const s = S();
  const secs = 15;
  const dlg = $("ask");
  const timer = setTimeout(() => dlg.open && dlg.close(), secs * 1000);
  const keep = await ask({
    title: s.displayKeepTitle,
    body: el("p", null, s.displayKeepBody),
    note: s.displayKeepNote(secs),
    ok: s.displayKeep,
    cancel: s.displayBack,
  });
  clearTimeout(timer);
  await invoke("display_answer", { keep, lang }).catch(fail);
}

/* ---------- Fix everything ---------- */

// Cards whose fix Bolid can apply itself. "RAM in use" closes the same apps
// as "Background apps", so it is listed only when that one isn't.
function fixableChecks() {
  const bg = state.checks.some((r) => r.id === "background_apps" && r.fix);
  return state.checks.filter((r) => r.fix && !(r.id === "ram_usage" && bg));
}

const needsSpace = () => state.checks.some((r) => r.id === "storage" && r.status === "warn");

function renderFixAll() {
  const n = fixableChecks().length + (needsSpace() ? 1 : 0);
  const btn = $("fixall-btn");
  btn.hidden = n === 0;
  btn.textContent = S().fixAll(n);
}

// Safe cleaner groups (ticked by default, not in use) from a fresh scan.
async function safeCleanGroups() {
  const groups = await invoke("clean_scan", { lang });
  return groups.filter((c) => c.default_on && c.size > 0);
}

function stepRow(id, title, detail, note, checked) {
  const label = el("label");
  const box = el("input");
  box.type = "checkbox";
  box.checked = checked;
  box.value = id;
  const text = el("span");
  text.append(el("strong", null, title), el("span", "step-detail", detail));
  if (note) text.append(el("span", "step-detail", note));
  label.append(box, text);
  const li = el("li");
  li.append(label);
  return li;
}

async function fixAll() {
  const s = S();
  const list = fixableChecks();
  let clean = [];
  if (needsSpace()) {
    try {
      clean = await safeCleanGroups();
    } catch (e) {
      fail(e);
    }
  }
  const ul = el("ul");
  for (const r of list) {
    const note = [r.fix.admin ? s.adminTag : "", r.fix.note].filter(Boolean).join(" ");
    ul.append(stepRow(r.id, r.title, `${r.fix.before} → ${r.fix.after}`, note, !r.fix.optional));
  }
  const cleanSize = clean.reduce((a, c) => a + c.size, 0);
  if (clean.length) ul.append(stepRow("__clean", s.cleanStep(fmtBytes(cleanSize)), clean.map((c) => c.title).join(", "), s.cleanAskNote, true));
  if (!ul.children.length) return toast(s.fixAllNothing);
  const body = el("div");
  body.append(el("p", "sub", s.fixAllIntro), ul);
  const admin = list.some((r) => r.fix.admin);
  const note = [s.fixAllUndo, admin ? s.fixAllAdmin : ""].filter(Boolean).join(" ");
  if (!(await ask({ title: s.fixAllTitle, body, note, ok: s.fixAllOk }))) return;
  const ids = [...ul.querySelectorAll("input:checked")].map((b) => b.value);
  if (!ids.length) return;
  const btn = $("fixall-btn");
  btn.disabled = true;
  btn.textContent = s.fixing;
  const errors = [];
  let done = 0;
  try {
    const fixIds = ids.filter((id) => id !== "__clean");
    if (fixIds.length) {
      const r = await invoke("apply_fixes", { ids: fixIds, lang });
      done += r.done.length;
      errors.push(...r.errors);
      // Before the cleanup: the question about the screen waits only 15 s.
      await confirmDisplay();
    }
    if (ids.includes("__clean")) {
      const r = await invoke("clean_run", { ids: clean.map((c) => c.id), lang });
      done += 1;
      toast(s.cleanDone(fmtBytes(r.freed), r.deleted, r.skipped));
    }
  } catch (e) {
    errors.push(String(e));
    await confirmDisplay();
  }
  btn.disabled = false;
  if (errors.length) fail(`${s.fixAllPartial(done)}\n${errors.join("\n")}`);
  else toast(s.fixAllDone(done));
  await Promise.all([loadChecks(), loadChanges(), refreshBoost(), loadClean(), loadStartup(), loadDrives()]);
}

// "Free up space" on the drives card: the cleaner's safe groups in one go.
async function quickClean() {
  const s = S();
  let groups;
  try {
    groups = await safeCleanGroups();
  } catch (e) {
    return fail(e);
  }
  if (!groups.length) {
    toast(s.cleanNothingQuick);
    return showPage("disk");
  }
  const ul = el("ul");
  for (const c of groups) ul.append(el("li", null, `${c.title}: ${fmtBytes(c.size)}`));
  if (!(await ask({ title: s.cleanAskTitle, body: ul, note: s.cleanAskNote, ok: s.cleanAskOk, danger: true }))) return;
  try {
    const r = await invoke("clean_run", { ids: groups.map((c) => c.id), lang });
    toast(s.cleanDone(fmtBytes(r.freed), r.deleted, r.skipped));
  } catch (e) {
    fail(e);
  }
  await Promise.all([loadChecks(), loadClean(), loadDrives()]);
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
  $("boost-status").textContent = b.active ? (state.settings?.auto.game ? s.autoPlaying(state.settings.auto.game) : s.boostOn) : b.steps.length ? s.boostOff : s.boostNothing;
  btn.textContent = b.active ? s.boostDisable : s.boostEnable;
  btn.classList.toggle("secondary", b.active);
  btn.disabled = !b.active && b.steps.length === 0;
  $("boost-power").disabled = btn.disabled;
  renderSessions();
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
        ul.append(stepRow(st.id, st.title, `${st.before} → ${st.after}`, st.note, st.default_on));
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
  await loadSettings();
  await Promise.all([refreshBoost(), loadChanges(), loadChecks()]);
}

/* ---------- After the game ---------- */

async function loadSessions() {
  state.sessions = await invoke("sessions_list").catch(() => []);
  renderSessions();
}

const failedSteps = (r) => r.steps.filter((x) => x.outcome === "failed");
const vramMinutes = (r) => Math.round(r.peaks.vram_full_secs / 60);

function playedText(r) {
  const s = S();
  const min = Math.floor(r.played / 60);
  const d = s.duration(Math.floor(min / 60), min % 60);
  return r.end === "closed" ? d : s.afterAtLeast(d);
}

const clock = (secs) => new Date(secs * 1000).toLocaleTimeString(lang, { hour: "2-digit", minute: "2-digit" });

// The one thing worth saying first: an undo that failed, a crash, full memory, or that all is well.
function sessionNews(r) {
  const s = S();
  const failed = failedSteps(r);
  if (failed.length) return { warn: true, text: s.afterFailed(failed.map((x) => x.change.title).join(", ")) };
  if (r.crash) return { warn: true, text: s.afterCrashAt(r.crash.title, clock(r.crash.time)) };
  if (vramMinutes(r) >= 1) return { warn: true, text: s.afterVram(vramMinutes(r)) };
  const closed = r.steps.flatMap((x) => x.apps || []);
  if (closed.length) return { warn: true, text: s.afterClosed(closed.join(", ")) };
  const odd = r.steps.filter((x) => x.outcome === "unsure" || x.outcome === "closed");
  if (odd.length) return { warn: true, text: s.afterUnsure(odd.map((x) => x.change.title).join(", ")) };
  if (!r.steps.length) return { warn: false, text: "" };
  const n = (o) => r.steps.filter((x) => x.outcome === o).length;
  return { warn: false, text: s.afterSteps(r.steps.length, n("back"), n("ended")) };
}

function renderSessions() {
  const s = S();
  const last = state.sessions[0];
  const auto = state.settings?.auto;
  // While a game runs, its own settings are on and nothing can be retried.
  const playing = !!auto?.game;
  const failed = state.sessions.some((r) => failedSteps(r).length > 0);
  setDot("tab-after", failed ? "warn" : "");

  // First page: one line about the last game, or the offer to automate it.
  const box = $("last-game");
  box.replaceChildren();
  if (last && !playing && (failed || !state.boost.active)) {
    const news = sessionNews(last);
    const p = el("p", "sub small");
    p.append(el("strong", null, `${s.lastGame}: `), `${last.name}, ${playedText(last)}. `, el("span", news.warn ? "warn" : null, news.text));
    const more = el("button", "link small", s.lastDetails);
    more.addEventListener("click", () => showSession(last));
    box.append(p, more);
    if (failed) box.append(retryButton());
  }
  if (auto && !auto.on) {
    const offer = el("button", "link small", s.autoOffer);
    offer.addEventListener("click", editAuto);
    box.append(offer);
  }
  box.hidden = !box.children.length;

  const list = $("after-list");
  list.replaceChildren();
  for (const r of state.sessions) {
    const li = el("li");
    const main = el("div", "main");
    const news = sessionNews(r);
    main.append(el("div", "title", r.name), el("div", "line wrap", news.text || s.afterNoSteps));
    const btn = el("button", "secondary small", s.lastDetails);
    btn.addEventListener("click", () => showSession(r));
    if (failedSteps(r).length && !playing) main.append(retryButton());
    li.append(el("span", `led ${news.warn ? "warn" : r.log_read ? "ok" : ""}`), main, el("span", "tag", playedText(r)), el("span", "tag", new Date(r.start * 1000).toLocaleString(lang, { dateStyle: "short", timeStyle: "short" })), btn);
    list.append(li);
  }
  $("after-clear").hidden = !state.sessions.length;
  if (!state.sessions.length) {
    const li = el("li", "empty");
    li.append(el("span", null, auto && !auto.on ? s.afterEmptyOff : s.afterEmpty));
    if (auto && !auto.on) {
      const btn = el("button", "small", s.afterTurnOn);
      btn.addEventListener("click", editAuto);
      li.append(btn);
    }
    list.append(li);
  }
}

function retryButton() {
  const btn = el("button", "small", S().afterRetry);
  btn.addEventListener("click", retrySession);
  return btn;
}

async function retrySession() {
  try {
    await invoke("session_retry", { lang });
  } catch (e) {
    fail(e);
  }
  await loadSettings();
  await Promise.all([loadSessions(), loadChanges(), refreshBoost()]);
  const good = ["back", "ended", "left", "by_hand"];
  if (state.sessions[0]?.steps.every((x) => good.includes(x.outcome))) toast(S().afterRetryOk);
}

async function showSession(r) {
  const s = S();
  const gb = (v) => v.toLocaleString(lang, { maximumFractionDigits: 1 });
  const p = r.peaks;
  const body = el("div");
  const facts = el("ul");
  const fact = (text, note) => {
    const li = el("li", null, text);
    if (note) li.append(el("span", "step-detail", note));
    facts.append(li);
  };
  fact(`${new Date(r.start * 1000).toLocaleString(lang, { dateStyle: "long", timeStyle: "short" })}, ${playedText(r)}`, s.afterEnd[r.end]);
  if (r.crash) fact(s.afterCrashAt(r.crash.title, clock(r.crash.time)), r.crash.detail);
  else fact(r.log_read ? s.afterNoCrash : s.afterLogUnread);
  fact(p.gpu_temp == null ? s.afterTempNone : s.afterTemp(Math.round(p.gpu_temp)));
  if (vramMinutes(r) >= 1) fact(s.afterVram(vramMinutes(r)), s.afterVramTip);
  else fact(p.vram_gb == null ? s.afterVramNone : s.afterVramOk(gb(p.vram_gb), gb(p.vram_total_gb)));
  if (p.ram_pct != null) fact(s.afterRam(Math.round(p.ram_pct)));
  body.append(facts);
  if (r.steps.length) {
    const ul = el("ul");
    for (const x of r.steps) {
      const li = el("li");
      li.append(el("strong", null, x.change.title), el("span", `step-detail${["failed", "unsure", "closed"].includes(x.outcome) ? " warn" : ""}`, [s.outcome[x.outcome] || "—", (x.apps || []).join(", ")].filter(Boolean).join(": ")));
      ul.append(li);
    }
    body.append(el("h3", "step-head", s.afterStepsTitle), ul);
  } else body.append(el("p", "sub", s.afterNoSteps));
  await ask({ title: r.name, body, ok: s.close, info: true });
}

async function clearSessions() {
  const s = S();
  if (!(await ask({ title: s.afterClearAsk, note: s.afterClearNote, ok: s.afterClearOk, danger: true }))) return;
  await invoke("sessions_clear").catch(fail);
  await loadSessions();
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
  if (state.page !== "home" || document.hidden || state.hidden) return;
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
  // The sidebar shows what "Clean selected" would free, so the two numbers
  // match (the Recycle Bin and other opt-in groups count only when ticked).
  setDot("clean", picked >= 1024 ** 3 ? "warn" : "ok");
  $("nav-clean").textContent = picked >= 100 * 1024 * 1024 ? fmtBytes(picked) : "";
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
    box.checked = i.can_remove && i.default_on;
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

/* ---------- Games ---------- */

async function loadGames() {
  const s = S();
  $("games-summary").textContent = s.scanning;
  try {
    state.games = await invoke("games_list", { lang });
  } catch (e) {
    state.games = { games: [], gpus: [], can_choose_gpu: false };
    fail(e);
  }
  renderGames();
  loadPerfHistory();
}

function renderGames() {
  const s = S();
  const g = state.games || { games: [], gpus: [], can_choose_gpu: false };
  const hdd = g.games.filter((x) => x.drive === "HDD").length;
  $("games-summary").textContent = s.gamesSummary(g.games.length, hdd);
  $("nav-games").textContent = hdd || "";
  renderGamesDot();
  const list = $("games-list");
  list.replaceChildren();
  for (const x of g.games) {
    const li = el("li");
    const main = el("div", "main");
    main.append(el("div", "title", x.name), el("div", "line", `${x.launcher === "own" ? s.gameOwn : x.launcher} · ${x.path}`));
    main.title = x.path;
    li.append(main);
    if (x.drive) li.append(el("span", x.drive === "HDD" ? "tag warn" : "tag", x.drive === "HDD" ? s.hddTag : x.drive));
    li.append(el("span", "num", x.size ? fmtBytes(x.size) : "—"));
    if (!g.can_choose_gpu) {
      // One graphics card: there is nothing to choose.
    } else if (x.changed) {
      const btn = el("button", "secondary small", s.gpuRestore);
      btn.addEventListener("click", () => undo(() => invoke("revert_fix", { id: `gpu_pref:${x.id}`, lang })));
      li.append(btn);
    } else if (x.gpu_pref === 2) {
      li.append(el("span", "tag ok", s.gpuIsHigh));
    } else {
      const btn = el("button", "small", s.gpuHigh);
      btn.addEventListener("click", () => setGameGpu(x));
      li.append(btn);
    }
    if (x.launcher === "own") {
      const btn = el("button", "secondary small", s.gameForget);
      btn.addEventListener("click", async () => {
        await invoke("game_forget", { id: x.id }).catch(fail);
        await loadGames();
      });
      li.append(btn);
    }
    list.append(li);
  }
  if (!g.games.length) list.append(el("li", "empty", s.gamesEmpty));
}

// A game no launcher knows about: the user picks its running program.
async function addGame() {
  const s = S();
  const found = await invoke("game_candidates").catch(() => []);
  if (!found.length) return toast(s.gameAddNone, true);
  const ul = el("ul");
  for (const [path, name] of found) {
    const row = stepRow(path, name, path, "", false);
    const box = row.querySelector("input");
    box.type = "radio";
    box.name = "game";
    ul.append(row);
  }
  const body = el("div");
  body.append(el("p", "sub", s.gameAddIntro), ul);
  if (!(await ask({ title: s.gameAddTitle, body, note: s.gameAddNote, ok: s.gameAddOk }))) return;
  const picked = ul.querySelector("input:checked");
  if (!picked) return;
  try {
    await invoke("game_add", { path: picked.value, lang });
    toast(s.gameAdded(found.find((f) => f[0] === picked.value)[1]));
  } catch (e) {
    fail(e);
  }
  await loadGames();
}

function renderGamesDot() {
  const g = state.games || { games: [] };
  const hdd = g.games.some((x) => x.drive === "HDD");
  const w = state.watch;
  const changed = w && (w.driver_changed || w.os_changed);
  setDot("games", hdd || changed ? "warn" : g.games.length ? "ok" : "");
}

async function setGameGpu(x) {
  const s = S();
  let p;
  try {
    p = await invoke("game_gpu_preview", { id: x.id, lang });
  } catch (e) {
    fail(e);
    return;
  }
  const ok = await ask({ title: s.gpuAskTitle(x.name), body: beforeAfter(p.before, p.after), note: `${s.gpuAskNote(p.exe)} ${s.undoHint}` });
  if (!ok) return;
  try {
    await invoke("game_gpu_set", { id: x.id, lang });
    toast(s.done);
  } catch (e) {
    fail(e);
  }
  await Promise.all([loadGames(), loadChanges()]);
}

/* ---------- Tabs inside a page ---------- */

const tabs = { games: "library", health: "crashes" };

function showTab(group, tab) {
  tabs[group] = tab;
  for (const b of document.querySelectorAll(`[data-tabs="${group}"] .seg-btn`)) b.classList.toggle("active", b.dataset.tab === tab);
  for (const p of document.querySelectorAll(`[data-panel^="${group}:"]`)) p.hidden = p.dataset.panel !== `${group}:${tab}`;
  if (group === "games" && tab === "after") loadSessions();
  if (group === "games" && tab === "perf") loadDriverWatch();
  if (group === "games" && tab === "upgrade") loadUpgrade();
  if (group === "health") {
    $("crashes-scan").hidden = tab !== "crashes";
    setHealthSub();
    if (tab === "cooling" && state.cooling === null) loadCooling();
  }
}

function setHealthSub() {
  $("health-sub").textContent = tabs.health === "cooling" ? S().coolSub : S().crashesSub;
}

/* ---------- Smoothness measurement ---------- */

async function loadPerfHistory() {
  try {
    state.perf = await invoke("perf_history");
  } catch {
    state.perf = [];
  }
  renderPerf();
}

const fmt0 = (v) => (v == null ? "—" : Math.round(v).toLocaleString(lang));

function readout(label, value, warn) {
  const d = el("div", `readout${warn ? " warn" : ""}`);
  d.append(el("b", null, value), el("span", null, label));
  return d;
}

// A list with one LED per line: amber = something to act on, green = fine.
function ledList(id, items, empty) {
  const ul = $(id);
  ul.replaceChildren();
  for (const it of items) {
    const li = el("li");
    li.append(el("span", `led ${it.warn ? "warn" : "ok"}`), el("span", null, it.text));
    ul.append(li);
  }
  if (!items.length && empty) ul.append(el("li", "empty", empty));
}

// What differs between two measurements of the same game (for an honest A/B).
function differences(a, b) {
  const s = S();
  const out = [];
  if (a.boost !== b.boost) out.push(s.diffBoost(b.boost));
  if (a.driver && b.driver && a.driver !== b.driver) out.push(s.diffDriver(a.driver, b.driver));
  if (a.os_build && b.os_build && a.os_build !== b.os_build) out.push(s.diffOs(a.os_build, b.os_build));
  const ao = a.overlays || [];
  const bo = b.overlays || [];
  const added = bo.filter((x) => !ao.includes(x));
  const removed = ao.filter((x) => !bo.includes(x));
  if (added.length || removed.length) out.push(s.diffOverlays(added, removed));
  return out;
}

function renderPerf() {
  const s = S();
  const m = state.perf[state.perf.length - 1];
  $("perf-body").hidden = !m;
  $("perf-detail").hidden = !m;
  $("perf-list-btn").hidden = state.perf.length < 2;
  if (!m) return;
  const f = m.fps;
  const th = m.throttle;
  $("perf-readouts").replaceChildren(
    readout(s.perfAvg, f ? fmt0(f.avg_fps) : "—"),
    readout(s.perfLow, f ? fmt0(f.low1_fps) : "—", f && f.low1_fps < f.avg_fps * 0.5),
    readout(s.perfStutter, f ? fmt0(f.stutters) : "—", f && f.stutters > 10),
    readout(s.perfLatency, m.latency_ms == null ? "—" : `${fmt0(m.latency_ms)} ms`),
    readout(s.perfBound, m.bound ? s.bound[m.bound] : "—"),
    readout(s.perfCpu, th.cpu_min_limit == null ? "—" : `${fmt0(th.cpu_limited_pct)}%`, th.cpu_limited_pct >= 20),
    readout(s.perfGpu, th.gpu_thermal_pct == null ? "—" : `${fmt0(th.gpu_thermal_pct)}%`, th.gpu_thermal_pct >= 10),
  );
  const when = new Date(m.at * 1000).toLocaleString(lang);
  const meta = [s.perfLast(m.game, when, m.boost)];
  if (m.driver) meta.push(s.perfDriver(m.driver));
  if ((m.overlays || []).length) meta.push(s.perfOverlays(m.overlays.join(", ")));
  if (m.latency_kind) meta.push(s.latencyKind(m.latency_kind));
  $("perf-meta").textContent = meta.join(" · ");

  const causes = (m.causes || []).map((c) => ({ text: c, warn: true }));
  ledList("perf-causes", causes, f ? (f.stutters ? s.causesNone : s.noStutters) : s.causesNoFps);
  const advice = [...(m.advice || []).map((a) => ({ text: a, warn: true })), ...m.notes.map((n) => ({ text: n, warn: false }))];
  ledList("perf-advice", advice);

  // Honest before/after: the previous measurement of the same game, and what changed in between.
  const prev = [...state.perf].slice(0, -1).reverse().find((x) => x.game === m.game && x.fps && !x.unfocused);
  let text = "";
  if (m.unfocused) text = s.perfNoCompare;
  else if (f && prev) {
    const diff = (100 * (f.low1_fps - prev.fps.low1_fps)) / prev.fps.low1_fps;
    const changed = differences(prev, m);
    text = s.perfVsPrev(fmt0(prev.fps.avg_fps), fmt0(prev.fps.low1_fps), fmt0(f.avg_fps), fmt0(f.low1_fps), Math.round(diff));
    text += " " + (changed.length ? s.perfChanged(changed.join("; ")) : s.perfNothingChanged);
    if (Math.abs(diff) < 5) text += " " + s.perfSame;
    else if (diff < 0 && prev.driver && m.driver && prev.driver !== m.driver) text += " " + s.perfDriverWorse(prev.driver);
  } else if (f) {
    text = s.perfNeedOther(m.boost);
  }
  $("perf-compare").textContent = text;
}

async function measurePerf() {
  const s = S();
  if (!(await ask({ title: s.perfAskTitle, body: el("p", null, s.perfAskBody), note: s.perfAskNote, ok: s.perfAskOk }))) return;
  const btn = $("perf-btn");
  btn.disabled = true;
  btn.textContent = s.perfAdmin;
  // The backend says when each part starts, because the admin prompt can take any time.
  let timer;
  const count = (left, text, then) => {
    clearInterval(timer);
    btn.textContent = text(left);
    timer = setInterval(() => {
      left -= 1;
      if (left <= 0) clearInterval(timer);
      btn.textContent = left > 0 ? text(left) : then;
    }, 1000);
  };
  const stop = await window.__TAURI__.event.listen("perf-phase", (e) => {
    if (e.payload > 0) count(e.payload, S().perfReady, S().perfRunning(30));
    else count(30, S().perfRunning, S().perfSaving);
  });
  try {
    const m = await invoke("perf_measure", { lang });
    state.perf = [...state.perf, m];
    renderPerf();
    loadDriverWatch();
  } catch (e) {
    fail(e);
  } finally {
    stop();
    clearInterval(timer);
    btn.disabled = false;
    btn.textContent = S().perfRun;
  }
}

async function showPerfList() {
  const s = S();
  const table = el("table");
  const head = el("tr");
  for (const h of [s.perfWhen, "FPS", "1% low", s.perfStutter, s.perfBoost]) head.append(el("th", null, h));
  const games = [...new Set([...state.perf].reverse().map((m) => m.game))];
  for (const g of games) {
    const name = el("tr");
    const cell = el("td", "group", g);
    cell.colSpan = 5;
    name.append(cell);
    table.append(name);
    for (const m of state.perf.filter((x) => x.game === g).reverse()) {
      const tr = el("tr");
      const when = new Date(m.at * 1000).toLocaleString(lang, { dateStyle: "short", timeStyle: "short" });
      const f = m.fps;
      tr.append(
        el("td", null, m.unfocused ? `${when} (${s.perfUnfocused})` : when),
        el("td", null, f ? fmt0(f.avg_fps) : "—"),
        el("td", null, f ? fmt0(f.low1_fps) : "—"),
        el("td", null, f ? fmt0(f.stutters) : "—"),
        el("td", null, m.boost ? s.yes : s.no),
      );
      table.append(tr);
    }
  }
  table.prepend(head);
  table.className = "list";
  await ask({ title: s.perfListTitle, body: table, note: s.perfListNote, ok: s.close, info: true });
}

/* ---------- Driver watch ---------- */

async function loadDriverWatch() {
  try {
    state.watch = await invoke("driver_watch", { lang });
  } catch {
    state.watch = null;
  }
  renderDriverWatch();
}

function renderDriverWatch() {
  const s = S();
  const w = state.watch;
  const bar = $("driver-watch");
  const changed = w && (w.driver_changed || w.os_changed);
  bar.hidden = !changed;
  setDot("tab-perf", changed ? "warn" : "");
  renderGamesDot();
  if (!changed) return;
  const parts = [];
  if (w.driver_changed) parts.push(s.watchDriver(w.last_driver, w.driver));
  if (w.os_changed) parts.push(s.watchOs(w.last_os, w.os_build));
  bar.replaceChildren(el("span", null, `${parts.join(" ")} ${s.watchAsk(w.last_game)}${w.tip ? ` ${w.tip}` : ""}`));
  if (w.vendor) {
    const b = el("button", "small secondary", s.watchArchive);
    b.addEventListener("click", () => invoke("open_windows", { page: `drivers_${w.vendor}`, lang }).catch(fail));
    bar.append(b);
  }
}

/* ---------- Bottleneck and what to replace ---------- */

// What the user picked on this tab. `null` = as in this PC.
const bn = { res: null, fast: localStorage.getItem("bnFast") === "1", cpu: null, gpu: null, asked: 0, mine: null };

async function loadUpgrade() {
  const asked = ++bn.asked;
  const first = !state.upgrade;
  if (first) $("bn-text").textContent = S().bnLoading;
  try {
    const [advice, report, parts] = await Promise.all([
      invoke("upgrade_advice", { lang }),
      invoke("bottleneck_report", { lang, res: bn.res, fast: bn.fast, cpu: bn.cpu, gpu: bn.gpu }),
      bn.parts || invoke("parts_catalog"),
    ]);
    // A slower answer to an earlier click must not cover the newer one.
    if (asked !== bn.asked) return;
    state.upgrade = advice;
    state.bottleneck = report;
    bn.parts = parts;
    if (!report.what_if) bn.mine = { cpu: report.cpu.name, gpu: report.gpu.name };
  } catch (e) {
    if (asked === bn.asked) {
      $("bn-text").textContent = "";
      fail(e);
    }
    return;
  }
  renderBottleneck();
  renderMeasured();
}

function renderBottleneck() {
  const s = S();
  const r = state.bottleneck;
  for (const b of document.querySelectorAll("#bn-res .seg-btn")) {
    b.classList.toggle("active", Number(b.dataset.res) === r.res);
    b.setAttribute("aria-pressed", Number(b.dataset.res) === r.res);
  }
  for (const b of document.querySelectorAll("#bn-style .seg-btn")) {
    b.classList.toggle("active", (b.dataset.fast === "1") === r.fast);
    b.setAttribute("aria-pressed", (b.dataset.fast === "1") === r.fast);
  }

  // The shorter bar is the part the other one waits for. A card that sets the
  // frame rate is normal, so only a short processor is shown as a warning.
  const row = (label, part, short) => {
    const div = el("div", "bn-part");
    div.append(el("span", "bn-label", label), el("strong", null, part.name));
    if (part.pct !== null) {
      const bar = el("span", "bar");
      const fill = el("span", short ? "warn" : null);
      fill.style.width = `${part.pct}%`;
      bar.append(fill);
      div.append(bar);
    }
    return div;
  };
  $("bn-pair").replaceChildren(row(s.bnCpu, r.cpu, r.cpu.pct < 85), row(s.bnGpu, r.gpu, false));

  $("bn-verdict").replaceChildren(el("span", null, r.title));
  if (r.limit !== "unknown") $("bn-verdict").append(el("span", "tag", r.source === "measured" ? s.bnMeasured : s.bnEstimate));
  $("bn-verdict").classList.toggle("warn", r.limit === "cpu");
  $("bn-text").textContent = r.what_if ? `${r.text} ${s.bnWhatIf}` : r.text;

  fillParts("bn-cpu", bn.parts.cpus, bn.cpu, bn.mine?.cpu, [["AMD Ryzen", "Ryzen"], ["Intel Core", "Core"]]);
  fillParts("bn-gpu", bn.parts.gpus, bn.gpu, bn.mine?.gpu, [["NVIDIA GeForce", "GeForce"], ["AMD Radeon", "Radeon"], ["Intel Arc", "Arc"]]);
  $("bn-reset").hidden = !r.what_if;

  $("bn-list").replaceChildren(
    ...r.suggestions.map((x) => {
      const li = el("li");
      const head = el("div", "bn-head");
      head.append(el("strong", null, x.title));
      if (x.gain) {
        const g = el("span", "tag ok", s.bnGain(...x.gain));
        g.title = s.bnGainHint;
        head.append(g);
      }
      li.append(head, el("p", null, x.text));
      if (x.check.length) {
        const d = el("details");
        const ul = el("ul");
        ul.append(...x.check.map((c) => el("li", null, c)));
        d.append(el("summary", null, s.bnCheck), ul);
        li.append(d);
      }
      return li;
    }),
  );
  if (!r.suggestions.length) $("bn-list").append(el("li", "empty", s.bnNoList));

  $("bn-combos").replaceChildren(
    ...r.combos.map((c) => {
      const tr = el("tr");
      const parts = el("td", null, `${c.cpu} + ${c.gpu}`);
      parts.append(el("div", "small sub", s.bnPsu(c.psu)));
      tr.append(el("td", "goal", c.goal), parts);
      return tr;
    }),
  );
  $("bn-note").textContent = `${r.note} ${s.bnData(r.data)}`;
}

function fillParts(id, list, picked, mine, groups) {
  const sel = $(id);
  // "11th Gen Intel(R) Core(TM) i7-1185G7 @ 3.00GHz" is too long for the box.
  const short = (mine || "—").replace(/\((R|TM)\)/g, "").replace(/^\d+th Gen /, "").replace(/ @ .*$/, "").replace(/\s+/g, " ");
  const own = el("option", null, S().bnMine(short));
  own.value = "";
  sel.replaceChildren(
    own,
    ...groups.map(([label, start]) => {
      const g = el("optgroup");
      g.label = label;
      g.append(
        ...list
          .filter((n) => n.startsWith(start))
          .map((n) => {
            const o = el("option", null, n);
            o.value = n;
            return o;
          }),
      );
      return g;
    }),
  );
  sel.value = picked || "";
  sel.title = sel.selectedOptions[0]?.textContent ?? "";
}

function wireBottleneck() {
  for (const b of document.querySelectorAll("#bn-res .seg-btn"))
    b.addEventListener("click", () => {
      bn.res = Number(b.dataset.res);
      loadUpgrade();
    });
  for (const b of document.querySelectorAll("#bn-style .seg-btn"))
    b.addEventListener("click", () => {
      bn.fast = b.dataset.fast === "1";
      localStorage.setItem("bnFast", bn.fast ? "1" : "0");
      loadUpgrade();
    });
  for (const k of ["cpu", "gpu"])
    $(`bn-${k}`).addEventListener("change", (e) => {
      bn[k] = e.target.value || null;
      loadUpgrade();
    });
  $("bn-reset").addEventListener("click", () => {
    bn.cpu = bn.gpu = null;
    loadUpgrade();
  });
}

// The user's own measurements: what they say and which games they come from.
function renderMeasured() {
  const s = S();
  const a = state.upgrade;
  const ready = a.games.length >= a.needed;
  $("up-status").textContent = ready ? s.upReady(a.games.length) : s.upNeed(a.games.length, a.needed);
  $("up-tips").hidden = !a.tips.length;
  $("up-tips").replaceChildren(
    ...a.tips.map((t) => {
      const li = el("li");
      li.append(el("strong", null, t.title), el("p", null, t.text));
      return li;
    }),
  );
  $("up-games").replaceChildren(
    ...a.games.map((g) => {
      const li = el("li");
      const main = el("div", "main");
      main.append(el("div", "title", g.game), el("div", "line", new Date(g.at * 1000).toLocaleDateString(lang)));
      li.append(main, ...g.limits.map((l) => el("span", "tag warn", s.upLimit[l] || l)), el("span", "tag", `${s.perfBound}: ${s.bound[g.bound] || g.bound}`));
      return li;
    }),
  );
  if (!a.games.length) $("up-games").append(el("li", "empty", s.upNoGames));
}

/* ---------- Game server test ---------- */

async function runServerTest() {
  const s = S();
  if (!(await ask({ title: s.serverAskTitle, body: el("p", null, s.serverAskBody), note: s.serverAskNote, ok: s.serverAskOk }))) return;
  const btn = $("server-btn");
  btn.disabled = true;
  let left = 75;
  btn.textContent = s.serverRunning(left);
  const timer = setInterval(() => {
    left = Math.max(0, left - 1);
    btn.textContent = S().serverRunning(left);
  }, 1000);
  try {
    const r = await invoke("game_net_test", { lang });
    $("server-result").hidden = false;
    $("server-meta").textContent = s.serverMeta(r.game, r.server);
    $("server-verdict").textContent = r.verdict;
    const rows = $("server-rows");
    rows.replaceChildren();
    for (const x of r.targets) {
      const tr = el("tr");
      const bad = (cls, v) => {
        const td = el("td", cls ? "bad" : null, v);
        return td;
      };
      tr.append(
        el("td", null, `${x.name} (${x.address})`),
        bad(false, x.avg_ms == null ? "—" : `${fmt0(x.avg_ms)} ms`),
        bad((x.jitter_ms || 0) >= 8, x.jitter_ms == null ? "—" : `${fmt0(x.jitter_ms)} ms`),
        bad(x.loss_pct >= 2, `${fmt0(x.loss_pct)}%`),
        el("td", null, x.min_ms == null ? "—" : `${x.min_ms}–${x.max_ms} ms`),
      );
      rows.append(tr);
    }
    ledList("server-notes", r.notes.map((n) => ({ text: n, warn: true })));
  } catch (e) {
    fail(e);
  } finally {
    clearInterval(timer);
    btn.disabled = false;
    btn.textContent = S().serverRun;
  }
}

/* ---------- Cooling log ---------- */

async function loadCooling() {
  try {
    state.cooling = await invoke("cooling_report", { lang });
  } catch (e) {
    state.cooling = { runs: [], verdict: "", days_since: null };
    fail(e);
  }
  renderCooling();
}

function renderCooling() {
  const s = S();
  const c = state.cooling;
  if (!c) return;
  $("cool-verdict").textContent = c.verdict;
  const due = c.days_since == null || c.days_since >= 45;
  setDot("tab-cooling", due ? "info" : "ok");
  const max = Math.max(1, ...c.runs.map((r) => r.score));
  const list = $("cool-list");
  list.replaceChildren();
  for (const r of [...c.runs].reverse()) {
    const li = el("li");
    const main = el("div", "main");
    const details = [
      r.perf_pct == null ? null : s.coolClock(fmt0(r.perf_pct)),
      r.min_limit == null ? null : s.coolLimit(fmt0(r.min_limit)),
      r.cpu_temp == null ? null : `${fmt0(r.cpu_temp)}°C`,
      r.on_battery ? s.coolBattery : null,
    ].filter(Boolean);
    main.append(el("div", "title", new Date(r.at * 1000).toLocaleString(lang)), el("div", "line", details.join(" · ")));
    const bar = el("div", "size-bar");
    const b = el("span", "bar");
    const fill = el("span");
    fill.style.width = `${(100 * r.score) / max}%`;
    b.append(fill);
    bar.append(b);
    li.append(main, bar, el("span", "num", fmt0(r.score)));
    list.append(li);
  }
  if (!c.runs.length) list.append(el("li", "empty", s.coolEmpty));
}

async function runCooling() {
  const s = S();
  if (!(await ask({ title: s.coolAskTitle, body: el("p", null, s.coolAskBody), note: s.coolAskNote, ok: s.coolAskOk }))) return;
  const btn = $("cool-btn");
  btn.disabled = true;
  let left = 90;
  btn.textContent = s.coolRunning(left);
  const timer = setInterval(() => {
    left = Math.max(0, left - 1);
    btn.textContent = S().coolRunning(left);
  }, 1000);
  try {
    state.cooling = await invoke("cooling_run", { lang });
    renderCooling();
  } catch (e) {
    fail(e);
  } finally {
    clearInterval(timer);
    btn.disabled = false;
    btn.textContent = S().coolRun;
  }
}

/* ---------- Crashes ---------- */

async function loadCrashes() {
  const s = S();
  const btn = $("crashes-scan");
  btn.disabled = true;
  btn.textContent = s.scanning;
  try {
    state.crashes = await invoke("crashes_scan", { lang });
  } catch (e) {
    state.crashes = { days: 30, events: [], hints: [] };
    fail(e);
  } finally {
    btn.disabled = false;
    btn.textContent = S().crashesScan;
  }
  renderCrashes();
}

function renderCrashes() {
  const s = S();
  const r = state.crashes || { events: [], hints: [] };
  const serious = r.events.filter((e) => e.kind !== "game_crash").length;
  $("nav-crashes").textContent = r.events.length || "";
  setDot("crashes", serious ? "warn" : r.events.length ? "info" : "ok");
  $("crash-hints").hidden = r.hints.length === 0;
  $("crash-hint-list").replaceChildren(...r.hints.map((h) => el("li", null, h)));
  const list = $("crash-list");
  list.replaceChildren();
  for (const e of r.events) {
    const li = el("li");
    const main = el("div", "main");
    main.append(el("div", "title", e.title), el("div", "line wrap", e.detail));
    li.append(
      el("span", `led ${e.kind === "game_crash" ? "" : "warn"}`),
      main,
      el("span", "tag", s.crashKind[e.kind] || e.kind),
      el("span", "tag", new Date(e.time * 1000).toLocaleString(lang)),
    );
    list.append(li);
  }
  if (!r.events.length) list.append(el("li", "empty", s.crashesEmpty));
}

/* ---------- Forum report ---------- */

async function showReport() {
  const s = S();
  let sp = {};
  try {
    sp = await invoke("specs");
  } catch {
    // Specs are optional; the check results still make a useful report.
  }
  const lines = [`${s.reportHead} ${new Date().toLocaleDateString(lang)}`, "", `[${s.reportSpecs}]`];
  if (sp.os) lines.push(`Windows: ${sp.os}`);
  if (sp.cpu) lines.push(`CPU: ${sp.cpu} (${sp.cores} threads)`);
  if (sp.ram_gb) lines.push(`RAM: ${sp.ram_gb} GB`);
  for (const g of sp.gpus || []) lines.push(`GPU: ${g}`);
  if (sp.board) lines.push(`${lang === "pl" ? "Płyta" : "Board"}: ${sp.board}`);
  const group = (status, title) => {
    const rs = state.checks.filter((r) => r.status === status);
    lines.push("", `[${title}]`);
    if (!rs.length) lines.push(`- ${s.reportNone}`);
    for (const r of rs) {
      lines.push(`- ${r.title}: ${r.found}`);
      for (const i of r.items) lines.push(`    ${i}`);
    }
  };
  group("warn", s.reportIssues);
  group("info", s.reportInfo);
  const ok = state.checks.filter((r) => r.status === "ok");
  lines.push("", `[${s.reportOk}]`, ok.map((r) => r.title).join(", ") || `- ${s.reportNone}`);
  if (state.net || state.load) {
    const ms = (v) => (v == null ? "—" : `${Math.round(v)} ms`);
    lines.push("", `[${s.reportNet}]`);
    if (state.net) {
      lines.push(`- ${state.net.verdict}`);
      for (const r of state.net.targets)
        lines.push(`    ${r.name} (${r.address}): ping ${ms(r.avg_ms)}, jitter ${ms(r.jitter_ms)}, ${s.netLoss.toLowerCase()} ${Math.round(r.loss_pct)}%`);
    }
    if (state.load) {
      lines.push(`- ${s.reportLoad}: ${state.load.grade}. ${state.load.verdict}`);
      for (const [name, p] of [[s.loadIdle, state.load.idle], [s.loadDown, state.load.download], [s.loadUp, state.load.upload]])
        lines.push(`    ${name}: ping ${ms(p.ping_ms)}${p.mbps == null ? "" : `, ${Math.round(p.mbps)} Mb/s`}`);
    }
  }
  const m = state.perf[state.perf.length - 1];
  if (m && m.fps) {
    lines.push("", `[${s.perfTitle}]`, `- ${m.game}: ${Math.round(m.fps.avg_fps)} FPS, 1% low ${Math.round(m.fps.low1_fps)}, ${s.perfStutter.toLowerCase()} ${m.fps.stutters}${m.driver ? `, driver ${m.driver}` : ""}`);
    for (const c of m.causes || []) lines.push(`    ${c}`);
  }
  const text = lines.join("\n");
  const area = el("textarea", "report");
  area.readOnly = true;
  area.value = text;
  const asked = ask({ title: s.reportTitle, body: area, note: s.reportNote, ok: s.reportCopy });
  area.scrollTop = 0; // the dialog focuses the text box; start reading at the top
  if (!(await asked)) return;
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    // Fallback for webviews without clipboard access.
    document.body.append(area);
    area.select();
    document.execCommand("copy");
    area.remove();
  }
  toast(s.reportCopied);
}

/* ---------- Network ---------- */

async function runNetTest() {
  const s = S();
  const btn = $("net-btn");
  btn.disabled = true;
  $("load-btn").disabled = true;
  btn.textContent = s.netRunning;
  try {
    const res = await invoke("network_test", { lang });
    state.net = res;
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
    $("load-btn").disabled = false;
    btn.textContent = s.netRun;
  }
}

async function runLoadTest() {
  const s = S();
  if (!(await ask({ title: s.loadAskTitle, body: el("p", null, s.loadAskBody), note: s.loadAskNote, ok: s.loadAskOk }))) return;
  const btn = $("load-btn");
  btn.disabled = true;
  $("net-btn").disabled = true;
  btn.textContent = s.loadRunning;
  try {
    const r = await invoke("network_loaded_test", { lang });
    state.load = r;
    $("load-verdict").textContent = r.verdict;
    const g = $("load-grade");
    g.textContent = r.grade;
    g.className = `grade ${/^A/.test(r.grade) ? "ok" : /^[BC]/.test(r.grade) ? "warn" : "bad"}`;
    const ms = (v) => (v == null ? "—" : `${Math.round(v)} ms`);
    const rows = [
      [S().loadIdle, r.idle],
      [S().loadDown, r.download],
      [S().loadUp, r.upload],
    ].map(([name, p]) => {
      const tr = el("tr");
      tr.append(
        el("td", null, name),
        el("td", null, ms(p.ping_ms)),
        el("td", p.loss_pct >= 2 ? "bad" : null, `${Math.round(p.loss_pct)}%`),
        el("td", null, p.mbps == null ? "—" : `${p.mbps.toLocaleString(lang, { maximumFractionDigits: 0 })} Mb/s`),
      );
      return tr;
    });
    $("load-rows").replaceChildren(...rows);
    $("load-result").hidden = false;
  } catch (e) {
    fail(e);
  } finally {
    btn.disabled = false;
    $("net-btn").disabled = false;
    btn.textContent = S().loadRun;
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
  let unread = false;
  try {
    changes = await invoke("list_changes", { lang });
  } catch (e) {
    unread = true;
    fail(e);
  }
  const health = await invoke("changes_health").catch(() => null);
  renderChangesNotice(health);
  const newest = [...changes].reverse();
  $("nav-history").textContent = changes.length || "";
  setDot("history", changes.length ? "info" : "");
  $("undo-all").disabled = changes.length === 0;
  const list = $("changes-list");
  list.replaceChildren(...newest.map(changeRow));
  if (!changes.length) list.append(el("li", "empty", health?.broken ? s.broken : unread ? s.changesUnread : s.changesEmpty));
  // The main page shows the same list, like before, whenever there is anything to undo.
  $("home-changes").hidden = changes.length === 0;
  $("home-changes-list").replaceChildren(...newest.map(changeRow));
}

// The list itself was damaged: say what happened, and offer the way out.
function renderChangesNotice(health) {
  const s = S();
  for (const bar of document.querySelectorAll(".changes-notice")) {
    bar.replaceChildren();
    if (health?.broken) {
      const btn = el("button", "small", s.brokenGo);
      btn.addEventListener("click", startNewList);
      bar.append(el("span", null, s.broken), btn);
    } else if (health?.recovered_at != null) {
      const btn = el("button", "small secondary", s.recoveredOk);
      btn.addEventListener("click", async () => {
        await invoke("changes_notice_seen").catch(fail);
        await loadChanges();
      });
      bar.append(el("span", null, s.recovered(health.recovered_at ? new Date(health.recovered_at * 1000).toLocaleString(lang) : "")), btn);
    }
    bar.hidden = !bar.children.length;
  }
}

async function startNewList() {
  const s = S();
  if (!(await ask({ title: s.brokenAsk, note: s.brokenNote, ok: s.brokenOk, danger: true }))) return;
  await invoke("changes_start_over").catch(fail);
  await Promise.all([loadChanges(), refreshBoost()]);
}

async function undo(fn) {
  try {
    await fn();
    toast(S().undone);
  } catch (e) {
    fail(e);
  }
  await loadSettings();
  await Promise.all([loadChanges(), loadChecks(), refreshBoost(), loadStartup(), state.games !== null ? loadGames() : null]);
}

/* ---------- Settings ---------- */

async function loadSettings() {
  try {
    state.settings = await invoke("settings_state", { lang });
  } catch (e) {
    return fail(e);
  }
  renderSettings();
}

function renderSettings() {
  if (!state.settings) return;
  const s = S();
  const { version, auto, autorun, check_updates } = state.settings;
  $("ver").textContent = version;
  $("auto-switch").checked = auto.on;
  const status = !auto.on ? s.autoOff : auto.game ? s.autoPlaying(auto.game) : s.autoWaiting;
  $("auto-status").textContent = auto.on && !autorun ? `${status} ${s.autoRunTip}` : status;
  ledList("auto-errors", auto.errors.map((e) => ({ text: e, warn: true })));
  $("auto-edit").hidden = !auto.on;
  $("run-switch").checked = autorun;
  $("upd-auto").checked = check_updates;
  renderSessions();
  setDot("settings", state.update?.newer || auto.errors.length ? "warn" : auto.on ? "ok" : "");
  renderUpdate();
}

function renderUpdate() {
  const s = S();
  const u = state.update;
  const v = state.settings.version;
  $("upd-status").textContent = !u ? s.updCurrent(v) : u.newer ? s.updNew(u.newer, v) : s.updLatest(v);
  const go = $("upd-go");
  go.hidden = !u?.newer;
  if (state.installing) go.textContent = s.updLoading;
  else if (u?.newer) go.textContent = u.can_install ? s.updGo(u.newer) : s.updPage;
}

// The one place the user approves what automatic mode may do.
async function editAuto() {
  const s = S();
  const { auto } = state.settings;
  const ul = el("ul");
  for (const st of auto.steps) ul.append(stepRow(st.id, st.title, st.detail, "", st.picked));
  const body = el("div");
  body.append(el("p", "sub", s.autoAskIntro), ul);
  if (!(await ask({ title: s.autoAskTitle, body, note: s.autoAskNote, ok: auto.on ? s.autoAskSave : s.autoAskOk }))) return;
  const steps = [...ul.querySelectorAll("input:checked")].map((b) => b.value);
  await saveSetting("auto_set", { on: true, steps }, s.autoDone);
}

async function saveSetting(cmd, args, msg) {
  try {
    await invoke(cmd, { ...args, lang });
    if (msg) toast(msg);
  } catch (e) {
    fail(e);
  }
  await loadSettings(); // the main page's status line uses it
  await Promise.all([loadChanges(), refreshBoost(), loadStartup()]);
}

async function toggleAuto() {
  const { auto } = state.settings;
  $("auto-switch").checked = auto.on; // nothing changes until the user confirms
  if (!auto.on) return editAuto();
  const steps = auto.steps.filter((x) => x.picked).map((x) => x.id);
  await saveSetting("auto_set", { on: false, steps }, S().autoStopped);
}

async function toggleAutorun() {
  const s = S();
  const { autorun } = state.settings;
  $("run-switch").checked = autorun;
  const [now, after] = autorun ? [s.runAfter, s.runNow] : [s.runNow, s.runAfter];
  if (!(await ask({ title: s.runTitle, body: beforeAfter(now, after), note: autorun ? "" : s.undoHint }))) return;
  await saveSetting("autorun_set", { on: !autorun }, s.done);
}

// `retries`: at start there is often no network yet, so a quiet check tries again later.
async function checkUpdate(quiet = false, retries = 3) {
  const s = S();
  const btn = $("upd-check");
  btn.disabled = true;
  btn.textContent = s.updChecking;
  try {
    state.update = await invoke("update_check", { lang });
    if (quiet && state.update.newer) toast(s.updToast(state.update.newer));
  } catch (e) {
    if (!quiet) fail(e);
    else if (retries > 0) setTimeout(() => state.settings?.check_updates && !state.update && checkUpdate(true, retries - 1), 10 * 60 * 1000);
  } finally {
    btn.disabled = false;
    btn.textContent = S().updCheck;
  }
  renderSettings();
}

async function installUpdate() {
  const s = S();
  const u = state.update;
  if (!u.can_install) return invoke("open_windows", { page: "bolid_releases", lang }).catch(fail);
  if (!(await ask({ title: s.updAskTitle(u.newer), body: el("p", null, s.updAskBody(fmtBytes(u.size))), note: s.updAskNote, ok: s.updAskOk }))) return;
  const btn = $("upd-go");
  btn.disabled = $("upd-check").disabled = true;
  state.installing = true;
  btn.textContent = s.updLoading;
  try {
    await invoke("update_install", { version: u.newer, lang }); // Bolid closes when this works
  } catch (e) {
    fail(e);
    state.installing = false;
    btn.disabled = $("upd-check").disabled = false;
    renderUpdate();
  }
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
  if (state.games !== null) loadGames();
  if (state.crashes !== null) loadCrashes();
  // Loaded at once, so a changed driver or a due cooling test shows without opening the tab.
  loadCooling();
  loadDriverWatch();
  loadSessions();
  if (state.upgrade !== null) loadUpgrade();
}

async function setLang(newLang) {
  lang = newLang;
  localStorage.setItem("lang", lang);
  await invoke("set_language", { lang }).catch(() => {});
  applyStaticText();
  // Connection results were written by the backend in the old language;
  // hide them rather than show a mix (run the test again for new ones).
  state.net = state.load = null;
  $("net-result").hidden = true;
  $("load-result").hidden = true;
  loadSettings();
  loadAll(); // texts about this PC come from the backend in the chosen language
}

async function init() {
  // The user's own choice wins; otherwise follow the Windows language.
  lang = localStorage.getItem("lang") || (await invoke("system_language").catch(() => "en"));
  await invoke("set_language", { lang }).catch(() => {});
  applyStaticText();
  setupWindow();

  for (const n of document.querySelectorAll(".nav")) n.addEventListener("click", () => showPage(n.dataset.page));
  for (const t of document.querySelectorAll("[data-go]")) t.addEventListener("click", () => showPage(t.dataset.go));
  for (const b of document.querySelectorAll("[data-open]"))
    b.addEventListener("click", () => invoke("open_windows", { page: b.dataset.open, lang }).catch(fail));
  for (const b of document.querySelectorAll(".lang-btn")) b.addEventListener("click", () => setLang(b.dataset.lang));
  for (const b of document.querySelectorAll(".seg-btn[data-filter]"))
    b.addEventListener("click", () => {
      state.checkFilter = b.dataset.filter;
      for (const x of document.querySelectorAll(".seg-btn[data-filter]")) x.classList.toggle("active", x === b);
      renderChecks();
    });

  $("rescan").addEventListener("click", loadAll);
  $("fixall-btn").addEventListener("click", fixAll);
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
  $("load-btn").addEventListener("click", runLoadTest);
  $("report-btn").addEventListener("click", showReport);
  $("games-scan").addEventListener("click", loadGames);
  $("games-add").addEventListener("click", addGame);
  $("after-clear").addEventListener("click", clearSessions);
  $("perf-list-btn").addEventListener("click", showPerfList);
  $("perf-btn").addEventListener("click", measurePerf);
  $("crashes-scan").addEventListener("click", loadCrashes);
  $("server-btn").addEventListener("click", runServerTest);
  $("cool-btn").addEventListener("click", runCooling);
  wireBottleneck();
  for (const b of document.querySelectorAll("[data-tabs] .seg-btn"))
    b.addEventListener("click", () => showTab(b.closest("[data-tabs]").dataset.tabs, b.dataset.tab));
  $("undo-all").addEventListener("click", () => undo(() => invoke("revert_all", { lang })));
  document.addEventListener("visibilitychange", pollLive);
  // The widget can be closed from its own X; keep the button in step.
  window.__TAURI__.event.listen("widget-changed", (e) => refreshWidgetBtn(e.payload));
  window.addEventListener("focus", () => refreshWidgetBtn());

  $("auto-switch").addEventListener("change", toggleAuto);
  $("auto-edit").addEventListener("click", editAuto);
  $("run-switch").addEventListener("change", toggleAutorun);
  $("upd-check").addEventListener("click", () => checkUpdate());
  $("upd-go").addEventListener("click", installUpdate);
  $("upd-auto").addEventListener("change", (e) => saveSetting("check_updates_set", { on: e.target.checked }));

  // Automatic mode switched something: show it, unless nobody is looking.
  let scanned = false;
  let stale = false;
  const refreshAuto = async () => {
    stale = false;
    await loadSettings();
    // A full check would compete with the game that has just started; it runs
    // when the game closes.
    const playing = !!state.settings?.auto.game;
    await Promise.all([refreshBoost(), loadChanges(), loadSessions(), playing ? null : loadChecks()]);
  };
  const { listen } = window.__TAURI__.event;
  await listen("auto-changed", () => (state.hidden ? (stale = true) : refreshAuto()));
  await listen("window-hidden", () => {
    state.hidden = true;
    clearTimeout(liveTimer);
  });
  // Started hidden with Windows: the full check waits until the window opens.
  const shown = async () => {
    state.hidden = false;
    if (!scanned) {
      scanned = true;
      stale = false;
      pollLive();
      await loadSettings();
      loadAll();
    } else if (stale) refreshAuto();
    pollLive();
  };
  await listen("window-shown", shown);

  state.hidden = !(await invoke("window_visible").catch(() => true));
  showPage("home");
  if (!state.hidden && !scanned) await shown();
  else await loadSettings();
  if (state.settings?.check_updates) checkUpdate(true);
}

init();
