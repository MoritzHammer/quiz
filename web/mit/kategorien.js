// Kategorien über den geheimen Link ansehen, ergänzen und ändern. Der Schlüssel steht hinter dem #.
import { api } from '/kit/js/api.js';
import { $, html, render } from '/kit/js/dom.js';
import { initTheme } from '/kit/js/theme.js';
import { haptic } from '/kit/js/touch.js';
import { openModal, toast } from '/kit/js/ui.js';

initTheme();
const root = $('#view-root');
const path = () => `/mit/api/kategorien/${encodeURIComponent(location.hash.slice(1) || 'keiner')}`;

function edit(item) {
  const modal = openModal({
    title: item ? 'Kategorie ändern' : 'Neue Kategorie', size: 'small', focus: '#title',
    body: html`<form class="stack">
      <div class="field"><label for="title">Name</label><input class="input" id="title" required maxlength="40" autocomplete="off" value="${item?.title}"></div>
      <div class="field"><label for="hint">Hinweis oder Beispiel, steht beim Schreiben dabei</label><textarea class="textarea" id="hint" maxlength="160">${item?.hint}</textarea></div>
      <div class="form-actions"><button class="btn btn--primary">Speichern</button></div></form>`,
  });
  $('form', modal.el).addEventListener('submit', async (e) => {
    e.preventDefault();
    e.submitter.disabled = true;
    const body = { title: $('#title', modal.el).value, hint: $('#hint', modal.el).value };
    try {
      await (item ? api.put(`${path()}/${item.id}`, body) : api.post(path(), body));
      modal.close();
      haptic('success');
      await start();
    } catch (err) { e.submitter.disabled = false; toast(err.status === 404 ? 'Der Link ist abgeschaltet, oder die Kategorie gibt es nicht mehr.' : err.message, { kind: 'error' }); }
  });
}

async function start() {
  try {
    const items = await api.get(path());
    render(root, html`<div class="stack"><h1 class="section-title">Kategorien</h1>
      <p class="body-copy">Zu diesen Kategorien denken sich alle beim Silvesterquiz Fragen aus. Tippe auf eine, um sie zu ändern.</p>
      <button type="button" class="btn btn--primary is-big" data-new>Neue Kategorie</button>
      <ul class="list">${items.map((c) => html`<li><button type="button" class="list-row" data-id="${c.id}"><span class="grow idea"><span class="list-row-title">${c.title}</span>${c.hint ? html`<span class="meta-label">${c.hint}</span>` : ''}</span></button></li>`)}</ul></div>`);
    root.onclick = (e) => {
      const btn = e.target.closest('button');
      if (btn?.matches('[data-new]')) edit(null);
      if (btn?.dataset.id) edit(items.find((c) => c.id === Number(btn.dataset.id)));
    };
  } catch (err) {
    render(root, html`<div class="state-box"><h1 class="section-title">Kein Zugang</h1><p class="body-copy">${err.status === 404 ? 'Dieser Link ist abgeschaltet oder unvollständig.' : err.message}</p><button type="button" class="btn" data-again>Noch einmal versuchen</button></div>`);
    root.onclick = (e) => { if (e.target.closest('[data-again]')) start(); };
  }
}
addEventListener('hashchange', start);
start();
