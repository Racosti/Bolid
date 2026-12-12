const { invoke } = window.__TAURI__.core;

const LABELS = {
  ok: "W porządku",
  warn: "Do poprawy",
  info: "Informacja",
  unknown: "Nie sprawdzono",
};

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text) e.textContent = text;
  return e;
}

function render(results) {
  const main = document.getElementById("results");
  main.replaceChildren();

  const warns = results.filter((r) => r.status === "warn").length;
  const summary = document.getElementById("summary");
  summary.textContent =
    warns === 0
      ? "Nie znaleziono nic, co wymaga poprawy."
      : `Znaleziono ${warns} ${warns === 1 ? "rzecz" : "rzeczy"} do poprawy.`;

  // Warnings first, then the rest.
  const order = { warn: 0, info: 1, ok: 2, unknown: 3 };
  results.sort((a, b) => order[a.status] - order[b.status]);

  for (const r of results) {
    const card = el("article", `card ${r.status}`);
    const head = el("div", "card-head");
    head.append(el("span", "badge", LABELS[r.status]), el("h2", null, r.title), el("span", "category", r.category));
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
      d.append(el("summary", null, "Dlaczego to ważne?"), el("p", null, r.details));
      card.append(d);
    }
    main.append(card);
  }
}

async function run() {
  const btn = document.getElementById("run");
  btn.disabled = true;
  document.getElementById("summary").textContent = "Sprawdzam…";
  try {
    render(await invoke("run_checks"));
  } catch (e) {
    document.getElementById("summary").textContent = `Błąd: ${e}`;
  } finally {
    btn.disabled = false;
  }
}

document.getElementById("run").addEventListener("click", run);
run();
