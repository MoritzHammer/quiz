// Das eigene Bild: Gesicht aussuchen oder Foto zuschneiden, beim Beitreten und jederzeit danach.
import { api } from '/kit/js/api.js';
import { $, render } from '/kit/js/dom.js';
import { toast } from '/kit/js/ui.js';
import { avatar, AVATARS } from './avatar.js';
import { shrink } from './foto.js';
import { here } from './platz.js';
import { html, openModal, t } from './sprache.js';

const SIZE = 400;
const MAX_ZOOM = 5;
const clamp = (n, low, high) => Math.min(high, Math.max(low, n));

export const faceButtons = (chosen) => html`<div class="faces">${AVATARS.map((label) => t(label)).map((label, i) => html`<button type="button" data-face="${i}" aria-label="${label}" title="${label}" aria-pressed="${i === chosen}">${avatar(i)}</button>`)}</div>`;

/** Ausschnitt wählen: ziehen, mit zwei Fingern oder Regler zoomen. Ergibt ein quadratisches JPEG, oder null bei Abbruch. */
export async function cropPhoto(file) {
  // Erst verkleinern: Ein großes Original bei jeder Bewegung neu zu zeichnen, ruckelt.
  const img = Object.assign(new Image(), { src: URL.createObjectURL(await shrink(file, { size: 1600 })) });
  try { await img.decode(); } finally { URL.revokeObjectURL(img.src); }
  const modal = openModal({
    title: t('Ausschnitt wählen'), size: 'small', focus: '[data-use]',
    body: html`<div class="stack"><p class="body-copy">Verschieb das Foto und zoom mit zwei Fingern oder dem Regler.</p>
      <div class="crop"><canvas width="${SIZE}" height="${SIZE}" tabindex="0" role="img" aria-label="Dein Foto. Mit den Pfeiltasten verschieben."></canvas></div>
      <label class="field"><span>Zoom</span><input class="range" type="range" min="1" max="${MAX_ZOOM}" step="0.01" value="1"></label>
      <div class="form-actions"><button type="button" class="btn" data-close>Abbrechen</button><button type="button" class="btn btn--primary" data-use>Übernehmen</button></div></div>`,
  });
  const [canvas, slider] = [$('canvas', modal.el), $('.range', modal.el)];
  const pen = canvas.getContext('2d');
  const { naturalWidth: w, naturalHeight: h } = img;
  const cover = SIZE / Math.min(w, h);
  let zoom = 1;
  // Der Punkt des Fotos, der in der Mitte liegt.
  let [x, y] = [w / 2, h / 2];

  const draw = () => {
    const half = SIZE / 2 / (cover * zoom);
    x = clamp(x, half, w - half);
    y = clamp(y, half, h - half);
    pen.fillStyle = '#fff'; // kit-ok: Hintergrund für durchsichtige Bilder, ein JPEG kennt keine
    pen.fillRect(0, 0, SIZE, SIZE);
    pen.drawImage(img, x - half, y - half, half * 2, half * 2, 0, 0, SIZE, SIZE);
    slider.value = String(zoom);
  };
  const move = (dx, dy) => { x -= dx / (cover * zoom); y -= dy / (cover * zoom); };
  /** Zoomt so, dass der Punkt (px, py) der Fläche an seiner Stelle bleibt. */
  const zoomTo = (next, px = SIZE / 2, py = SIZE / 2) => {
    const before = cover * zoom;
    zoom = clamp(next, 1, MAX_ZOOM);
    const after = cover * zoom;
    x += (px - SIZE / 2) * (1 / before - 1 / after);
    y += (py - SIZE / 2) * (1 / before - 1 / after);
  };
  draw();

  const fingers = new Map();
  const at = (e) => { const box = canvas.getBoundingClientRect(); return [((e.clientX - box.left) * SIZE) / box.width, ((e.clientY - box.top) * SIZE) / box.height]; };
  /** Mitte der Finger und ihr Abstand. */
  const grip = () => {
    const [a, b = a] = [...fingers.values()];
    return { mid: [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], gap: Math.hypot(a[0] - b[0], a[1] - b[1]) };
  };
  canvas.addEventListener('pointerdown', (e) => { if (fingers.size < 2) { canvas.setPointerCapture(e.pointerId); fingers.set(e.pointerId, at(e)); } });
  canvas.addEventListener('pointermove', (e) => {
    if (!fingers.has(e.pointerId)) return;
    const old = grip();
    fingers.set(e.pointerId, at(e));
    const now = grip();
    move(now.mid[0] - old.mid[0], now.mid[1] - old.mid[1]);
    if (old.gap > 0 && now.gap > 0) zoomTo((zoom * now.gap) / old.gap, ...now.mid);
    draw();
  });
  for (const type of ['pointerup', 'pointercancel']) canvas.addEventListener(type, (e) => fingers.delete(e.pointerId));
  canvas.addEventListener('wheel', (e) => { e.preventDefault(); zoomTo(zoom * Math.exp(-e.deltaY / 400), ...at(e)); draw(); }, { passive: false });
  canvas.addEventListener('keydown', (e) => {
    const step = { ArrowLeft: [20, 0], ArrowRight: [-20, 0], ArrowUp: [0, 20], ArrowDown: [0, -20] }[e.key];
    if (step) { e.preventDefault(); move(...step); draw(); }
  });
  slider.addEventListener('input', () => { zoomTo(Number(slider.value)); draw(); });
  $('[data-use]', modal.el).addEventListener('click', () => canvas.toBlob((blob) => modal.close(blob), 'image/jpeg', 0.85));
  return modal.done;
}

/** Bild ändern, wenn man schon dabei ist. Der neue Stand kommt danach vom Server. */
export function openPicture(me, send) {
  const modal = openModal({
    title: t('Dein Bild'), size: 'small', focus: '[data-pick]',
    body: html`<div class="stack"><button type="button" class="btn is-big" data-pick>Eigenes Foto</button><input type="file" accept="image/*" hidden><p class="body-copy">Oder nimm ein Gesicht:</p>${faceButtons(me.image ? null : me.avatar)}</div>`,
  });
  const input = $('input', modal.el);
  modal.el.addEventListener('click', async (e) => {
    const btn = e.target.closest('button');
    if (btn?.matches('[data-pick]')) input.click();
    if (btn?.dataset.face && await send(btn, () => api.post(here('/mit/api/avatar'), { avatar: Number(btn.dataset.face) }))) modal.close();
  });
  input.addEventListener('change', async () => {
    const blob = await pickedPhoto(input);
    if (blob && await send($('[data-pick]', modal.el), () => api.post(here('/mit/api/bild'), blob))) modal.close();
  });
}

/** Das gewählte Foto, zugeschnitten. Meldet selbst, wenn es sich nicht lesen lässt. */
export async function pickedPhoto(input) {
  const [file] = input.files;
  // Leeren, damit man dasselbe Foto noch einmal nehmen kann.
  input.value = '';
  if (!file) return null;
  try { return await cropPhoto(file); } catch (err) { toast(err.message, { kind: 'error' }); return null; }
}

/** Oben rechts: Punkte und das eigene Bild als Knopf. Neu gezeichnet nur, wenn sich etwas ändert, sonst ginge ein Tipp verloren. */
export function badge(el) {
  let shown = '';
  return (content) => { if (shown !== String(content)) { shown = String(content); render(el, content); } };
}
