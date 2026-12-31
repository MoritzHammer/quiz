// „Mitspieler, Countdown und mehr“ am Admin-Handy: alles aus dem Menü des großen Bildschirms, was dieses Quiz betrifft.
import { api } from '/kit/js/api.js';
import { html } from '/kit/js/dom.js';
import { confirmDialog, openModal } from '/kit/js/ui.js';
import { openPin } from './aushang.js';
import { openLook } from './aussehen.js';
import { openCountdown } from './countdown.js';
import { byPhone, host } from './platz.js';
import { rulesList } from './regeln.js';
import { attempt, invitation, openName, openPlayers, openRules, pickCategories, share } from './steuern.js';

export async function openMore() {
  byPhone();
  const state = await api.get(host('/api/spiel'));
  // Der Platz mit der Rolle ist dieses Handy.
  const { phase, paused, players, admin: me } = state;
  const [lobby, over] = [phase === 'lobby', phase === 'ende'];
  const items = [
    ['players', 'Mitspieler', () => openPlayers({ players, me })],
    !over && ['countdown', 'Countdown einstellen', () => openCountdown(state, attempt)],
    !over && !paused && state.rules.midnight && state.midnight && ['trial', 'Countdown ausprobieren', () => attempt(() => api.post(host('/api/spiel/pause'), { on: true, trial: true }))],
    lobby && ['rules', 'Einstellungen', () => openRules(state)],
    lobby && ['categories', 'Kategorien aussuchen', () => pickCategories(state.categories, 'Speichern', (titles) => api.put(host('/api/spiel/kategorien'), { categories: titles }))],
    !over && ['link', 'Link zum Mitspielen verschicken', () => share(`${state.link}#${state.code}`, invitation(state))],
    !over && ['pin', 'Mit PIN beitreten lassen', () => openPin(state, attempt)],
    !over && ['name', 'Name ändern', () => openName(state)],
    !over && ['look', 'Farbe und Logo', () => openLook(state, attempt)],
    ['explain', 'Regeln', () => openModal({ title: 'So geht es', body: rulesList(state.rules) })],
  ].filter(Boolean);
  const modal = openModal({
    title: 'Spielleitung', size: 'small',
    body: html`<ul class="list">${items.map(([key, label]) => html`<li><button type="button" class="list-row" data-more="${key}"><span class="grow list-row-title">${label}</span></button></li>`)}</ul>
      <div class="form-actions"><button type="button" class="btn btn--danger" data-more="end">Spiel beenden</button></div>`,
  });
  const end = async () => {
    if (await confirmDialog({ title: 'Spiel für alle beenden?', message: 'Alle Handys und der große Bildschirm sind dann raus. Das Quiz kommt mit Spielstand, Fragen und Fotos ins Archiv. Zurückholen geht nur am großen Bildschirm.', confirmLabel: 'Für alle beenden', danger: true })) await attempt(() => api.del(host('/api/spiel')));
  };
  modal.el.addEventListener('click', (e) => {
    const key = e.target.closest('[data-more]')?.dataset.more;
    if (!key) return;
    modal.close();
    if (key === 'end') end(); else items.find((i) => i[0] === key)[2]();
  });
}
