// Fotos vom Handy verkleinern. Spart Datenvolumen, und das Original verlässt das Handy nie.
import { api } from '/kit/js/api.js';
import { $, render } from '/kit/js/dom.js';
import { here } from './platz.js';
import { html, t } from './sprache.js';

/** Das ganze Bild, die längere Seite höchstens size Pixel. */
export async function shrink(file, { size }) {
  const img = Object.assign(new Image(), { src: URL.createObjectURL(file) });
  try {
    await img.decode();
    const { naturalWidth: w, naturalHeight: h } = img;
    const scale = Math.min(1, size / Math.max(w, h));
    const canvas = Object.assign(document.createElement('canvas'), { width: Math.round(w * scale), height: Math.round(h * scale) });
    const ink = canvas.getContext('2d');
    // Durchsichtiges würde sonst schwarz.
    ink.fillStyle = 'white';
    ink.fillRect(0, 0, canvas.width, canvas.height);
    ink.drawImage(img, 0, 0, canvas.width, canvas.height);
    return await new Promise((done, fail) => { canvas.toBlob((blob) => (blob ? done(blob) : fail(new Error())), 'image/jpeg', 0.85); });
  } catch {
    throw new Error(t('Dieses Bild lässt sich nicht lesen. Nimm ein anderes.'));
  } finally { URL.revokeObjectURL(img.src); }
}

/** Ein Foto im Formular: aufnehmen oder aussuchen, ansehen, wieder entfernen. add: Text des Knopfs, get und set: das Bild, input: das Dateifeld. */
export function photoField({ form, input, add, alt, get, set, send }) {
  const host = $('[data-photo]', form);
  const show = () => render(host, get()
    ? html`<img class="photo" src="/mit/bild/${get()}?gross=1" alt="${alt}"><button type="button" class="btn" data-drop>Foto entfernen</button>`
    : html`<button type="button" class="btn" data-add>${add}</button>`);
  show();
  host.addEventListener('click', (e) => {
    if (e.target.closest('[data-add]')) input.click();
    if (e.target.closest('[data-drop]')) { set(null); show(); }
  });
  input.addEventListener('change', async () => {
    const [file] = input.files;
    if (!file) return;
    const btn = $('[data-add]', host);
    btn.textContent = t('Foto wird gesendet');
    await send(btn, async () => { set((await api.post(here('/mit/api/foto'), await shrink(file, { size: 1200 }))).image); });
    input.value = '';
    if (host.isConnected) show();
  });
}
