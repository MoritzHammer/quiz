// Verbindung zum laufenden Spiel und die Teile der Oberfläche, die Bildschirm und Handy gemeinsam haben.
import { $, render } from '/kit/js/dom.js';
import { t } from './sprache.js';

/** So lange darf die Verbindung fehlen, bevor es jemand zu sehen bekommt. */
const PATIENCE = 6000;

let offset = 0;
/** Uhr des Servers. Die Uhren der Handys gehen gern ein paar Sekunden falsch. */
export const serverNow = () => Date.now() + offset;

/** Der neueste Stand. Gibt das Admin-Handy mehr Zeit, liest die laufende Uhr hier das neue Ende. */
let newest = null;
/** Woran painter merkt, dass die Zeiten neu sind. Mehr Zeit allein zeichnet nichts neu, sonst wäre Eingetipptes weg. */
export const timing = (s) => s.ends_at - (s.extra ?? 0);

/**
 * Hört mit, bis signal abbricht. onState(stand) bei jeder Änderung, onGone() wenn das Spiel weg ist,
 * onLost(true|false) wenn die Verbindung länger fehlt oder wieder da ist. Kurze Abrisse unterwegs, etwa bei Cloudflare,
 * behebt der Browser in etwa einer Sekunde. Davon muss niemand etwas merken.
 */
export function live(url, { onState, onGone, onLost, signal }) {
  let source = null;
  let timer = null;
  let hiddenAt = 0;
  let missing = null;
  const lost = () => { missing ??= setTimeout(() => onLost(true), PATIENCE); };
  const back = () => { clearTimeout(missing); missing = null; onLost(false); };
  const open = () => {
    source?.close();
    clearTimeout(timer);
    if (signal.aborted) return;
    const mine = new EventSource(url);
    source = mine;
    mine.addEventListener('stand', (e) => {
      const state = JSON.parse(e.data);
      offset = state.now - Date.now();
      delete state.now;
      back();
      newest = state;
      onState(state);
    });
    mine.addEventListener('weg', () => { mine.close(); back(); onGone(); });
    mine.addEventListener('error', () => {
      if (source !== mine) return;
      lost();
      // Nach einem Fehlerstatus, etwa beim Neustart des Servers, versucht es der Browser nicht von selbst wieder.
      if (mine.readyState === EventSource.CLOSED) timer = setTimeout(open, 2000);
    });
  };
  // Ein gesperrtes iPhone kappt die Verbindung, ohne es zu melden.
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) hiddenAt = Date.now();
    else if (Date.now() - hiddenAt > 3000 && source?.readyState !== EventSource.CLOSED) open();
  }, { signal });
  signal.addEventListener('abort', () => { clearTimeout(timer); clearTimeout(missing); source?.close(); });
  open();
}

/**
 * Zeichnet eine Ansicht nur neu, wenn `key` wechselt. Sonst nur die Teile, deren Inhalt anders ist: So flackert nichts,
 * und der Fokus bleibt. parts: { name: html`…` } für Elemente mit data-part="name".
 */
export function painter(root) {
  let current = null;
  let shown = {};
  return (key, page, parts = {}) => {
    const fresh = key !== current;
    if (fresh) { render(root, page()); current = key; shown = {}; }
    for (const [name, content] of Object.entries(parts)) {
      if (shown[name] === String(content)) continue;
      shown[name] = String(content);
      render($(`[data-part="${name}"]`, root), content);
    }
    return fresh;
  };
}

/** Lässt Zahl und Balken laufen, solange el in der Seite steht. onOpen, sobald man antworten darf, onLate in jeder der letzten fünf Sekunden. */
export function countdown(el, { step, opens_at: opens, ends_at: until }, onOpen = () => {}, onLate = () => {}) {
  let open = false;
  let last = 6;
  const number = $('[data-seconds]', el);
  const tick = () => {
    if (!el.isConnected) { clearInterval(timer); return; }
    const now = serverNow();
    const ends = newest?.step === step ? newest.ends_at : until;
    if (!open && now >= opens) { open = true; onOpen(); }
    const left = Math.max(0, Math.min(ends - now, ends - opens));
    const seconds = Math.ceil(left / 1000);
    if (seconds < last && seconds > 0) { last = seconds; onLate(); }
    number.textContent = String(seconds);
    el.classList.toggle('is-ending', left <= 5000);
    el.style.setProperty('--left', `${(left / (ends - opens)) * 100}%`);
  };
  const timer = setInterval(tick, 100);
  tick();
}

/** Zählt in el bis zum Zeitpunkt until herunter. Danach steht dort wish, und onZero läuft einmal. onLate: jede der letzten zehn Sekunden. */
export function untilMidnight(el, until, wish, onZero = () => {}, onLate = () => {}) {
  const tick = () => {
    if (!el.isConnected) { clearInterval(timer); return; }
    const left = Math.ceil((until - serverNow()) / 1000);
    if (left > 0) {
      const text = left > 60 ? `${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}` : String(left);
      if (el.textContent !== text) { el.textContent = text; if (left <= 10) onLate(); }
      return;
    }
    clearInterval(timer);
    el.classList.add('is-over');
    el.textContent = wish || t('Frohes neues Jahr!');
    onZero();
  };
  const timer = setInterval(tick, 100);
  tick();
}

/** Solange gespielt wird, soll der Bildschirm nicht einschlafen. Geht nur über https oder localhost, sonst eben nicht. */
export function stayAwake(signal) {
  let lock = null;
  const ask = async () => { try { if (!document.hidden && !signal.aborted) lock = await navigator.wakeLock?.request('screen'); } catch { lock = null; } };
  // Das Betriebssystem gibt die Sperre frei, sobald die Seite im Hintergrund ist.
  document.addEventListener('visibilitychange', ask, { signal });
  signal.addEventListener('abort', () => lock?.release());
  ask();
}
