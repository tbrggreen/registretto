import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "./style.css";

type Entry = { input: string; output: string; mode: string; createdAt: number };
const KEY = "registretto.history.v1";
const DAY = 24 * 60 * 60 * 1000;
const LANGUAGE_KEY = "registretto.language.v1";
type Language = "ru" | "en";
let language: Language = localStorage.getItem(LANGUAGE_KEY) === "en" ? "en" : "ru";
const strings = {
  ru: { actions: "Действия с текстом", modes: "Регистр текста", upper: "ПРОПИСНЫЕ", lower: "строчные", sentence: "Как в предложении", history: "История", clear: "Очистить", clearTitle: "Очистить поля", minimize: "Свернуть окно", source: "Исходный текст", paste: "↓ Вставить из буфера", inputPlaceholder: "Введите или вставьте текст…", result: "Результат", copy: "▢ Скопировать", outputPlaceholder: "Здесь появится результат", recent: "за последние 24 часа", empty: "Пока здесь пусто", restore: "Двойной щелчок — восстановить оба текста", local: "Текст обрабатывается на устройстве", changeMode: "Измените регистр кнопкой выше", pasted: "Текст вставлен из буфера", pasteError: "Не удалось прочитать буфер обмена", copied: "Скопировано в буфер обмена", copyError: "Не удалось скопировать текст", cleared: "Поля очищены · история сохранена", done: "Готово · сохранено в историю", restored: "Запись восстановлена" },
  en: { actions: "Text actions", modes: "Text case", upper: "UPPERCASE", lower: "lowercase", sentence: "Sentence case", history: "History", clear: "Clear", clearTitle: "Clear fields", minimize: "Minimize window", source: "Source text", paste: "↓ Paste from clipboard", inputPlaceholder: "Type or paste text…", result: "Result", copy: "▢ Copy", outputPlaceholder: "Your result will appear here", recent: "last 24 hours", empty: "Nothing here yet", restore: "Double-click to restore both texts", local: "Text stays on this device", changeMode: "Choose a case option above", pasted: "Text pasted from clipboard", pasteError: "Could not read the clipboard", copied: "Copied to clipboard", copyError: "Could not copy text", cleared: "Fields cleared · history kept", done: "Done · saved to history", restored: "Entry restored" }
};
const t = (key: keyof typeof strings.ru) => strings[language][key];

document.querySelector<HTMLDivElement>("#app")!.innerHTML = `
  <main class="shell">
    <div id="windowTitlebar" class="window-titlebar">
      <button id="minimize" class="minimize" title="Свернуть окно" data-i18n-title="minimize" data-i18n-aria="minimize" aria-label="Свернуть окно">−</button>
    </div>
    <nav class="toolbar" aria-label="Действия с текстом" data-i18n-aria="actions">
      <div class="modes" aria-label="Регистр текста" data-i18n-aria="modes">
        <button data-mode="upper" class="mode" title="ПРОПИСНЫЕ" data-i18n-title="upper"><span>АБВ</span></button>
        <button data-mode="lower" class="mode" title="строчные" data-i18n-title="lower"><span>абв</span></button>
        <button data-mode="sentence" class="mode active" title="Как в предложении" data-i18n-title="sentence"><span>Абв</span></button>
      </div>
      <span class="toolbar-divider" aria-hidden="true"></span>
      <button id="historyToggle" class="history-toggle" aria-expanded="false" title="История">◷ <span data-i18n="history">История</span></button>
      <button id="clear" class="clear" title="Очистить поля" data-i18n-title="clearTitle" data-i18n="clear">Очистить</button>
    </nav>
    <section class="workspace">
      <div class="text-column"><div class="field-head"><label for="source" data-i18n="source">Исходный текст</label><button id="paste" class="link-button" data-i18n="paste">↓ Вставить из буфера</button></div><textarea id="source" placeholder="Введите или вставьте текст…" data-i18n-placeholder="inputPlaceholder" spellcheck="false"></textarea>
      <div class="field-head output-head"><label for="result" data-i18n="result">Результат</label><button id="copy" class="link-button" disabled data-i18n="copy">▢ Скопировать</button></div><textarea id="result" placeholder="Здесь появится результат" data-i18n-placeholder="outputPlaceholder" readonly spellcheck="false"></textarea></div>
      <aside id="historyPanel" class="history-panel" aria-hidden="true"><div class="history-title"><strong data-i18n="history">История</strong><span data-i18n="recent">за последние 24 часа</span></div><div id="historyList" class="history-list"></div></aside>
    </section>
    <footer><span id="status" class="status" data-i18n="local">Текст обрабатывается на устройстве</span></footer>
  </main>`;

