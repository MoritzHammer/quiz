// Farbe und Logo dieses Quiz einstellen.
import { api } from '/kit/js/api.js';
import { $, html, render } from '/kit/js/dom.js';
import { openModal } from '/kit/js/ui.js';
import { shrink } from '/mit/foto.js';
import { here } from '/mit/platz.js';

/** attempt(work): führt aus, zeigt Fehler und sagt, ob es geklappt hat. */
export function openLook({ color, logo }, attempt) {
  let image = logo;
  const modal = openModal({
    title: 'Farbe und Logo', size: 'small', focus: '#own-color',
    body: html`<form class="stack"><label class="checkbox-row"><input type="checkbox" id="own-color" ${color ? html`checked` : ''}><span>Eigene Farbe für Knöpfe und Rahmen</span></label>
      <div class="field" data-color><label for="color">Farbe</label><input class="input color-input" id="color" type="color" value="${color || '#1450b4'}"></div>
      <div class="field"><span class="field-label">Logo</span><div data-logo></div><p class="hint">Steht oben auf jedem Handy und auf dem großen Bildschirm. Am besten quadratisch.</p></div>
      <input type="file" accept="image/*" id="logo-file" aria-label="Logo aussuchen" hidden>
      <div class="form-actions"><button class="btn btn--primary">Speichern</button></div></form>`,
  });
  const [own, pick, file, host] = ['#own-color', '#color', '#logo-file', '[data-logo]'].map((sel) => $(sel, modal.el));
  const sync = () => { $('[data-color]', modal.el).hidden = !own.checked; };
  const draw = () => render(host, image ? html`<img class="logo-preview" src="/mit/bild/${image}?gross=1" alt="Dein Logo"><button type="button" class="btn" data-drop>Logo entfernen</button>` : html`<button type="button" class="btn" data-add>Bild aussuchen</button>`);
  sync();
  draw();
  own.addEventListener('change', sync);
  host.addEventListener('click', async (e) => {
    if (e.target.closest('[data-add]')) file.click();
    if (e.target.closest('[data-drop]') && await attempt(() => api.del(here('/api/spiel/logo')))) { image = null; draw(); $('[data-add]', host).focus(); }
  });
  file.addEventListener('change', async () => {
    const [chosen] = file.files;
    if (!chosen) return;
    $('[data-add]', host).textContent = 'Bild wird gesendet';
    await attempt(async () => { image = (await api.post(here('/api/spiel/logo'), await shrink(chosen, { size: 800 }))).image; });
    file.value = '';
    draw();
    // Der Knopf ist neu gezeichnet. Der Fokus bleibt im Fenster, sonst schließt Escape es nicht.
    $('button', host).focus();
  });
  $('form', modal.el).addEventListener('submit', async (e) => {
    e.preventDefault();
    if (await attempt(() => api.put(here('/api/spiel/farbe'), { color: own.checked ? pick.value : '' }))) modal.close();
  });
}
