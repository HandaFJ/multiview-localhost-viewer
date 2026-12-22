const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

let todos = [];
try {
  todos = JSON.parse(localStorage.getItem("todos")) ?? [];
} catch {}
let ports = [];
const selected = new Set();
let scanning = false;

const el = (tag, props = {}, ...children) => {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
};
const showError = (e) => {
  $("error").textContent = String(e ?? "");
};
const open = (list) => {
  showError();
  invoke("open_windows", { ports: list }).catch(showError);
};

function saveTodos() {
  localStorage.setItem("todos", JSON.stringify(todos));
  renderTodos();
}

function renderTodos() {
  $("todos").replaceChildren(
    ...todos.map((t) =>
      el(
        "li",
        {},
        el("input", {
          type: "checkbox",
          checked: t.enabled,
          ariaLabel: `${t.port} を有効化`,
          onchange: (e) => {
            t.enabled = e.target.checked;
            saveTodos();
          },
        }),
        el("span", { className: "grow" }, `${t.port} ${t.label ?? ""}`),
        el(
          "button",
          {
            onclick: () => {
              todos = todos.filter((x) => x.id !== t.id);
              saveTodos();
            },
          },
          "削除",
        ),
      ),
    ),
  );
}

function renderPorts() {
  const running = ports.filter((p) => p.status === "running");
  for (const n of selected)
    if (!running.some((p) => p.port === n)) selected.delete(n);
  $("monitor").textContent = `監視中 ${running.length} ポート`;
  $("openSelected").textContent = `まとめて開く (${selected.size})`;
  $("openSelected").disabled = selected.size === 0;
  $("all").disabled = running.length === 0;
  $("ports").replaceChildren(
    ...ports.map((p) => {
      const up = p.status === "running";
      return el(
        "li",
        {},
        el("input", {
          type: "checkbox",
          checked: selected.has(p.port),
          disabled: !up,
          ariaLabel: `${p.port} を選択`,
          onchange: (e) => {
            e.target.checked ? selected.add(p.port) : selected.delete(p.port);
            renderPorts();
          },
        }),
        el("span", { className: "grow" }, `${p.port}  ${p.url}`),
        el("span", { className: p.status }, up ? "稼働中" : "停止"),
        el("span", {}, p.windowOpen ? "ウィンドウ表示中" : ""),
        el("button", { disabled: !up, onclick: () => open([p.port]) }, "開く"),
      );
    }),
  );
  if (!ports.length)
    $("ports").append(el("li", {}, "対象を追加してスキャンしてください。"));
}

$("add").onsubmit = (e) => {
  e.preventDefault();
  const text = $("port").value.trim();
  const port = Number(text);
  if (!/^\d+$/.test(text) || port < 1 || port > 65535)
    return showError("ポートは 1〜65535 の整数で入力してください");
  if (todos.some((t) => t.port === port))
    return showError(`${port} は登録済みです`);
  todos.push({
    id: crypto.randomUUID(),
    port,
    enabled: true,
    label: $("label").value.trim(),
  });
  e.target.reset();
  showError();
  saveTodos();
};

$("scan").onclick = async () => {
  if (scanning) return;
  scanning = true;
  $("scan").disabled = true;
  $("scan").textContent = "スキャン中…";
  showError();
  try {
    ports = await invoke("scan", {
      ports: todos.filter((t) => t.enabled).map((t) => t.port),
    });
    renderPorts();
  } catch (e) {
    showError(e);
  }
  scanning = false;
  $("scan").disabled = false;
  $("scan").textContent = "スキャン";
};

$("openSelected").onclick = () => open([...selected]);
$("all").onclick = () => {
  const running = ports.filter((p) => p.status === "running");
  const every = running.every((p) => selected.has(p.port));
  running.forEach((p) =>
    every ? selected.delete(p.port) : selected.add(p.port),
  );
  renderPorts();
};

listen("state", (e) => {
  ports = e.payload;
  renderPorts();
});
invoke("get_state").then((s) => {
  ports = s;
  renderPorts();
});
renderTodos();
renderPorts();