const source = document.querySelector<HTMLTextAreaElement>("#source")!;
const result = document.querySelector<HTMLTextAreaElement>("#result")!;
const copy = document.querySelector<HTMLButtonElement>("#copy")!;
const status = document.querySelector<HTMLSpanElement>("#status")!;
const list = document.querySelector<HTMLDivElement>("#historyList")!;
const appWindow = getCurrentWindow();
let mode = "sentence";

function applyLanguage(next: string) {
  language = next === "en" ? "en" : "ru";
  localStorage.setItem(LANGUAGE_KEY, language);
  document.documentElement.lang = language;
  document.querySelectorAll<HTMLElement>("[data-i18n]").forEach(element => { element.textContent = t(element.dataset.i18n as keyof typeof strings.ru); });
  document.querySelectorAll<HTMLElement>("[data-i18n-title]").forEach(element => { element.title = t(element.dataset.i18nTitle as keyof typeof strings.ru); });
  document.querySelectorAll<HTMLElement>("[data-i18n-aria]").forEach(element => { element.setAttribute("aria-label", t(element.dataset.i18nAria as keyof typeof strings.ru)); });
  document.querySelectorAll<HTMLTextAreaElement>("[data-i18n-placeholder]").forEach(element => { element.placeholder = t(element.dataset.i18nPlaceholder as keyof typeof strings.ru); });
  status.textContent = t("local");
  renderHistory();
}

function applyPresentationMode(next: string) {
  document.querySelector<HTMLDivElement>("#app")!.classList.toggle("tray-mode", next === "tray");
}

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
  if (!entries.length) { const empty = document.createElement("div"); empty.className = "empty"; empty.textContent = t("empty"); list.append(empty); return; }
  for (const entry of entries) {
    const row = document.createElement("button"); row.className = "history-item"; row.title = t("restore");
    const preview = document.createElement("span"); preview.className = "preview"; preview.textContent = entry.input.replace(/\s+/g, " ");
    const time = document.createElement("time"); time.textContent = new Intl.DateTimeFormat(language === "ru" ? "ru-RU" : "en-US", { day: "2-digit", month: "short", hour: "2-digit", minute: "2-digit" }).format(entry.createdAt);
    row.append(preview, time);
    row.addEventListener("dblclick", () => { source.value = entry.input; result.value = entry.output; mode = entry.mode; document.querySelectorAll<HTMLButtonElement>(".mode").forEach(button => button.classList.toggle("active", button.dataset.mode === mode)); updateOutput(); status.textContent = t("restored"); });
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
  localStorage.setItem(KEY, JSON.stringify(entries.slice(0, 100))); renderHistory(); status.textContent = t("done");
}
document.querySelectorAll<HTMLButtonElement>(".mode").forEach(button => button.addEventListener("click", () => transform(button.dataset.mode!)));
source.addEventListener("input", () => { status.textContent = t("changeMode"); });
document.querySelector<HTMLButtonElement>("#paste")!.addEventListener("click", async () => { try { source.value = await readText(); source.focus(); status.textContent = t("pasted"); } catch { status.textContent = t("pasteError"); } });
copy.addEventListener("click", async () => { try { await writeText(result.value); status.textContent = t("copied"); } catch { status.textContent = t("copyError"); } });
document.querySelector<HTMLButtonElement>("#clear")!.addEventListener("click", () => { source.value = ""; result.value = ""; updateOutput(); status.textContent = t("cleared"); source.focus(); });
const toggle = document.querySelector<HTMLButtonElement>("#historyToggle")!;
toggle.addEventListener("click", () => { const opened = toggle.getAttribute("aria-expanded") !== "true"; toggle.setAttribute("aria-expanded", String(opened)); document.querySelector("#historyPanel")!.classList.toggle("open", opened); document.querySelector("#historyPanel")!.setAttribute("aria-hidden", String(!opened)); if (opened) renderHistory(); });
applyLanguage(language);
document.querySelector<HTMLButtonElement>("#minimize")!.addEventListener("click", () => { void appWindow.minimize(); });
document.querySelector<HTMLDivElement>("#windowTitlebar")!.addEventListener("mousedown", event => {
  if (event.button === 0 && !(event.target as HTMLElement).closest("button")) void appWindow.startDragging();
});
void listen<string>("language-changed", event => applyLanguage(event.payload));
void listen<string>("presentation-mode", event => applyPresentationMode(event.payload));
window.setInterval(() => {
  const entries = history();
  if (document.querySelector<HTMLButtonElement>("#historyToggle")!.getAttribute("aria-expanded") === "true") renderHistory();
}, 60_000);
