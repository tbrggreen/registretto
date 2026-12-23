import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import "./style.css";

type Entry = { input: string; output: string; mode: string; createdAt: number };
const KEY = "registretto.history.v1";
const DAY = 24 * 60 * 60 * 1000;

document.querySelector<HTMLDivElement>("#app")!.innerHTML = `
  <main class="shell">
    <header class="top"><div class="brand"><div class="mark">Aa</div><div><h1>Регистр</h1><p>Быстрое изменение текста</p></div></div><button id="historyToggle" class="history-toggle" aria-expanded="false"><span class="clock">◷</span> История</button></header>
    <nav class="modes" aria-label="Регистр текста">
      <button data-mode="upper" class="mode"><span>АБВ</span> ПРОПИСНЫЕ</button>
      <button data-mode="lower" class="mode"><span>абв</span> строчные</button>
      <button data-mode="sentence" class="mode active"><span>Абв</span> Как в предложении</button>
    </nav>
    <section class="workspace">
      <div class="text-column"><div class="field-head"><label for="source">Исходный текст</label><button id="paste" class="link-button">↓ Вставить из буфера</button></div><textarea id="source" placeholder="Введите или вставьте текст…" spellcheck="false"></textarea>
      <div class="field-head output-head"><label for="result">Результат</label><button id="copy" class="link-button" disabled>▢ Скопировать</button></div><textarea id="result" placeholder="Здесь появится результат" readonly spellcheck="false"></textarea></div>
      <aside id="historyPanel" class="history-panel" aria-hidden="true"><div class="history-title"><strong>История</strong><span>за последние 24 часа</span></div><div id="historyList" class="history-list"></div></aside>
    </section>
    <footer><span id="status" class="status">Текст обрабатывается на устройстве</span><button id="clear" class="clear">Очистить</button></footer>
  </main>`;

const source = document.querySelector<HTMLTextAreaElement>("#source")!;
const result = document.querySelector<HTMLTextAreaElement>("#result")!;
const copy = document.querySelector<HTMLButtonElement>("#copy")!;
const status = document.querySelector<HTMLSpanElement>("#status")!;
const list = document.querySelector<HTMLDivElement>("#historyList")!;
let mode = "sentence";

function history(): Entry[] {
  try {
    const saved: Entry[] = JSON.parse(localStorage.getItem(KEY) || "[]");
    const fresh = saved.filter(item => Number.isFinite(item.createdAt) && Date.now() - item.createdAt < DAY && Date.now() >= item.createdAt);
    if (fresh.length !== saved.length) localStorage.setItem(KEY, JSON.stringify(fresh));
    return fresh;
  } catch { localStorage.removeItem(KEY); return []; }
}
function renderHistory() {
  const entries = history(); list.replaceChildren();
  if (!entries.length) { const empty = document.createElement("div"); empty.className = "empty"; empty.textContent = "Пока здесь пусто"; list.append(empty); return; }
  for (const entry of entries) {
    const row = document.createElement("button"); row.className = "history-item"; row.title = "Двойной щелчок — восстановить оба текста";
    const preview = document.createElement("span"); preview.className = "preview"; preview.textContent = entry.input.replace(/\s+/g, " ");
    const time = document.createElement("time"); time.textContent = new Intl.DateTimeFormat("ru-RU", { day: "2-digit", month: "short", hour: "2-digit", minute: "2-digit" }).format(entry.createdAt);
    row.append(preview, time);
    row.addEventListener("dblclick", () => { source.value = entry.input; result.value = entry.output; mode = entry.mode; document.querySelectorAll<HTMLButtonElement>(".mode").forEach(button => button.classList.toggle("active", button.dataset.mode === mode)); updateOutput(); status.textContent = "Запись восстановлена"; });
    list.append(row);
  }
}
function convert(text: string, selected: string) {
  if (selected === "upper") return text.toLocaleUpperCase("ru-RU");
  if (selected === "lower") return text.toLocaleLowerCase("ru-RU");
  const lowered = text.toLocaleLowerCase("ru-RU");
  return lowered.replace(/(^\s*|[.!?…]+\s+)(\p{L})/gu, (_match, prefix: string, letter: string) => prefix + letter.toLocaleUpperCase("ru-RU"));
}
function updateOutput() { copy.disabled = !result.value; }
function transform(selected: string) {
  mode = selected; document.querySelectorAll<HTMLButtonElement>(".mode").forEach(button => button.classList.toggle("active", button.dataset.mode === selected));
  if (!source.value) { result.value = ""; updateOutput(); return; }
  result.value = convert(source.value, selected); updateOutput();
  const entries = history(); entries.unshift({ input: source.value, output: result.value, mode: selected, createdAt: Date.now() });
  localStorage.setItem(KEY, JSON.stringify(entries.slice(0, 100))); renderHistory(); status.textContent = "Готово · сохранено в историю";
}
document.querySelectorAll<HTMLButtonElement>(".mode").forEach(button => button.addEventListener("click", () => transform(button.dataset.mode!)));
source.addEventListener("input", () => { status.textContent = "Измените регистр кнопкой выше"; });
document.querySelector<HTMLButtonElement>("#paste")!.addEventListener("click", async () => { try { source.value = await readText(); source.focus(); status.textContent = "Текст вставлен из буфера"; } catch { status.textContent = "Не удалось прочитать буфер обмена"; } });
copy.addEventListener("click", async () => { try { await writeText(result.value); status.textContent = "Скопировано в буфер обмена"; } catch { status.textContent = "Не удалось скопировать текст"; } });
document.querySelector<HTMLButtonElement>("#clear")!.addEventListener("click", () => { source.value = ""; result.value = ""; updateOutput(); status.textContent = "Поля очищены · история сохранена"; source.focus(); });
const toggle = document.querySelector<HTMLButtonElement>("#historyToggle")!;
toggle.addEventListener("click", () => { const opened = toggle.getAttribute("aria-expanded") !== "true"; toggle.setAttribute("aria-expanded", String(opened)); document.querySelector("#historyPanel")!.classList.toggle("open", opened); document.querySelector("#historyPanel")!.setAttribute("aria-hidden", String(!opened)); if (opened) renderHistory(); });
renderHistory();
window.setInterval(() => {
  const entries = history();
  if (document.querySelector<HTMLButtonElement>("#historyToggle")!.getAttribute("aria-expanded") === "true") renderHistory();
}, 60_000);
