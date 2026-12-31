import { expect, test } from '@playwright/test';
import { designProblems, designTests } from '../../kit/design.mjs';

const TRICKY = '<img src=x onerror=alert(1)> Donaudampfschifffahrt';
const PHONE = { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, locale: 'de-DE' };

/** Ein eigenes Handy je Mitspieler, mit eigenem Cookie. Meldet Fehler der Seite. */
async function joinPhone(browser, baseURL, code, name, errors) {
  const context = await browser.newContext({ ...PHONE, baseURL });
  const phone = await context.newPage();
  phone.on('pageerror', (e) => errors.push(`${name}: ${e}`));
  await phone.goto(`/mit#${code}`);
  // Beim ersten Öffnen steht da, wie es geht.
  await phone.getByRole('button', { name: 'Alles klar' }).click();
  await phone.getByLabel('Dein Name').fill(name);
  return phone;
}

/** Manche Kategorien bringen ihre Frage schon mit. Hier schreiben alle eine eigene. */
async function ownQuestion(phone) {
  await phone.locator('#title').waitFor({ state: 'attached' });
  const own = phone.getByRole('button', { name: 'Eigene Frage schreiben' });
  if (await own.isVisible()) await own.click();
}

async function writeAll(phone, name, tasks) {
  for (let i = 0; i < tasks; i++) {
    await expect(phone.getByText(`Schritt ${i + 1} von ${tasks + 1}`)).toBeVisible();
    await ownQuestion(phone);
    await phone.getByLabel('Deine Frage').fill(`${name} fragt ${i + 1}: ${TRICKY}`);
    for (const [n, text] of ['Richtig', 'Falsch A', 'Falsch B', 'Falsch C'].entries()) await phone.getByLabel(`Antwort ${n + 1}`, { exact: true }).fill(text);
    await phone.getByRole('button', { name: 'Speichern' }).click();
  }
  await phone.getByLabel(/^Wahrheit:/).fill(`Wahrheit von ${name}`);
  await phone.getByLabel(/^Pflicht:/).fill(`Pflicht von ${name}`);
  await phone.getByRole('button', { name: 'Speichern' }).click();
  await expect(phone.getByRole('heading', { name: 'Alles fertig' })).toBeVisible();
}

test('Ein ganzer Abend: beitreten, schreiben, tippen, Strafen, Siegerehrung', async ({ page, browser, baseURL }) => {
  test.setTimeout(240_000);
  const errors = [];
  page.on('pageerror', (e) => errors.push(`Bildschirm: ${e}`));
  const check = async (p, where) => {
    // Erst messen, wenn kein Farbwechsel mehr läuft, auch nicht unter dem Mauszeiger.
    await p.mouse.move(0, 0);
    await p.evaluate(() => Promise.allSettled(document.getAnimations().map((a) => a.finished)));
    expect({ [where]: await designProblems(p) }).toEqual({ [where]: [] });
  };
  await page.goto('/');
  const setup = page.getByRole('dialog');
  await setup.getByRole('button', { name: 'Fertig', exact: true }).click();
  await page.getByRole('button', { name: 'Kategorien aussuchen' }).click();
  const picker = page.getByRole('dialog');
  await expect(picker.getByRole('button', { name: 'Spiel eröffnen (10)' })).toBeEnabled();
  expect(await designProblems(page)).toEqual([]);
  // Nur eine der alten Kategorien, alle neuen abgewählt.
  await picker.getByText(/^Mehr Kategorien/).click();
  await picker.getByLabel('Jugendsünden').check();
  for (const value of await picker.locator('input:checked').evaluateAll((all) => all.map((i) => i.value))) if (value !== 'Jugendsünden') await picker.getByLabel(value, { exact: true }).uncheck();
  await picker.getByRole('button', { name: 'Spiel eröffnen (1)' }).click();
  const code = await page.locator('.stage-code').innerText();
  expect(code).toMatch(/^[A-HJ-NP-Z]{4}$/);
  await expect(page.getByRole('img', { name: 'QR-Code' })).toHaveJSProperty('complete', true);
  await expect(page.getByRole('button', { name: 'Spiel starten' })).toBeDisabled();

  const menu = async (name) => {
    await page.getByRole('button', { name: 'Menü' }).click();
    await page.getByRole('dialog').getByRole('button', { name, exact: true }).click();
  };
  await menu('Einstellungen');
  await expect(page.getByLabel('Timer je Frage')).toHaveValue('15');
  await page.getByLabel('Timer je Frage').selectOption('10');
  await page.getByLabel('Fragen, die jeder schreibt').selectOption('1');
  await expect(page.getByLabel(/^Joker/)).toBeChecked();
  await page.getByLabel('Überraschungen zwischendurch').selectOption('0');
  await expect(page.getByLabel(/^Schlagzeilen/)).toBeChecked();
  await page.getByLabel(/^Schlagzeilen/).uncheck();
  await page.getByRole('button', { name: 'Speichern' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);

  const names = ['Anna', 'Ben', 'Cem'];
  const phones = [];
  for (const name of names) phones.push(await joinPhone(browser, baseURL, code, name, errors));
  await check(phones[0], 'Beitreten');
  await phones[0].locator('#photo').setInputFiles('../../web/icons/icon-192.png');
  await expect(phones[0].getByRole('dialog', { name: 'Ausschnitt wählen' })).toBeVisible();
  await check(phones[0], 'Zuschneiden');
  const crop = phones[0].locator('.crop canvas');
  const pixels = () => crop.evaluate((c) => c.toDataURL());
  const whole = await pixels();
  await phones[0].getByLabel('Zoom').fill('3');
  const zoomed = await pixels();
  expect(zoomed).not.toBe(whole);
  await crop.hover();
  await phones[0].mouse.down();
  await phones[0].mouse.move(60, 300);
  await phones[0].mouse.up();
  expect(await pixels()).not.toBe(zoomed);
  await phones[0].getByRole('button', { name: 'Übernehmen' }).click();
  await expect(phones[0].getByRole('button', { name: 'Anderes Foto' })).toBeVisible();
  for (const [i, phone] of phones.entries()) {
    await phone.getByRole('button', { name: 'Mitspielen' }).click();
    await expect(phone.getByRole('heading', { name: `Du bist dabei, ${names[i]}` })).toBeVisible();
  }
  await expect(page.getByText('3 dabei')).toBeVisible();
  await expect(page.locator('.people img.face').first()).toHaveJSProperty('naturalWidth', 360);
  await phones[2].getByRole('heading', { name: 'Du bist dabei, Cem' }).waitFor();
  // Das Bild lässt sich auch später noch ändern.
  await phones[1].getByRole('button', { name: 'Bild ändern', exact: true }).click();
  await check(phones[1], 'Bild ändern');
  await phones[1].getByRole('dialog').getByRole('button', { name: 'Blauer Kreis, zwinkert' }).click();
  await expect(phones[1].locator('.big-face .face--blue')).toBeVisible();
  await phones[1].getByRole('button', { name: 'Dein Bild ändern' }).click();
  await phones[1].getByRole('dialog').locator('input[type=file]').setInputFiles('../../web/icons/icon-192.png');
  await phones[1].getByRole('button', { name: 'Übernehmen' }).click();
  await expect(phones[1].locator('.big-face img')).toBeVisible();
  // Anderes Gerät, während das alte noch verbunden ist: Cem steigt mit einem anderen Handy wieder ein.
  const old = phones[2];
  phones[2] = await joinPhone(browser, baseURL, code, 'egal', errors);
  await phones[2].reload();
  await phones[2].getByRole('button', { name: 'Ich bin schon dabei' }).click();
  await expect(phones[2].getByRole('heading', { name: 'Wer bist du?' })).toBeVisible();
  await check(phones[2], 'Wiedereinstieg');
  await phones[2].getByRole('button', { name: 'Cem' }).click();
  await phones[2].getByRole('button', { name: 'Ja, weiterspielen' }).click();
  await expect(phones[2].getByRole('heading', { name: 'Du bist dabei, Cem' })).toBeVisible();
  await expect(old.getByRole('heading', { name: 'Mitspielen' })).toBeVisible();
  await old.context().close();
  await expect(page.getByText('3 dabei')).toBeVisible();
  // Neu geladen ist man noch derselbe.
  await phones[1].reload();
  await expect(phones[1].getByRole('heading', { name: 'Du bist dabei, Ben' })).toBeVisible();
  await check(page, 'Lobby');
  // Ein Emoji fliegt mit Namen über den großen Bildschirm.
  await phones[0].getByRole('button', { name: /^Applaus/ }).click();
  await expect(page.locator('.fly')).toContainText('Anna');

  await page.getByRole('button', { name: 'Spiel starten' }).click();
  await expect(phones[0].getByRole('heading', { name: 'Kurz zuhören' })).toBeVisible();
  await expect(page.locator('.rule:visible')).toContainText('Denkt euch was aus');
  await check(page, 'Erklärung');
  for (const title of ['Tippt am Handy', 'Manchmal wird abgestimmt', 'Wer falsch liegt', 'Wahrheit, Pflicht oder trinken', 'Die Gruppe urteilt', 'Ein Joker für jeden', 'Trinkpartner und Wetten', 'Rechnet mit allem']) {
    await page.getByRole('button', { name: 'Weiter' }).click();
    await expect(page.locator('.rule:visible')).toHaveCount(1);
    await expect(page.locator('.rule:visible')).toContainText(title);
  }
  await page.getByRole('button', { name: 'Weiter' }).click();
  // Ein Entwurf übersteht das Neuladen.
  await ownQuestion(phones[0]);
  await phones[0].getByLabel('Deine Frage').fill('Angefangen');
  await phones[0].locator('#question-photo').setInputFiles('../../web/icons/icon-192.png');
  await expect(phones[0].getByRole('img', { name: 'Dein Foto zur Frage' })).toBeVisible();
  await phones[0].reload();
  await expect(phones[0].getByLabel('Deine Frage')).toHaveValue('Angefangen');
  await expect(phones[0].getByRole('img', { name: 'Dein Foto zur Frage' })).toBeVisible();
  await check(phones[0], 'Schreiben');
  for (const [i, phone] of phones.entries()) await writeAll(phone, names[i], 1);
  await expect(page.getByText('3 von 3')).toBeVisible();
  await check(page, 'Bildschirm beim Schreiben');
  await page.getByRole('button', { name: 'Spielphase starten' }).click();
  await expect(page.getByRole('heading', { name: 'Trinkpartner' })).toBeVisible();
  const pair = (await page.locator('.draw .chip').allInnerTexts()).map((t) => t.trim());
  await expect(phones[names.indexOf(pair[0])].getByRole('heading', { name: `Du und ${pair[1]}` })).toBeVisible();
  await check(page, 'Trinkpartner');
  await page.getByRole('button', { name: 'Prost', exact: true }).click();
  await expect(page.getByText('Kategorie 1 von 1')).toBeVisible();
  await check(page, 'Kategorie');
  await page.keyboard.press('w');
  /** Hat der Verlierer einen Trinkpartner, ist der jetzt mit dran. */
  const together = async (loser) => {
    if (!pair.includes(loser)) return;
    const mate = phones[names.indexOf(pair.find((n) => n !== loser))];
    await expect(mate.getByText(`Weil ${loser} dran ist`)).toBeVisible();
    await page.getByRole('button', { name: 'Weiter' }).click();
  };

  for (let round = 0; round < 3; round++) {
    if (round === 2) {
      await expect(page.getByRole('heading', { name: 'Wetten?' })).toBeVisible();
      await check(page, 'Wette');
      for (const phone of phones) {
        await expect(phone.getByRole('heading', { name: /^(Keine Wette für dich|Schaffst du die nächste Frage\?)$/ })).toBeVisible();
        const skip = phone.getByRole('button', { name: 'Lieber nicht' });
        if (await skip.count()) { await check(phone, 'Setzen'); await skip.click(); }
      }
    }
    await expect(page.getByText(round < 2 ? `Frage ${round + 1} von 3` : 'Letzte Frage, zählt doppelt')).toBeVisible();
    const title = await page.locator('.stage-question').innerText();
    expect(title).toContain(TRICKY);
    const author = names.findIndex((n) => title.startsWith(n));
    const others = [0, 1, 2].filter((i) => i !== author);
    const [right, wrong] = others.map((i) => phones[i]);
    const loser = names[others[1]];
    await expect(phones[author].getByRole('heading', { name: 'Deine Frage' })).toBeVisible();
    // Nur Anna hat ein Foto zu ihrer Frage gemacht.
    for (const p of [page, right]) await expect(p.getByRole('img', { name: 'Foto zur Frage' })).toHaveCount(author ? 0 : 1);
    if (!author) await expect(page.getByRole('img', { name: 'Foto zur Frage' })).toHaveJSProperty('naturalWidth', 192);
    await expect(right.getByRole('button', { name: 'Richtig' })).toBeDisabled();
    // Auch mit Foto passen alle vier Antworten auf den großen Bildschirm, ohne zu scrollen.
    await expect(right.getByRole('button', { name: 'Richtig' })).toBeEnabled();
    await expect(page.locator('.stage-options .option').last()).toBeInViewport({ ratio: 1 });
    await right.getByRole('button', { name: 'Richtig' }).click();
    await expect(page.getByText('1 von 2 getippt')).toBeVisible();
    if (!round) {
      await check(page, 'Frage');
      await check(wrong, 'Tippen');
      // Pause: Die Zeit steht, danach geht dieselbe Frage weiter.
      await menu('Pause');
      await expect(page.getByRole('heading', { name: 'Pause' })).toBeVisible();
      await expect(wrong.getByRole('heading', { name: 'Pause' })).toBeVisible();
      await check(page, 'Pause');
      await page.getByRole('button', { name: 'Weiterspielen' }).click();
      await expect(right.getByRole('button', { name: 'Richtig' })).toHaveClass(/is-mine/);
    }
    await wrong.getByRole('button', { name: 'Falsch A' }).click();
    // Haben alle getippt, wartet niemand auf den Timer.
    await expect(page.getByText('1 von 2 lag richtig')).toBeVisible();
    await expect(page.locator('.stage-from')).toHaveText(`Frage von${names[author]}`);
    await expect(right.getByRole('heading', { name: 'Richtig' })).toBeVisible();
    await expect(wrong.getByRole('heading', { name: 'Falsch' })).toBeVisible();
    if (!round) { await check(page, 'Auswertung'); await check(right, 'Richtig'); await check(wrong, 'Falsch'); }
    await page.getByRole('button', { name: 'Weiter' }).click();
    await expect(wrong.getByRole('heading', { name: 'Du bist dran' })).toBeVisible();
    await expect(page.getByRole('heading', { name: `${loser} ist dran` })).toBeVisible();
    if (round === 0) {
      await check(page, 'Strafe');
      await check(wrong, 'Strafe wählen');
      // Die Gruppe urteilt: nicht geschafft, also doch die kleine Aufgabe.
      await wrong.getByRole('button', { name: 'Wahrheit' }).click();
      await expect(page.getByText(/^Wahrheit von /)).toBeVisible();
      await expect(wrong.getByText('Die anderen urteilen')).toBeVisible();
      await check(right, 'Urteilen');
      await right.getByRole('button', { name: 'Nicht geschafft' }).click();
      await phones[author].getByRole('button', { name: 'Nicht geschafft' }).click();
      await expect(page.getByText('Die Gruppe sagt: nicht geschafft!')).toBeVisible();
      await wrong.getByRole('button', { name: 'Weiter' }).click();
      await expect(page.getByText('Nicht geschafft', { exact: true })).toBeVisible();
      await wrong.getByRole('button', { name: 'Erledigt' }).click();
      await together(loser);
    } else if (round === 1) {
      await page.getByRole('button', { name: 'Pflicht' }).click();
      await expect(page.getByText(/^Pflicht von /)).toBeVisible();
      await wrong.getByRole('button', { name: 'Lieber: Kleine Aufgabe' }).click();
      await expect(page.getByText('Kleine Aufgabe')).toBeVisible();
      await page.getByRole('button', { name: 'Weiter' }).click();
      await together(loser);
    } else {
      // Joker: Die Strafe trifft jetzt den, der die Frage geschrieben hat.
      await wrong.getByRole('button', { name: /^Joker/ }).click();
      await check(wrong, 'Joker');
      await wrong.getByRole('button', { name: names[author] }).click();
      await expect(page.getByRole('heading', { name: `${names[author]} ist dran` })).toBeVisible();
      await expect(page.getByText(`${loser} hat den Joker gezogen`)).toBeVisible();
      await phones[author].getByRole('button', { name: 'Pflicht' }).click();
      for (const p of [right, wrong]) await p.getByRole('button', { name: 'Geschafft', exact: true }).click();
      await phones[author].getByRole('button', { name: 'Weiter' }).click();
    }
  }
  await expect(page.getByText('Mutigste Seele')).toBeVisible();
  await check(page, 'Preise');
  await expect(phones[0].getByRole('heading', { name: 'Es gibt Preise' })).toBeVisible();
  for (let i = 0; i < 6 && await page.getByRole('heading', { name: 'Siegerehrung' }).count() === 0; i++) {
    const before = await page.locator('[data-body]').innerHTML();
    await page.getByRole('button', { name: 'Weiter' }).click();
    await expect.poll(() => page.locator('[data-body]').innerHTML()).not.toBe(before);
  }
  // Von unten nach oben: Der letzte Platz ist zuerst zu sehen.
  await expect(page.locator('.rank.is-in')).toHaveCount(1);
  await expect(page.locator('.rank').last()).toHaveClass(/is-in/);
  await expect(page.getByRole('heading', { name: / gewinnt!$| gewinnen!$/ })).toBeVisible({ timeout: 15_000 });
  await expect(page.locator('.rank.is-in')).toHaveCount(3);

  await menu('Spiel beenden');
  await page.getByRole('alertdialog').getByRole('button', { name: 'Spiel beenden' }).click();
  await expect(page.getByRole('button', { name: 'Kategorien aussuchen' })).toBeVisible();
  await expect(phones[2].getByRole('heading', { name: 'Mitspielen' })).toBeVisible();
  expect(errors).toEqual([]);
  for (const phone of phones) await phone.context().close();
});

test('Karte anlegen, finden, löschen und zurückholen', async ({ page }) => {
  await page.goto('/#/karten');
  await expect(page.locator('.list-row')).toHaveCount(21);
  await page.getByRole('button', { name: 'Pflicht' }).click();
  await expect(page.locator('.list-row')).toHaveCount(20);
  await page.getByRole('button', { name: '+ Karte' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByLabel('Art')).toHaveValue('pflicht');
  await dialog.getByLabel('Text').fill(TRICKY);
  await dialog.getByRole('button', { name: 'Speichern' }).click();
  await expect(page.locator('.list-row').last()).toContainText(TRICKY);
  await page.goto('/#/suche?q=donau');
  await page.locator('[data-hits] a').click();
  await expect(dialog.getByLabel('Text')).toHaveValue(TRICKY);
  await dialog.getByRole('button', { name: 'Löschen' }).click();
  await expect(page.locator('.list-row')).toHaveCount(20);
  await page.getByRole('button', { name: 'Rückgängig' }).click();
  await expect(page.locator('.list-row')).toHaveCount(21);
});

test('Ohne gültigen Code kommt niemand hinein', async ({ browser, baseURL }) => {
  const context = await browser.newContext({ ...PHONE, baseURL });
  const phone = await context.newPage();
  await phone.goto('/mit');
  const help = phone.getByRole('dialog', { name: 'So geht’s' });
  await expect(help).toBeVisible();
  expect(await designProblems(phone)).toEqual([]);
  await help.getByRole('button', { name: 'Alles klar' }).click();
  // Nur beim ersten Mal von selbst, danach über den Knopf.
  await phone.reload();
  await expect(phone.getByLabel('Dein Name')).toBeVisible();
  await expect(help).toHaveCount(0);
  await phone.getByRole('button', { name: 'So geht’s' }).click();
  await help.getByRole('button', { name: 'Alles klar' }).click();
  await phone.getByLabel('Code vom Bildschirm').fill('ABCD');
  await phone.getByLabel('Dein Name').fill('Dora');
  await phone.getByRole('button', { name: 'Mitspielen' }).click();
  await expect(phone.getByText('Diesen Code gibt es gerade nicht.')).toBeVisible();
  await context.close();
});

test('Nichts kommt aus dem Internet, damit der Abend auch ohne Netz geht', async ({ page }) => {
  const foreign = [];
  page.on('request', (r) => { if (!/^(http:\/\/127\.0\.0\.1|data:|blob:)/.test(r.url())) foreign.push(r.url()); });
  for (const url of ['/', '/mit', '/#/karten']) { await page.goto(url); await page.waitForLoadState('networkidle'); }
  expect(foreign).toEqual([]);
});

test('Darstellung bleibt nach dem Neuladen, System folgt dem Gerät', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto('/#/mehr');
  const night = () => page.evaluate(() => document.documentElement.classList.contains('is-night'));
  await page.getByRole('button', { name: 'Nacht' }).click();
  await page.reload();
  expect(await night()).toBe(true);
  await expect(page.getByRole('button', { name: 'Nacht' })).toHaveAttribute('aria-pressed', 'true');
  await page.getByRole('button', { name: 'System' }).click();
  expect(await night()).toBe(false);
  await page.emulateMedia({ colorScheme: 'dark' });
  await expect.poll(night).toBe(true);
});

test('Skripte und Styles tragen die Version, damit kein Proxy alte zur neuen Seite liefert', async ({ page }) => {
  const plain = [];
  page.on('request', (r) => { if (/\.(js|css)$/.test(new URL(r.url()).pathname) && !/\?v=[0-9a-f]{16}$/.test(r.url())) plain.push(r.url()); });
  await page.goto('/');
  await expect(page.locator('#main h1')).toBeVisible();
  await page.evaluate(() => navigator.serviceWorker.ready);
  // Die Seiten am Handy genauso, sonst laufen nach einem Update zwei Versionen gemischt.
  for (const name of ['index', 'pin', 'kategorien', 'rueckblick']) {
    const resp = await page.goto(`/mit/${name}.html`);
    expect(resp.headers()['content-security-policy']).toBeTruthy();
    const again = await page.request.get(`/mit/${name}.html`, { headers: { 'if-none-match': resp.headers().etag } });
    expect(again.status()).toBe(304);
  }
  await page.goto('/mit/index.html');
  await expect(page.locator('#view-root h1')).toBeVisible();
  expect(plain).toEqual([]);
});

designTests(test, expect, ['#/', '#/karten', '#/karten?art=pflicht', '#/suche', '#/suche?q=e', '#/mehr', '#/settings', '#/settings/konto', '#/settings/darstellung', '#/settings/werkzeuge', '#/settings/hilfe', '#/settings/verwaltung', '#/gibt-es-nicht', 'mit/index.html']);

test('Kurz vor Mitternacht hält das Spiel an und zählt herunter', async ({ page }) => {
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  expect((await page.request.post('/api/spiel', { data: { midnight: Date.now() + 6000 } })).ok()).toBe(true);
  await page.goto('/#/');
  await expect(page.getByRole('timer')).toHaveText(/^[1-6]$/);
  await expect(page.getByText('Frohes neues Jahr!')).toBeVisible({ timeout: 10_000 });
  await page.getByRole('button', { name: 'Weiterspielen' }).click();
  await expect(page.getByRole('heading', { name: 'Scannen und mitspielen' })).toBeVisible();
  await page.request.delete('/api/spiel');
});

test('Fragen schon vor dem Abend schreiben, am Abend mit demselben Handy weiter', async ({ page, browser, baseURL }) => {
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  await page.request.post('/api/spiel', { data: {} });
  await page.request.put('/api/spiel/regeln', { data: { headlines: false, per_player: 1, rounds: 3, early: true } });
  await page.goto('/#/');
  const code = await page.locator('.stage-code').innerText();
  const errors = [];
  const phone = await joinPhone(browser, baseURL, code, 'Dora', errors);
  await phone.getByRole('button', { name: 'Mitspielen' }).click();
  await writeAll(phone, 'Dora', 1);
  await expect(phone.getByText('Am Abend öffnest du einfach denselben Link')).toBeVisible();
  await expect(page.getByText('1 dabei, 1 mit dem Schreiben fertig')).toBeVisible();
  // Eine Kategorie mit Fragen bleibt dabei, auch wenn man die Auswahl ändert.
  await page.getByRole('button', { name: 'Menü' }).click();
  await page.getByRole('button', { name: 'Kategorien aussuchen' }).click();
  const picker = page.getByRole('dialog');
  await expect(picker.getByLabel(/1 Frage schon geschrieben$/)).toBeDisabled();
  await picker.locator('input:checked:enabled').first().uncheck();
  await picker.getByRole('button', { name: 'Speichern (2)' }).click();
  await expect(picker).toHaveCount(0);
  await phone.goto(`/mit#${code}`);
  await expect(phone.getByRole('heading', { name: 'Alles fertig' })).toBeVisible();
  // Ton lässt sich abschalten und bleibt aus.
  for (const label of ['Ton aus', 'Ton an']) {
    await page.getByRole('button', { name: 'Menü' }).click();
    await page.getByRole('button', { name: label }).click();
  }
  await page.request.delete('/api/spiel');
  expect(errors).toEqual([]);
  await phone.context().close();
});

test('Schätzfragen, ein Duell und der Rückblick zum Teilen', async ({ page, browser, baseURL }) => {
  test.setTimeout(120_000);
  // Läuft der Test allein, ist die Einrichtung noch offen.
  const setup = page.getByRole('dialog').getByRole('button', { name: 'Fertig', exact: true });
  await page.addLocatorHandler(setup, () => setup.click());
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  await page.request.post('/api/spiel', { data: {} });
  // Surprises 1 heißt: Nach der zweiten Frage kommt sicher etwas, ohne Ereignisse also ein Duell.
  await page.request.put('/api/spiel/regeln', { data: { headlines: false, per_player: 1, rounds: 1, surprises: 1, events: false, prizes: false, losers: 1, partners: false, bets: 0 } });
  await page.goto('/#/');
  const code = await page.locator('.stage-code').innerText();
  const errors = [];
  page.on('pageerror', (e) => errors.push(`Bildschirm: ${e}`));
  const names = ['Anna', 'Ben', 'Cem'];
  const phones = [];
  for (const name of names) {
    phones.push(await joinPhone(browser, baseURL, code, name, errors));
    await phones.at(-1).getByRole('button', { name: 'Mitspielen' }).click();
  }
  const check = async (p, where) => {
    await p.mouse.move(0, 0);
    await p.evaluate(() => Promise.allSettled(document.getAnimations().map((a) => a.finished)));
    expect({ [where]: await designProblems(p) }).toEqual({ [where]: [] });
  };
  const next = (name = 'Weiter') => page.getByRole('button', { name, exact: true }).click();
  await expect(page.getByText('3 dabei')).toBeVisible();
  await next('Spiel starten');
  for (let i = 0; i < 12 && await phones[0].getByLabel('Deine Frage').count() === 0; i++) {
    const before = await page.locator('[data-body]').innerHTML();
    await next();
    await expect.poll(() => page.locator('[data-body]').innerHTML()).not.toBe(before);
    await phones[0].waitForTimeout(200);
  }
  for (const [i, phone] of phones.entries()) {
    await ownQuestion(phone);
    await phone.getByRole('button', { name: 'Zahl', exact: true }).click();
    await phone.getByLabel('Deine Frage').fill(`${names[i]} fragt: Wie weit bin ich gewandert?`);
    await phone.getByLabel('Zahl', { exact: true }).fill('1200');
    await phone.getByLabel(/^Einheit/).fill('Kilometer');
    if (!i) await check(phone, 'Schätzfrage schreiben');
    await phone.getByRole('button', { name: 'Speichern' }).click();
    await phone.getByLabel(/^Wahrheit:/).fill('Wahrheit');
    await phone.getByLabel(/^Pflicht:/).fill('Pflicht');
    await phone.getByRole('button', { name: 'Speichern' }).click();
  }
  await expect(page.getByText('3 von 3')).toBeVisible();
  await next('Spielphase starten');
  await next('Los geht es');
  for (let round = 0; round < 3; round++) {
    const title = page.locator('.stage-question');
    await expect(title).toBeVisible();
    const by = (await title.innerText()).split(' ')[0];
    const [near, far] = names.filter((n) => n !== by).map((n) => phones[names.indexOf(n)]);
    for (const [phone, value] of [[near, '1100'], [far, '5']]) {
      await phone.getByLabel(/^Deine Zahl/).fill(value);
      if (!round && phone === near) { await check(page, 'Schätzfrage'); await check(phone, 'Schätzen'); }
      await phone.getByRole('button', { name: 'Abschicken' }).click();
    }
    await expect(page.getByRole('heading', { name: '1.200 Kilometer' })).toBeVisible();
    await expect(page.getByText('mit 1.100 Kilometer')).toBeVisible();
    await expect(near.getByRole('heading', { name: 'Am nächsten dran' })).toBeVisible();
    await expect(far.getByRole('heading', { name: '1.195 Kilometer daneben' })).toBeVisible();
    if (!round) { await check(page, 'Schätzung'); await check(near, 'Am nächsten'); await check(far, 'Daneben'); }
    await next();
    await expect(page.getByRole('heading', { name: /^Trinkt |^Kleine Aufgabe$/ })).toBeVisible();
    if (!round) await check(page, 'Prost');
    await next();
    if (round !== 1) continue;
    await expect(page.getByRole('heading', { name: 'Duell' })).toBeVisible();
    await check(page, 'Duell');
    await next('Los geht es');
    const racers = [];
    for (const phone of phones) if (await phone.locator('[data-tap]').waitFor({ timeout: 2000 }).then(() => true, () => false)) racers.push(phone);
    expect(racers).toHaveLength(2);
    const [fast, slow] = racers;
    await check(fast, 'Tippen im Duell');
    await expect(fast.locator('[data-tap]')).toBeEnabled({ timeout: 6000 });
    for (let i = 0; i < 6; i++) await fast.locator('[data-tap]').tap();
    await expect(page.locator('[data-taps]').filter({ hasText: /^6$/ })).toHaveCount(1);
    await expect(fast.getByRole('heading', { name: 'Gewonnen' })).toBeVisible({ timeout: 12_000 });
    await expect(slow.getByRole('heading', { name: 'Verloren' })).toBeVisible();
    await expect(page.getByRole('heading', { name: /gewinnt das Duell$/ })).toBeVisible();
    await check(page, 'Duellende');
    await check(slow, 'Duell verloren');
    await next();
  }
  await expect(page.getByRole('heading', { name: / gewinnt!$| gewinnen!$/ })).toBeVisible({ timeout: 15_000 });
  await phones[0].getByRole('link', { name: 'Rückblick ansehen' }).click();
  await expect(phones[0].getByRole('heading', { name: 'Unser Quiz' })).toBeVisible();
  await expect(phones[0].locator('ol .list-row')).toHaveCount(3);
  await expect(phones[0].getByText('1.200 Kilometer').first()).toBeVisible();
  await check(phones[0], 'Rückblick');
  // Wer den Link hat, braucht keine Anmeldung und kein Handy aus dem Spiel. Gelöscht ist er weg.
  const link = phones[0].url();
  await page.request.delete('/api/spiel');
  await page.goto('/#/');
  await page.reload();
  await page.getByRole('button', { name: /^Rückblick vom / }).first().click();
  await page.getByRole('alertdialog').getByRole('button', { name: 'Löschen' }).click();
  await expect(page.getByRole('button', { name: /^Rückblick vom / })).toHaveCount(1);
  await phones[1].goto('about:blank');
  await phones[1].goto(link);
  await expect(phones[1].getByRole('heading', { name: 'Kein Rückblick' })).toBeVisible();
  expect(errors).toEqual([]);
  for (const phone of phones) await phone.context().close();
});

test('Abstimmung: Wer die meisten Stimmen hat, trinkt und bekommt Punkte', async ({ page, browser, baseURL }) => {
  const setup = page.getByRole('dialog').getByRole('button', { name: 'Fertig', exact: true });
  await page.addLocatorHandler(setup, () => setup.click());
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  await page.request.post('/api/spiel', { data: {} });
  await page.request.put('/api/spiel/regeln', { data: { headlines: false, per_player: 1, rounds: 1, surprises: 0, prizes: false, partners: false, bets: 0, early: true } });
  await page.goto('/#/');
  const code = await page.locator('.stage-code').innerText();
  const errors = [];
  page.on('pageerror', (e) => errors.push(`Bildschirm: ${e}`));
  const names = ['Anna', 'Ben', 'Cem'];
  const phones = [];
  for (const name of names) {
    phones.push(await joinPhone(browser, baseURL, code, name, errors));
    await phones.at(-1).getByRole('button', { name: 'Mitspielen' }).click();
  }
  const check = async (p, where) => {
    await p.mouse.move(0, 0);
    await p.evaluate(() => Promise.allSettled(document.getAnimations().map((a) => a.finished)));
    expect({ [where]: await designProblems(p) }).toEqual({ [where]: [] });
  };
  const next = (name = 'Weiter') => page.getByRole('button', { name, exact: true }).click();
  // Nur Anna schreibt eine Frage. Beim Neuladen bleibt der Entwurf eine Abstimmung.
  const [anna, ben, cem] = phones;
  await ownQuestion(anna);
  await anna.getByRole('button', { name: 'Abstimmung' }).click();
  await anna.getByLabel('Deine Frage').fill('Wer schläft heute als Erstes ein?');
  await anna.reload();
  await expect(anna.getByRole('button', { name: 'Abstimmung' })).toHaveAttribute('aria-pressed', 'true');
  await check(anna, 'Abstimmung schreiben');
  await anna.getByRole('button', { name: 'Speichern' }).click();
  await expect(anna.getByLabel(/^Wahrheit:/)).toBeVisible();
  for (let i = 0; i < 25 && await page.locator('.stage-question').count() === 0; i++) {
    await page.locator('[data-next]').click();
    const ask = page.getByRole('button', { name: 'Trotzdem starten' });
    if (await ask.waitFor({ timeout: 300 }).then(() => true, () => false)) await ask.click();
  }
  await expect(anna.getByRole('button', { name: 'Ben' })).toBeEnabled({ timeout: 6000 });
  await check(page, 'Abstimmung'); await check(anna, 'Wählen');
  // Auch wer die Frage geschrieben hat, stimmt mit ab, darf sich selbst wählen und es sich anders überlegen.
  await anna.locator('.ballot').getByRole('button', { name: 'Anna' }).click();
  await expect(anna.locator('.ballot .is-mine')).toHaveText('Anna');
  await expect(anna.getByText(/^Bis die Zeit um ist, kannst du noch ändern/)).toBeVisible();
  await check(anna, 'Gewählt, noch änderbar');
  await anna.screenshot({ path: test.info().outputPath('aendern.png') });
  await anna.locator('.ballot').getByRole('button', { name: 'Ben' }).click();
  await expect(anna.locator('.ballot .is-mine')).toHaveText('Ben');
  await cem.getByRole('button', { name: 'Ben' }).click();
  await ben.getByRole('button', { name: 'Anna' }).click();
  await expect(page.getByRole('heading', { name: 'Ben', exact: true })).toBeVisible();
  await expect(page.getByText('2 von 3 Stimmen, +500 Punkte')).toBeVisible();
  await expect(ben.getByRole('heading', { name: 'Du wurdest gewählt' })).toBeVisible();
  await expect(cem.getByRole('heading', { name: 'Ben' })).toBeVisible();
  await check(page, 'Gewählt'); await check(ben, 'Gewählt am Handy'); await check(cem, 'Nicht gewählt');
  await next();
  await expect(ben.getByRole('heading', { name: 'Kleine Aufgabe' })).toBeVisible();
  await expect(cem.getByRole('heading', { name: 'Du bist fein raus' })).toBeVisible();
  await page.request.delete('/api/spiel');
  expect(errors).toEqual([]);
  for (const phone of phones) await phone.context().close();
});

test('Kategorien über den geheimen Link bearbeiten, bis er abgeschaltet ist', async ({ page, browser }) => {
  const setup = page.getByRole('dialog').getByRole('button', { name: 'Fertig', exact: true });
  await page.addLocatorHandler(setup, () => setup.click());
  await page.goto('/#/karten');
  const open = () => page.getByRole('button', { name: 'Geheimer Link' }).click();
  await open();
  await page.getByRole('button', { name: 'Einschalten' }).click();
  const link = await page.getByRole('dialog').getByRole('link').getAttribute('href');
  expect(await designProblems(page)).toEqual([]);
  await page.keyboard.press('Escape');
  const context = await browser.newContext(PHONE);
  const guest = await context.newPage();
  await guest.goto(link);
  await guest.getByRole('button', { name: 'Neue Kategorie' }).click();
  await guest.getByLabel('Name').fill('Vom Link');
  await guest.getByRole('button', { name: 'Speichern' }).click();
  await guest.getByRole('button', { name: 'Vom Link' }).click();
  await guest.getByLabel(/^Hinweis/).fill(TRICKY);
  await guest.getByRole('button', { name: 'Speichern' }).click();
  await expect(guest.getByText(TRICKY)).toBeVisible();
  expect(await designProblems(guest)).toEqual([]);
  await page.reload();
  await expect(page.locator('.list-row', { hasText: 'Vom Link' })).toContainText(TRICKY);
  await open();
  await page.getByRole('button', { name: 'Abschalten' }).click();
  await expect(page.getByText('Der Link ist abgeschaltet.')).toBeVisible();
  await guest.reload();
  await expect(guest.getByRole('heading', { name: 'Kein Zugang' })).toBeVisible();
  // Aufräumen, damit die anderen Tests den Startsatz vorfinden.
  const cards = await (await page.request.get('/api/karten')).json();
  await page.request.delete(`/api/karten/${cards.find((c) => c.title === 'Vom Link').id}`);
  await context.close();
});

test('Teams, ein Beweisfoto und die Diashow', async ({ page, browser, baseURL }) => {
  const setup = page.getByRole('dialog').getByRole('button', { name: 'Fertig', exact: true });
  await page.addLocatorHandler(setup, () => setup.click());
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  await page.request.post('/api/spiel', { data: {} });
  await page.goto('/#/');
  await page.getByRole('button', { name: 'Menü' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Einstellungen', exact: true }).click();
  // Teams und Beweisfotos sind aus, bis man sie einschaltet.
  await expect(page.getByLabel('Teams', { exact: true })).toHaveValue('0');
  await expect(page.getByLabel(/^Beweisfotos/)).not.toBeChecked();
  await page.keyboard.press('Escape');
  await page.request.put('/api/spiel/regeln', { data: { headlines: false, per_player: 1, rounds: 2, surprises: 0, prizes: false, losers: 1, partners: false, bets: 0, vote: false, teams: 2, proofs: true } });
  const code = await page.locator('.stage-code').innerText();
  const errors = [];
  page.on('pageerror', (e) => errors.push(`Bildschirm: ${e}`));
  const phones = [];
  for (const name of ['Anna', 'Ben', 'Cem']) {
    phones.push(await joinPhone(browser, baseURL, code, name, errors));
    await phones.at(-1).getByRole('button', { name: 'Mitspielen' }).click();
  }
  const check = async (p, where) => {
    await p.mouse.move(0, 0);
    await p.evaluate(() => Promise.allSettled(document.getAnimations().map((a) => a.finished)));
    expect({ [where]: await designProblems(p) }).toEqual({ [where]: [] });
  };
  const next = (name = 'Weiter') => page.getByRole('button', { name, exact: true }).click();
  await expect(page.getByText('3 dabei')).toBeVisible();
  await next('Spiel starten');
  const teams = page.getByRole('heading', { name: 'Die Teams' });
  for (let i = 0; i < 12 && await teams.count() === 0; i++) { await next(); await page.waitForTimeout(200); }
  await expect(page.locator('.team')).toHaveCount(2);
  await expect(phones[0].getByRole('heading', { name: /^Team (Rot|Blau)$/ })).toBeVisible();
  await check(page, 'Teams'); await check(phones[0], 'Mein Team');
  await next();
  for (const phone of phones) {
    await phone.locator('#title').waitFor({ state: 'attached' });
    expect((await phone.request.post('/mit/api/frage', { data: { slot: 0, title: 'Wer?', options: ['1', '2', '3', '4'], correct: 0 } })).status()).toBe(204);
    expect((await phone.request.post('/mit/api/strafen', { data: { truth: 'Warum?', dare: 'Tanz einmal um den Tisch' } })).status()).toBe(204);
  }
  // Sonst fragt der Bildschirm nach, ob schon gestartet werden soll.
  await expect(page.getByText('3 von 3 sind fertig')).toBeVisible();
  await next('Spielphase starten');
  const show = page.getByText('Beweisfotos', { exact: true });
  // Ohne den Timer: Der läuft von selbst weiter und sähe sonst aus wie die nächste Ansicht.
  const view = () => page.locator('[data-body]').evaluate((el) => { const copy = el.cloneNode(true); for (const e of copy.querySelectorAll('[data-timer], [data-options]')) e.remove(); return copy.innerHTML; });
  let photo = false;
  let table = false;
  for (let i = 0; i < 40 && await show.count() === 0; i++) {
    if (!photo && await page.getByRole('heading', { name: / ist dran$/ }).count()) {
      await page.getByRole('button', { name: 'Pflicht' }).click();
      const others = [];
      for (const phone of phones) if (await phone.locator('[data-proof]').waitFor({ state: 'attached', timeout: 1000 }).then(() => true, () => false)) others.push(phone);
      expect(others).toHaveLength(2);
      await check(others[0], 'Beweisfoto');
      await others[0].locator('[data-proof]').setInputFiles('../../web/icons/icon-192.png');
      await expect(others[0].getByText('Foto ist da')).toBeVisible();
      photo = true;
    }
    if (!table && await page.locator('.team-table').count()) {
      await expect(page.getByRole('heading', { name: / (trinkt|trinken) einen Schluck$|^Kein Team trinkt$/ })).toBeVisible();
      await check(page, 'Teamstand'); await check(phones[0], 'Rangliste am Handy');
      table = true;
    }
    const before = await view();
    await page.locator('[data-next]').click();
    await expect.poll(view).not.toBe(before);
  }
  expect({ photo, table }).toEqual({ photo: true, table: true });
  await expect(page.getByRole('img', { name: /^Beweisfoto von/ })).toHaveJSProperty('naturalWidth', 192);
  await expect(page.getByText(/: Tanz einmal um den Tisch$/)).toBeVisible();
  await check(page, 'Diashow');
  await next();
  await expect(page.getByText(/^(Siegerteam|Trinken noch einmal zusammen)$/).first()).toBeVisible();
  await page.request.delete('/api/spiel');
  expect(errors).toEqual([]);
  for (const phone of phones) await phone.context().close();
});

test('Feste Frage: nur Antworten schreiben, am Abend steht der Name dabei', async ({ page, browser, baseURL }) => {
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  await page.request.post('/api/spiel', { data: { categories: ['Bettgeflüster'] } });
  await page.request.put('/api/spiel/regeln', { data: { headlines: false, per_player: 1, rounds: 1, early: true, surprises: 0, bets: 0, partners: false } });
  await page.goto('/#/');
  const code = await page.locator('.stage-code').innerText();
  const errors = [];
  const phones = [];
  const long = 'Schläft mit Socken, Mütze und einem Podcast über Steuern';
  for (const name of ['Anna', 'Ben']) {
    const phone = await joinPhone(browser, baseURL, code, name, errors);
    phones.push(phone);
    await phone.getByRole('button', { name: 'Mitspielen' }).click();
    await expect(phone.getByText(`Was passiert bei ${name}, wenn das Licht aus ist?`)).toBeVisible();
    await expect(phone.getByLabel('Deine Frage')).toBeHidden();
    await expect(phone.getByRole('button', { name: 'Zahl' })).toBeHidden();
    // Hin und zurück geht, ohne dass etwas im Weg bleibt.
    await phone.getByRole('button', { name: 'Eigene Frage schreiben' }).click();
    await expect(phone.getByLabel('Deine Frage')).toBeFocused();
    await phone.getByRole('button', { name: 'Doch die fertige Frage' }).click();
    for (const [i, text] of [long, `${long}!`, `${long}?`, `${long}.`].entries()) await phone.getByLabel(`Antwort ${i + 1}`, { exact: true }).fill(text);
    // Eine lange Antwort ist ganz zu sehen.
    expect(await phone.getByLabel('Antwort 1', { exact: true }).evaluate((el) => el.scrollHeight <= el.clientHeight && el.clientHeight > 60)).toBe(true);
    expect(await designProblems(phone)).toEqual([]);
    await phone.getByRole('button', { name: 'Speichern' }).click();
    await phone.getByLabel(/^Wahrheit:/).fill('W');
    await phone.getByLabel(/^Pflicht:/).fill('P');
    await phone.getByRole('button', { name: 'Speichern' }).click();
    await expect(phone.getByRole('heading', { name: 'Alles fertig' })).toBeVisible();
  }
  const { game } = await (await page.request.get('/api/spiel')).json();
  expect(game.players).toBe(2);
  await page.getByRole('button', { name: 'Spiel starten' }).click();
  for (let i = 0; i < 12 && !await page.locator('.stage-question').count(); i++) {
    await page.getByRole('button', { name: /^(Weiter|Spielphase starten|Los geht es)$/ }).click();
    await page.waitForTimeout(150);
  }
  const title = await page.locator('.stage-question').innerText();
  const author = title.includes('Anna') ? 0 : 1;
  const name = ['Anna', 'Ben'][author];
  expect(title).toBe(`Was passiert bei ${name}, wenn das Licht aus ist?`);
  // Auch lange Antworten sind alle vier ohne Scrollen zu sehen.
  await expect(page.locator('.stage-options .option').last()).toBeInViewport({ ratio: 1 });
  // Von wem die Frage kommt, steht von Anfang an da, am Bildschirm und am Handy.
  await expect(page.locator('.stage-from')).toHaveText(`Frage von${name}`);
  await expect(phones[1 - author].locator('.from')).toHaveText(`Frage von ${name}`);
  expect(await designProblems(page)).toEqual([]);
  expect(await designProblems(phones[1 - author])).toEqual([]);
  expect(errors).toEqual([]);
  await page.request.delete('/api/spiel');
});

test('Jedes Quiz hat seinen Namen, am Bildschirm und am Handy', async ({ page, browser, baseURL }) => {
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  await page.goto('/#/');
  const mark = page.locator('.wordmark');
  await expect(mark).toHaveText('Quiz');
  await page.getByLabel('Name (freiwillig)').fill('Annas Dreißigster');
  await page.getByRole('button', { name: 'Kategorien aussuchen' }).click();
  await page.getByRole('button', { name: /^Spiel eröffnen/ }).click();
  const code = await page.locator('.stage-code').innerText();
  await expect(page.locator('.stage .stage-crumb')).toHaveText('Annas Dreißigster');
  const errors = [];
  const phone = await joinPhone(browser, baseURL, code, 'Dora', errors);
  // Schon vor dem Beitreten.
  await expect(phone.locator('.wordmark')).toHaveText('Annas Dreißigster');
  await expect(phone).toHaveTitle('Mitspielen · Annas Dreißigster');
  await phone.getByRole('button', { name: 'Mitspielen' }).click();
  await expect(phone.getByRole('heading', { name: 'Du bist dabei, Dora' })).toBeVisible();
  // Später ändern: Es kommt sofort an und passt auch, wenn es lang ist.
  const long = 'Donaudampfschifffahrtsgesellsc';
  await page.getByRole('button', { name: 'Menü' }).click();
  await page.getByRole('button', { name: 'Name ändern' }).click();
  await page.getByLabel('Name des Quiz').fill(long);
  await page.getByRole('button', { name: 'Speichern' }).click();
  await expect(phone.locator('.wordmark')).toHaveText(long);
  for (const p of [page, phone]) expect(await designProblems(p)).toEqual([]);
  await page.goto('/#/karten');
  await page.reload();
  await expect(mark).toHaveText(long);
  expect(errors).toEqual([]);
  await page.request.delete('/api/spiel');
});

test('Mit PIN aus der Liste der laufenden Quizze beitreten', async ({ page, browser, baseURL }) => {
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  await page.request.post('/api/spiel', { data: { name: 'Annas Abend' } });
  await page.goto('/#/');
  const code = await page.locator('.stage-code').innerText();
  await page.getByRole('button', { name: 'Menü' }).click();
  await page.getByRole('button', { name: 'Mit PIN beitreten lassen' }).click();
  await page.getByLabel(/^PIN/).fill('4711');
  expect(await designProblems(page)).toEqual([]);
  await page.getByRole('button', { name: 'Speichern' }).click();
  await expect(page.getByText('Beitreten geht jetzt mit der PIN 4711.')).toBeVisible();

  const errors = [];
  const context = await browser.newContext({ ...PHONE, baseURL });
  const phone = await context.newPage();
  phone.on('pageerror', (e) => errors.push(String(e)));
  const list = await (await phone.request.get('/mit/api/aushang')).text();
  expect(list).not.toContain(code);
  await phone.goto(list.match(/href="([^"]+)"/)[1]);
  await expect(phone.getByRole('heading', { name: 'Annas Abend' })).toBeVisible();
  expect(await designProblems(phone)).toEqual([]);
  await phone.getByLabel('PIN').fill('0000');
  await phone.getByRole('button', { name: 'Weiter' }).click();
  await expect(phone.getByText('Diese PIN stimmt nicht.')).toBeVisible();
  await phone.getByLabel('PIN').fill('4711');
  await phone.getByRole('button', { name: 'Weiter' }).click();
  await phone.getByRole('button', { name: 'Alles klar' }).click();
  await phone.getByLabel('Dein Name').fill('Dora');
  await phone.getByRole('button', { name: 'Mitspielen' }).click();
  await expect(phone.getByRole('heading', { name: 'Du bist dabei, Dora' })).toBeVisible();
  await page.request.delete('/api/spiel');
  await phone.goto('/mit/pin.html#weg');
  await expect(phone.getByRole('heading', { name: 'Nicht mehr da' })).toBeVisible();
  expect(await designProblems(phone)).toEqual([]);
  expect(errors).toEqual([]);
  await context.close();
});

test('Zwei Quizze gleichzeitig, ein Handy sitzt in beiden', async ({ page, browser, baseURL }) => {
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  const codes = [];
  for (const name of ['Party', 'Probe']) {
    const { code } = await (await page.request.post('/api/spiel', { data: { name } })).json();
    await page.request.put(`/api/spiel/regeln?code=${code}`, { data: { headlines: false, per_player: 1, rounds: 1, early: true } });
    codes.push(code);
  }
  await page.goto('/#/');
  await expect(page.getByRole('heading', { name: 'Deine Quizze' })).toBeVisible();
  expect(await designProblems(page)).toEqual([]);
  await page.getByRole('link', { name: /Party/ }).click();
  await expect(page.locator('.stage-code')).toHaveText(codes[0]);
  const errors = [];
  const phone = await joinPhone(browser, baseURL, codes[0], 'Dora', errors);
  await phone.getByRole('button', { name: 'Mitspielen' }).click();
  await ownQuestion(phone);
  await phone.getByLabel('Deine Frage').fill('Entwurf für die Party');
  await expect(page.getByText('1 dabei, 0 mit dem Schreiben fertig')).toBeVisible();
  // Anderer QR-Code, anderes Quiz. Der Platz und der Entwurf im ersten bleiben.
  await phone.goto(`/mit#${codes[1]}`);
  await expect(phone.locator('.wordmark')).toHaveText('Probe');
  await phone.getByLabel('Dein Name').fill('Test');
  await phone.getByRole('button', { name: 'Mitspielen' }).click();
  await writeAll(phone, 'Test', 1);
  await phone.goto(`/mit#${codes[0]}`);
  await expect(phone.locator('.wordmark')).toHaveText('Party');
  await expect(phone.getByLabel('Deine Frage')).toHaveValue('Entwurf für die Party');
  // Die Probe beenden, die Party läuft weiter.
  await page.getByRole('button', { name: 'Menü' }).click();
  await page.getByRole('button', { name: 'Alle Quizze' }).click();
  await page.getByRole('link', { name: /Probe.*1 dabei, 1 mit dem Schreiben fertig/ }).click();
  await expect(page.locator('.stage-code')).toHaveText(codes[1]);
  await page.getByRole('button', { name: 'Menü' }).click();
  await page.getByRole('button', { name: 'Spiel beenden' }).click();
  await page.getByRole('alertdialog').getByRole('button', { name: 'Spiel beenden' }).click();
  await expect(page.getByRole('link', { name: /Party/ })).toBeVisible();
  await expect(page.getByRole('link', { name: /Probe/ })).toHaveCount(0);
  await page.goto('/#/');
  await expect(page.locator('.stage-code')).toHaveText(codes[0]);
  expect(errors).toEqual([]);
  await page.request.delete('/api/spiel');
});

test('Schlagzeilen: Foto hochladen, zwischen den Fragen Daumen hoch oder runter', async ({ page, browser, baseURL }) => {
  test.setTimeout(120_000);
  const setup = page.getByRole('dialog').getByRole('button', { name: 'Fertig', exact: true });
  await page.addLocatorHandler(setup, () => setup.click());
  await page.goto('/#/karten?art=schlagzeile');
  await expect(page.locator('.list-row')).toHaveCount(34);
  await page.request.delete('/api/spiel');
  await page.request.post('/api/spiel', { data: { categories: ['Preis schätzen', 'Red Flags'] } });
  await page.request.put('/api/spiel/regeln', { data: { per_player: 2, rounds: 2, early: true, surprises: 0, bets: 0, partners: false, prizes: false, losers: 1, rest_sips: 0 } });
  await page.goto('/#/');
  const code = await page.locator('.stage-code').innerText();
  const errors = [];
  page.on('pageerror', (e) => errors.push(`Bildschirm: ${e}`));
  const check = async (p, where) => {
    await p.mouse.move(0, 0);
    await p.evaluate(() => Promise.allSettled(document.getAnimations().map((a) => a.finished)));
    expect({ [where]: await designProblems(p) }).toEqual({ [where]: [] });
  };
  const names = ['Anna', 'Ben', 'Cem'];
  const phones = [];
  for (const name of names) {
    const phone = await joinPhone(browser, baseURL, code, name, errors);
    phones.push(phone);
    await phone.getByRole('button', { name: 'Mitspielen' }).click();
    for (let i = 0; i < 2; i++) {
      await expect(phone.getByText(`Schritt ${i + 1} von 4, Kategorie`)).toBeVisible();
      await expect(phone.getByText('nur das grobe Thema')).toBeVisible();
      await ownQuestion(phone);
      await phone.getByLabel('Deine Frage').fill(`${name} fragt ${i}`);
      if (await phone.getByRole('heading', { name: 'Preis schätzen' }).isVisible()) {
        // Beim Preis steht gleich die Schätzfrage in Euro da.
        await expect(phone.getByRole('button', { name: 'Zahl', exact: true })).toHaveAttribute('aria-pressed', 'true');
        await expect(phone.getByLabel(/^Einheit/)).toHaveValue('Euro');
        await phone.getByRole('button', { name: 'Antworten', exact: true }).click();
      }
      // Vier Antworten, drei davon richtig. Die Auswahl übersteht das Neuladen.
      await phone.getByRole('button', { name: '3', exact: true }).click();
      await expect(phone.getByLabel('Antwort 4', { exact: true })).toBeHidden();
      await phone.getByRole('button', { name: '4', exact: true }).click();
      for (const [n, text] of ['Richtig A', 'Falsch', 'Richtig B', 'Richtig C'].entries()) await phone.getByLabel(`Antwort ${n + 1}`, { exact: true }).fill(text);
      await phone.getByLabel('Mehrere Antworten sind richtig').check();
      await phone.getByRole('button', { name: 'Speichern' }).click();
      await expect(phone.getByText('Markiere mindestens zwei richtige Antworten.').first()).toBeVisible();
      await phone.getByLabel('Antwort 3 ist richtig').check();
      await phone.getByLabel('Antwort 4 ist richtig').check();
      if (name === 'Anna') {
        await phone.reload();
        await expect(phone.getByLabel('Antwort 1 ist richtig')).toBeChecked();
        await expect(phone.getByLabel('Antwort 3 ist richtig')).toBeChecked();
        await check(phone, 'Mehrere richtige schreiben');
      }
      await phone.getByRole('button', { name: 'Speichern' }).click();
    }
    await phone.getByLabel(/^Wahrheit:/).fill('W');
    await phone.getByLabel(/^Pflicht:/).fill('P');
    await phone.getByRole('button', { name: 'Speichern' }).click();
    await expect(phone.getByText('Schritt 4 von 4: dein Foto zur Schlagzeile')).toBeVisible();
    await expect(phone.getByText('Bitte keine Nacktbilder')).toBeVisible();
    const title = phone.locator('.headline');
    const first = await title.innerText();
    await phone.getByRole('button', { name: 'Andere Schlagzeile' }).click();
    await expect(title).not.toHaveText(first);
    await phone.getByRole('button', { name: 'Speichern' }).click();
    await expect(phone.getByText('Es fehlt noch dein Foto.').first()).toBeVisible();
    await phone.locator('#headline-photo').setInputFiles('../../web/icons/icon-192.png');
    await expect(phone.getByAltText('Dein Foto zur Schlagzeile')).toHaveJSProperty('complete', true);
    await phone.getByLabel(/^Dein Text dazu/).fill(`Text von ${name}`);
    if (name === 'Anna') await check(phone, 'Schlagzeile schreiben');
    await phone.getByRole('button', { name: 'Speichern' }).click();
    await expect(phone.getByRole('heading', { name: 'Alles fertig' })).toBeVisible();
  }
  await expect(page.getByText('3 dabei, 3 mit dem Schreiben fertig')).toBeVisible();
  const forward = page.locator('[data-next]');
  await forward.click();
  const until = async (selector) => {
    for (let i = 0; i < 40 && !await page.locator(selector).count(); i++) { await forward.click(); await page.waitForTimeout(150); }
  };
  await until('.stage-question');
  // Nur genau alle richtigen zählen. Der eine tippt beide an, der andere nur eine.
  const by = (await page.locator('.stage-question').innerText()).split(' ')[0];
  const [full, half] = phones.filter((_, i) => names[i] !== by);
  await expect(page.locator('.stage-several')).toBeVisible();
  await expect(full.locator('.several')).toBeVisible();
  // Schlechtes Netz: langsam, und jede zweite Anfrage geht verloren.
  let sent = 0;
  await full.route('**/mit/api/antwort*', async (route) => { await new Promise((ok) => { setTimeout(ok, 300); }); if (sent++ % 2 === 0) await route.abort(); else await route.continue(); });
  for (const [phone, wanted] of [[full, /^Richtig/], [half, /^Richtig A/]]) {
    await expect(phone.locator('[data-picks]')).toBeEnabled({ timeout: 6000 });
    for (const b of await phone.locator('[data-pick]').filter({ hasText: wanted }).all()) await b.click();
    if (phone === full) { await check(phone, 'Mehrere antippen'); await check(page, 'Frage mit mehreren'); }
    // Angetippt genügt: Der eine vergisst das Abschicken, und die Zeit ist um.
    if (phone === half) { await phone.getByRole('button', { name: 'Abschicken' }).click(); await expect(phone.getByRole('button', { name: 'Abgeschickt' })).toBeVisible(); }
  }
  await expect(full.locator('[data-pick][aria-pressed="true"]')).toHaveCount(3);
  await full.waitForTimeout(4000);
  await forward.click();
  await expect(half.getByText(/^Deine Antwort: Richtig A/)).toBeVisible();
  await check(half, 'Falsch mit eigener Antwort');
  await expect(full.getByRole('heading', { name: 'Richtig', exact: true })).toBeVisible();
  await expect(half.getByRole('heading', { name: 'Falsch', exact: true })).toBeVisible();
  await expect(page.locator('.stage-solution')).toHaveText([/^Richtig/, /^Richtig/, /^Richtig/]);
  await check(page, 'Mehrere Lösungen');
  await until('.front');
  // Drei Fotos, drei Urteile: hoch, Gleichstand, runter.
  for (const [up, title] of [[2, 'Daumen hoch für'], [1, 'Gleichstand'], [0, 'Daumen runter für']]) {
    await until('.front');
    const owner = names.indexOf((await page.locator('.front .chip').innerText()).trim());
    const voters = phones.filter((_, i) => i !== owner);
    await expect(phones[owner].getByRole('heading', { name: 'Dein Foto' })).toBeVisible();
    if (up === 2) { await check(page, 'Schlagzeile'); await check(voters[0], 'Daumen am Handy'); }
    for (const [i, phone] of voters.entries()) await phone.getByRole('button', { name: i < up ? 'Daumen hoch' : 'Daumen runter' }).click();
    await expect(page.locator('.stage-title')).toContainText(title);
    // Ohne Alkohol gibt es bei Gleichstand und Daumen runter eine kleine Aufgabe.
    await expect(phones[owner].locator('.dare-text')).toHaveCount(up === 2 ? 0 : 1);
    await check(page, title); await check(phones[owner], `${title} am Handy`); await check(voters[0], `${title} bei den anderen`);
    await forward.click();
    await expect(page.locator('.thumbs')).toHaveCount(0);
  }
  await page.request.delete('/api/spiel');
  expect(errors).toEqual([]);
  for (const phone of phones) await phone.context().close();
});

test('Ohne Trinken und ein Countdown zu einem eigenen Moment', async ({ page, browser, baseURL }) => {
  const setup = page.getByRole('dialog').getByRole('button', { name: 'Fertig', exact: true });
  await page.addLocatorHandler(setup, () => setup.click());
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  await page.request.post('/api/spiel', { data: {} });
  await page.goto('/#/');
  const code = await page.locator('.stage-code').innerText();
  const menu = async (name) => {
    await page.getByRole('button', { name: 'Menü' }).click();
    await page.getByRole('dialog').getByRole('button', { name, exact: true }).click();
  };
  await menu('Einstellungen');
  await page.getByLabel(/^Ohne Trinken/).check();
  await page.getByRole('button', { name: 'Speichern' }).click();
  await menu('Countdown einstellen');
  await page.getByLabel('Wann').selectOption('eigen');
  const at = new Date(Date.now() + 2 * 60_000);
  await page.getByLabel('Tag und Uhrzeit').fill(new Date(at - at.getTimezoneOffset() * 60_000).toISOString().slice(0, 16));
  await page.getByLabel('Was dann groß da steht').fill('Alles Gute, Oma!');
  expect(await designProblems(page)).toEqual([]);
  const errors = [];
  const phone = await joinPhone(browser, baseURL, code, 'Dora', errors);
  // Kein Wort vom Trinken, weder beim Beitreten noch in den Regeln.
  await expect(phone.getByText('Mit Alkohol')).toBeHidden();
  await phone.locator('[data-help]').click();
  await expect(phone.getByRole('dialog')).not.toContainText(/trink|Alkohol/i);
  await phone.getByRole('button', { name: 'Alles klar' }).click();
  await phone.getByRole('button', { name: 'Mitspielen' }).click();
  await expect(phone.getByRole('heading', { name: 'Du bist dabei, Dora' })).toBeVisible();
  await page.getByRole('button', { name: 'Speichern' }).click();
  // Weniger als drei Minuten vorher geht es sofort los.
  await expect(page.locator('[data-clock]')).toHaveText(/^(1:\d\d|\d\d)$/);
  await expect(phone.locator('[data-clock]')).toBeVisible();
  await page.getByRole('button', { name: 'Weiterspielen' }).click();
  await page.getByRole('alertdialog').getByRole('button', { name: 'Weiterspielen' }).click();
  await menu('Regeln');
  await expect(page.getByRole('dialog')).toContainText('kleine Aufgabe');
  await expect(page.getByRole('dialog')).not.toContainText(/trink|Alkohol|Schluck/i);
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await menu('Countdown einstellen');
  await expect(page.getByLabel('Wann')).toHaveValue('aus');
  await expect(page.getByLabel('Tag und Uhrzeit')).toBeHidden();
  await page.keyboard.press('Escape');
  await page.request.delete('/api/spiel');
  expect(errors).toEqual([]);
  await phone.context().close();
});

test('Lange Antworten passen auf den Bildschirm und aufs Handy', async ({ page, browser, baseURL }) => {
  test.setTimeout(60_000);
  const setup = page.getByRole('dialog').getByRole('button', { name: 'Fertig', exact: true });
  await page.addLocatorHandler(setup, () => setup.click());
  await page.setViewportSize({ width: 1280, height: 720 });
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  await page.request.post('/api/spiel', { data: {} });
  await page.request.put('/api/spiel/regeln', { data: { rounds: 1, per_player: 1, surprises: 0, bets: 0, partners: false, headlines: false, polls: false, estimates: false } });
  await page.goto('/#/');
  const code = await page.locator('.stage-code').innerText();
  const errors = [];
  const phones = [];
  for (const name of ['Emil', 'Fine']) {
    const phone = await joinPhone(browser, baseURL, code, name, errors);
    await phone.getByRole('button', { name: 'Mitspielen' }).click();
    phones.push(phone);
  }
  const next = page.locator('[data-next]');
  await expect(next).toBeEnabled();
  await next.click();
  await expect(page.locator('.rule:visible')).toBeVisible();
  // Die Regeln einzeln durchzuklicken prüft der ganze Abend.
  expect((await page.request.post('/api/spiel/weiter', { data: { step: 1 } })).ok()).toBe(true);
  await expect(page.getByRole('heading', { name: 'Denkt euch was aus' })).toBeVisible();
  await expect(page.locator('.writers--open')).toContainText(/Alle schreiben noch \(2\).*Emil.*Fine/);
  // So lang, wie es geht: 160 Zeichen Frage, 120 Zeichen je Antwort.
  const long = (start, n) => `${start} ${'ich habe damals wirklich gedacht, das merkt niemand, und dann '.repeat(4)}`.slice(0, n - 1).trim().padEnd(n, '.');
  for (const phone of phones) {
    await ownQuestion(phone);
    await phone.getByLabel('Deine Frage').fill(long('Was ist passiert?', 160));
    for (let i = 1; i <= 4; i++) await phone.getByLabel(`Antwort ${i}`, { exact: true }).fill(long(`Nummer ${i}:`, 120));
    expect(await designProblems(phone)).toEqual([]);
    await phone.getByRole('button', { name: 'Speichern' }).click();
    await phone.getByLabel(/^Wahrheit:/).fill('Wahrheit');
    await phone.getByLabel(/^Pflicht:/).fill('Pflicht');
    await phone.getByRole('button', { name: 'Speichern' }).click();
    await expect(phone.getByRole('heading', { name: 'Alles fertig' })).toBeVisible();
    // Wer fertig ist, steht mit Namen da, auf dem Bildschirm und auf jedem Handy.
    if (phone !== phones[0]) continue;
    for (const p of [page, phone]) {
      await expect(p.locator('.writers--done')).toContainText(/Fertig \(1\).*Emil/);
      await expect(p.locator('.writers--open')).toContainText(/Schreibt noch \(1\).*Fine/);
      expect(await designProblems(p)).toEqual([]);
      await p.screenshot({ path: test.info().outputPath(p === page ? 'fertig.png' : 'fertig-handy.png') });
    }
  }
  await expect(phones[0].locator('.writers--done')).toContainText(/Fertig \(2\).*Emil.*Fine/);
  for (let i = 0; i < 6 && !await page.locator('.stage-options').count(); i++) { await expect(next).toBeEnabled(); await next.click(); await page.waitForTimeout(500); }
  await expect(page.locator('.stage-options')).toBeVisible({ timeout: 10_000 });
  await expect(page.locator('.stage-options .option')).toHaveCount(4);
  const fits = () => page.evaluate(() => document.documentElement.scrollHeight - innerHeight);
  expect(await fits()).toBeLessThanOrEqual(0);
  expect(await designProblems(page)).toEqual([]);
  await page.screenshot({ path: test.info().outputPath('frage.png') });
  const guesser = await phones[0].locator('[data-answer]').count() ? phones[0] : phones[1];
  expect(await designProblems(guesser)).toEqual([]);
  // Alle vier Antworten stehen da, ohne dass man scrollen muss.
  expect(await guesser.evaluate(() => document.querySelector('.answers .option:last-of-type').getBoundingClientRect().bottom - innerHeight)).toBeLessThanOrEqual(0);
  await guesser.screenshot({ path: test.info().outputPath('handy.png'), fullPage: true });
  await guesser.locator('[data-answer]').first().click();
  await expect(page.locator('.stage-solution')).toBeVisible();
  expect(await fits()).toBeLessThanOrEqual(0);
  await page.screenshot({ path: test.info().outputPath('ergebnis.png') });
  // Die Fragen lassen sich aufheben und in ein neues Quiz mitnehmen.
  const sets = async () => {
    await page.getByRole('button', { name: 'Menü' }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'Gespeicherte Fragen' }).click();
  };
  await sets();
  await page.getByRole('button', { name: 'Fragen speichern (2)' }).click();
  await expect(page.getByRole('dialog').locator('.list-row')).toContainText('2 Fragen');
  expect(await designProblems(page)).toEqual([]);
  await page.keyboard.press('Escape');
  await page.request.delete('/api/spiel');
  await page.request.post('/api/spiel', { data: { name: 'Runde zwei' } });
  await page.goto('/#/karten');
  await page.goto('/#/');
  await expect(page.locator('.stage .stage-crumb')).toHaveText('Runde zwei');
  await sets();
  await page.getByRole('button', { name: /dazunehmen$/ }).click();
  await expect(page.getByRole('button', { name: /herausnehmen$/ })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await page.getByRole('button', { name: 'Menü' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Einstellungen' }).click();
  await page.getByLabel('Fragen, die jeder schreibt').selectOption('0');
  await page.getByRole('button', { name: 'Speichern' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await sets();
  await page.getByRole('button', { name: /löschen$/ }).click();
  await page.getByRole('alertdialog').getByRole('button', { name: 'Löschen' }).click();
  await expect(page.getByRole('dialog').locator('.list-row')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await page.request.delete('/api/spiel');
  expect(errors).toEqual([]);
  for (const phone of phones) await phone.context().close();
});

test('Ein Anlass bringt eigene Kategorien und Einstellungen mit', async ({ page, browser, baseURL }) => {
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  await page.goto('/#/');
  const setup = page.getByRole('dialog').getByRole('button', { name: 'Fertig', exact: true });
  await page.addLocatorHandler(setup, () => setup.click());
  await page.getByLabel('Anlass').selectOption('familie');
  await expect(page.getByText(/ohne Trinken und mit mehr Zeit/)).toBeVisible();
  expect(await designProblems(page)).toEqual([]);
  await page.getByRole('button', { name: 'Kategorien aussuchen' }).click();
  const picker = page.getByRole('dialog');
  await expect(picker.getByLabel('Familienurlaub')).toBeChecked();
  await expect(picker.getByLabel('Red Flags')).not.toBeChecked();
  await picker.getByLabel('Familienrezepte').uncheck();
  await picker.getByRole('button', { name: /^Spiel eröffnen/ }).click();
  await expect(page.locator('.stage .stage-crumb')).toHaveText('Familienquiz');
  // Eigene Farbe und eigenes Logo, auf dem Bildschirm und am Handy.
  await page.getByRole('button', { name: 'Menü' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Farbe und Logo' }).click();
  await page.getByLabel('Eigene Farbe').check();
  await page.getByLabel('Farbe', { exact: true }).fill('#ffe14d');
  await page.locator('#logo-file').setInputFiles({ name: 'logo.png', mimeType: 'image/png', buffer: await page.screenshot({ clip: { x: 0, y: 0, width: 200, height: 200 } }) });
  await expect(page.getByAltText('Dein Logo')).toHaveJSProperty('complete', true);
  expect(await designProblems(page)).toEqual([]);
  await page.getByRole('button', { name: 'Speichern' }).click();
  await expect(page.locator('.stage-logo')).toBeVisible();
  expect(await designProblems(page)).toEqual([]);
  const errors = [];
  const phone = await joinPhone(browser, baseURL, await page.locator('.stage-code').innerText(), 'Oma', errors);
  await expect(phone.locator('.site-header .logo img')).toBeVisible();
  await expect(phone.getByRole('button', { name: 'Mitspielen' })).toHaveCSS('background-color', 'rgb(255, 225, 77)');
  expect(await designProblems(phone)).toEqual([]);
  await phone.screenshot({ path: test.info().outputPath('handy.png') });
  await page.screenshot({ path: test.info().outputPath('lobby.png') });
  await phone.context().close();
  expect(errors).toEqual([]);
  // Abgewähltes lässt sich später wieder dazunehmen.
  await page.getByRole('button', { name: 'Menü' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Kategorien aussuchen' }).click();
  await page.getByRole('dialog').getByText(/^Mehr Kategorien/).click();
  await page.getByRole('dialog').getByLabel('Familienrezepte').check();
  await page.getByRole('dialog').getByRole('button', { name: /^Speichern/ }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await page.request.delete('/api/spiel');
});


/** Was auf der Seite zu lesen oder zu hören ist und nach Deutsch aussieht. */
const german = (page) => page.evaluate(() => {
  const heard = [...document.querySelectorAll('main *, .my-tools *, .modal *, .react-bar *')].flatMap((el) => ['aria-label', 'placeholder', 'title', 'alt'].map((a) => el.getAttribute(a) ?? ''));
  return [...document.body.innerText.split('\n'), ...heard, document.title]
    .filter((line) => /[äöüß„]|\b(und|der|das|du|ihr|ist|sind|nicht|ein|eine|einen|dein|deine|für|von|dran|bis|noch|oder|wer|alle|frage|punkte|weiter|trinkt|trinken|schluck|pflicht|wahrheit|strafe|foto|gleich|daumen|kategorie)\b/i.test(line));
});

test('Auf Englisch: ein ganzes Quiz ohne ein deutsches Wort', async ({ page, browser, baseURL }) => {
  test.setTimeout(240_000);
  const setup = page.getByRole('dialog').getByRole('button', { name: 'Fertig', exact: true });
  await page.addLocatorHandler(setup, () => setup.click());
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  await page.goto('/#/');
  await page.getByLabel('Sprache').selectOption('en');
  await expect(page.getByLabel('Anlass').getByRole('option', { name: 'Birthday' })).toHaveCount(1);
  await page.getByLabel('Anlass').selectOption({ label: 'Birthday' });
  expect(await designProblems(page)).toEqual([]);
  await page.getByRole('button', { name: 'Kategorien aussuchen' }).click();
  await page.getByRole('dialog').getByRole('button', { name: /^Spiel eröffnen/ }).click();
  await expect(page.locator('.stage-code')).toBeVisible();
  const rules = { rounds: 2, per_player: 2, seconds: 10, losers: 1, surprises: 8, duels: true, events: true, bets: 2, partners: true, teams: 2, proofs: true, vote: true, joker: true, headlines: true, polls: true, estimates: true, finale: true, early: true };
  expect((await page.request.put('/api/spiel/regeln', { data: rules })).status()).toBe(204);
  expect(await german(page)).toEqual([]);

  const code = await page.locator('.stage-code').innerText();
  const errors = [];
  const phones = [];
  for (const name of ['Amy', 'Bob', 'Cat', 'Dan']) {
    const context = await browser.newContext({ ...PHONE, locale: 'en-GB', baseURL });
    const phone = await context.newPage();
    phone.on('pageerror', (e) => errors.push(`${name}: ${e}`));
    await phone.goto(`/mit#${code}`);
    await expect(phone.getByRole('dialog', { name: 'How it works' })).toBeVisible();
    expect(await german(phone)).toEqual([]);
    await phone.getByRole('button', { name: 'Got it' }).click();
    expect(await german(phone)).toEqual([]);
    expect(await designProblems(phone)).toEqual([]);
    await phone.getByLabel('Your name').fill(name);
    await phone.getByRole('button', { name: 'Join in' }).click();
    await expect(phone.getByText('Step 1 of 4')).toBeVisible();
    phones.push(phone);
  }
  const [amy] = phones;
  // Jeden Schritt des Schreibens einmal ansehen.
  for (let i = 0; i < 4; i++) {
    await amy.reload();
    await expect(amy.getByText(`Step ${i + 1} of 4`)).toBeVisible();
    expect(await german(amy)).toEqual([]);
    expect(await designProblems(amy)).toEqual([]);
    if (i < 2) {
      const draft = i ? { title: 'How many plants does Bob own?', options: [], correct: 0, number: { value: 7, unit: 'plants' } } : { title: 'What did Amy lose?', options: ['Keys', 'Phone'], correct: 0, also: [1] };
      expect((await amy.request.post(`/mit/api/frage?code=${code}`, { data: { slot: i, ...draft } })).status()).toBe(204);
    } else if (i === 2) {
      // Auch eine Meldung vom Server ist englisch.
      await amy.getByLabel(/^Truth:/).fill('?');
      await amy.getByLabel(/^Dare:/).fill(' ');
      await amy.getByRole('button', { name: 'Save' }).click();
      await expect(amy.getByText('The dare needs 1 to 160 characters.')).toBeVisible();
      expect((await amy.request.post(`/mit/api/strafen?code=${code}`, { data: { truth: 'Who annoys you?', dare: 'Sing a song.' } })).status()).toBe(204);
    } else {
      const image = await amy.request.post(`/mit/api/foto?code=${code}`, { data: await page.screenshot({ type: 'jpeg' }), headers: { 'content-type': 'image/jpeg' } });
      expect((await amy.request.post(`/mit/api/schlagzeile?code=${code}`, { data: { image: (await image.json()).image, text: 'No regrets.' } })).status()).toBe(204);
    }
  }
  for (const [n, phone] of phones.slice(1).entries()) {
    const drafts = [{ title: `Who would win a fight, ${n}?`, options: [], correct: 0, poll: true }, { title: `What is my motto, ${n}?`, options: ['Yes', 'No', 'Maybe'], correct: 1 }];
    for (const [slot, draft] of drafts.entries()) expect((await phone.request.post(`/mit/api/frage?code=${code}`, { data: { slot, ...draft } })).status()).toBe(204);
    expect((await phone.request.post(`/mit/api/strafen?code=${code}`, { data: { truth: `Truth ${n}`, dare: `Dare ${n}` } })).status()).toBe(204);
  }
  await amy.reload();
  await expect(amy.getByRole('heading', { name: 'All done' })).toBeVisible();

  // Bis zum Rückblick durchspielen und auf jedem Bildschirm jeden Schritt lesen.
  const seen = new Set();
  const found = new Set();
  const read = async () => { for (const p of [page, ...phones]) for (const line of await german(p)) found.add(line); };
  const next = page.locator('[data-next]');
  expect((await page.request.put('/api/spiel/admin', { data: { id: 1 } })).status()).toBe(204);
  const remote = amy.locator('[data-remote]');
  await expect(remote).toHaveText('Admin menu');
  const menus = new Set();
  for (let i = 0; i < 250; i++) {
    await read();
    // Alles im Admin-Menü einmal ansehen, trinken muss dabei Bob.
    if (await remote.isVisible()) {
      await remote.click();
      const dialog = amy.getByRole('dialog');
      await read();
      const items = await dialog.locator('[data-tun]').allInnerTexts();
      const open = items.find((x) => !menus.has(x) && /cheat|drink|Hand over/i.test(x));
      for (const x of items) menus.add(x);
      if (open) { await dialog.getByRole('button', { name: open }).click(); await expect(dialog.locator('[data-tun]')).toHaveCount(0); await expect(dialog).toBeVisible(); await read(); }
      if (/drink/i.test(open)) { await dialog.getByRole('button', { name: 'Bob' }).click(); await expect(page.locator('.deal')).toBeVisible(); await read(); await page.locator('.deal').click(); } else await amy.keyboard.press('Escape');
      await expect(dialog).toHaveCount(0);
    }
    const state = await page.evaluate(() => document.querySelector('.stage-body').innerText);
    // Rangliste und Preise haben bewusst keine Hauptüberschrift, hier zählt, ob alles passt.
    if (!seen.has(state)) for (const problem of (await designProblems(page)).filter((x) => !x.includes('Hauptüberschrift'))) found.add(`${problem}: ${state}`);
    seen.add(state);
    if (await next.innerText() === 'Share the recap') break;
    for (const phone of phones) {
      const tap = phone.locator('#view-root').locator('[data-stake], [data-answer], [data-vote], [data-urteil]').locator('visible=true').nth(i % 2);
      await tap.click({ timeout: 250 }).catch(() => {});
    }
    await read();
    const choose = page.locator('[data-choose]').nth(i % 3);
    if (await choose.isVisible()) await choose.click().catch(() => {});
    else if (await next.isVisible() && await next.isEnabled()) {
      await next.click();
      const sure = page.getByRole('alertdialog').getByRole('button', { name: 'Start anyway' });
      if (await sure.isVisible()) { await read(); await sure.click(); }
    }
    await page.waitForTimeout(150);
  }
  await expect(next).toHaveText('Share the recap');
  expect([...found]).toEqual([]);
  expect([...menus]).toEqual(expect.arrayContaining(['Pause', '10 more seconds', 'Skip question', 'Make someone drink', 'Show cheat sheet', 'Hand over admin phone']));
  for (const text of [/bet/i, /drink/i, /votes/, /Thumbs/, /Ranking/i, /team/i]) expect([...seen].some((s) => text.test(s)), String(text)).toBe(true);
  await amy.getByRole('link', { name: 'See the recap' }).click();
  await expect(amy.getByRole('heading', { name: 'Ranking' })).toBeVisible();
  expect(await german(amy)).toEqual([]);
  expect(errors).toEqual([]);
  // Das Menü bleibt deutsch.
  await page.getByRole('button', { name: 'Menu' }).click();
  await expect(page.getByRole('dialog').getByRole('button', { name: 'Regeln' })).toBeVisible();
  await page.keyboard.press('Escape');
  for (const phone of phones) await phone.context().close();
  await page.request.delete('/api/spiel');
});

test('Admin-Handy: Ein Mitspieler schaltet das ganze Quiz weiter', async ({ page, browser, baseURL }) => {
  test.setTimeout(120_000);
  const setup = page.getByRole('dialog').getByRole('button', { name: 'Fertig', exact: true });
  await page.addLocatorHandler(setup, () => setup.click());
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  await page.request.post('/api/spiel', { data: {} });
  await page.goto('/#/');
  const code = await page.locator('.stage-code').innerText();
  await page.request.put('/api/spiel/regeln', { data: { rounds: 2, per_player: 1, losers: 1, surprises: 0, bets: 0, partners: false, headlines: false, polls: false, estimates: false, teams: 2, seconds: 60 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(`Bildschirm: ${e}`));
  const phones = [];
  for (const name of ['Anna', 'Ben', 'Cem']) {
    phones.push(await joinPhone(browser, baseURL, code, name, errors));
    await phones.at(-1).getByRole('button', { name: 'Mitspielen' }).click();
    await expect(phones.at(-1).getByRole('heading', { name: `Du bist dabei, ${name}` })).toBeVisible();
  }
  const [anna, ben] = phones;
  const forward = anna.locator('[data-forward]');
  await expect(forward).toBeHidden();
  // Vergeben geht im laufenden Spiel, das Handy zeigt den Knopf sofort.
  await page.getByRole('button', { name: 'Menü' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Admin-Handy festlegen' }).click();
  await page.getByLabel('Wer steuert das Spiel am Handy?').selectOption('Anna');
  expect(await designProblems(page)).toEqual([]);
  await page.getByRole('button', { name: 'Speichern' }).click();
  await expect(forward).toHaveText('Spiel starten');
  await expect(anna.getByText(/^Du hast jetzt das Admin-Handy/)).toBeVisible();
  await expect(ben.locator('[data-forward]')).toBeHidden();
  expect((await ben.request.post('/mit/api/admin', { data: { step: 0, tun: 'weiter', paused: false } })).status()).toBe(409);
  expect(await designProblems(anna)).toEqual([]);
  await anna.screenshot({ path: test.info().outputPath('lobby.png') });
  await forward.click();
  await anna.getByRole('alertdialog').getByRole('button', { name: 'Jetzt starten' }).click();
  // Die Regeln kommen einzeln, genau wie mit dem Knopf am Bildschirm.
  await expect(page.locator('.rule:not([hidden])')).toHaveCount(1);
  const first = await page.locator('.rule:not([hidden]) strong').innerText();
  await forward.click();
  await expect(page.locator('.rule:not([hidden]) strong')).not.toHaveText(first);
  const rules = await page.locator('.rule').count();
  for (let i = 0; i < rules - 1; i++) {
    await expect(page.locator('.rule').nth(i + 1)).toBeVisible();
    await forward.click();
  }
  await expect(page.getByRole('heading', { name: 'Die Teams' })).toBeVisible();
  await forward.click();
  // Solange Anna selbst schreibt, ist der Knopf weg.
  await expect(anna.getByText('Schritt 1 von 2')).toBeVisible();
  await expect(forward).toBeHidden();
  const write = async (phone) => {
    await phone.request.post('/mit/api/frage', { data: { slot: 0, title: 'Wer?', options: ['1', '2', '3', '4'], correct: 0 } });
    expect((await phone.request.post('/mit/api/strafen', { data: { truth: 'Warum?', dare: 'Hüpf' } })).status()).toBe(204);
  };
  await write(anna);
  await expect(forward).toHaveText('Spielphase starten');
  await forward.click();
  await expect(anna.getByRole('alertdialog')).toContainText('Noch nicht fertig: Ben, Cem');
  await anna.getByRole('alertdialog').getByRole('button', { name: 'Abbrechen' }).click();
  await write(ben);
  await write(phones[2]);
  await expect(page.getByText('3 von 3 sind fertig')).toBeVisible();
  await anna.reload();
  await expect(anna.locator('.writers')).toContainText('Fertig (3)');
  // Pause vom Bildschirm, weiter vom Handy.
  await page.request.post('/api/spiel/pause', { data: { on: true } });
  await expect(forward).toHaveText('Weiterspielen');
  await forward.click();
  await expect(forward).toHaveText('Spielphase starten');
  await forward.click();
  await expect(page.getByText(/^Kategorie 1 von/)).toBeVisible();
  // Bis zur Siegerehrung nur noch mit Annas Handy.
  const body = page.locator('[data-body]');
  const seen = new Set();
  for (let i = 0; i < 150 && await page.getByRole('heading', { name: /gewinn/ }).count() === 0; i++) {
    seen.add(await body.innerText());
    if (i === 3) { expect(await designProblems(anna)).toEqual([]); await anna.screenshot({ path: test.info().outputPath('spiel.png') }); }
    const mine = anna.locator('#view-root').locator('[data-answer]:enabled, [data-choose="trinken"], [data-done]').locator('visible=true').first();
    if (await forward.isVisible()) { if (await forward.isEnabled()) await forward.click({ timeout: 1000 }).catch(() => {}); } else if (await mine.isVisible()) await mine.click({ timeout: 1000 }).catch(() => {});
    await page.waitForTimeout(300);
  }
  await expect(page.getByRole('heading', { name: /gewinn/ })).toBeVisible();
  await expect(forward).toBeHidden();
  expect([...seen].some((s) => /im Schnitt/i.test(s)), 'Teamstand gezeigt').toBe(true);
  expect(errors).toEqual([]);
  for (const phone of phones) await phone.context().close();
  await page.request.delete('/api/spiel');
});

test('Admin-Handy als Fernbedienung: mehr Zeit, überspringen, Spickzettel, trinken lassen, abgeben', async ({ page, browser, baseURL }) => {
  test.setTimeout(90_000);
  const setup = page.getByRole('dialog').getByRole('button', { name: 'Fertig', exact: true });
  await page.addLocatorHandler(setup, () => setup.click());
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  await page.request.post('/api/spiel', { data: {} });
  await page.goto('/#/');
  const code = await page.locator('.stage-code').innerText();
  expect((await page.request.put('/api/spiel/regeln', { data: { rounds: 2, per_player: 2, losers: 1, surprises: 0, bets: 0, partners: false, headlines: false, polls: false, estimates: true, seconds: 30 } })).status()).toBe(204);
  const errors = [];
  page.on('pageerror', (e) => errors.push(`Bildschirm: ${e}`));
  const phones = [];
  for (const name of ['Anna', 'Ben', 'Cem']) {
    phones.push(await joinPhone(browser, baseURL, code, name, errors));
    await phones.at(-1).getByRole('button', { name: 'Mitspielen' }).click();
    await expect(phones.at(-1).getByRole('heading', { name: `Du bist dabei, ${name}` })).toBeVisible();
  }
  const [anna, ben] = phones;
  const next = page.locator('[data-next]');
  await next.click();
  while (!await page.getByRole('heading', { name: 'Denkt euch was aus' }).isVisible()) { await next.click(); await page.waitForTimeout(150); }
  for (const [n, phone] of phones.entries()) {
    for (const slot of [0, 1]) expect((await phone.request.post('/mit/api/frage', { data: { slot, title: `Zahl ${n}${slot}?`, options: [], correct: 0, number: { value: 4711, unit: 'kg' } } })).status()).toBe(204);
    await phone.request.post('/mit/api/strafen', { data: { truth: 'Warum?', dare: 'Hüpf' } });
  }
  await expect(page.getByText('3 von 3 sind fertig')).toBeVisible();
  await page.request.put('/api/spiel/admin', { data: { id: 1 } });
  await next.click();
  await expect(page.getByText(/^Kategorie 1 von/)).toBeVisible();
  const menu = async (who, name) => {
    await who.locator('[data-remote]').click();
    await who.getByRole('dialog').getByRole('button', { name, exact: true }).click();
  };
  // Der Spickzettel zeigt die nächste Frage, nie die Lösung.
  await expect(anna.getByText(/^Neue Kategorie/)).toBeVisible();
  await menu(anna, 'Spickzettel zeigen');
  await expect(anna.getByRole('dialog')).toContainText(/Zahl \d\d\?/);
  await expect(anna.getByRole('dialog')).toContainText('Schätzfrage');
  await expect(anna.getByRole('dialog')).not.toContainText('4711');
  expect((await ben.request.get('/mit/api/spickzettel')).status()).toBe(409);
  expect(await designProblems(anna)).toEqual([]);
  await anna.screenshot({ path: test.info().outputPath('spickzettel.png') });
  await anna.keyboard.press('Escape');
  await anna.locator('[data-forward]').click();
  // Mehr Zeit: Die Uhr springt, Eingetipptes bleibt stehen.
  const typing = await (async () => { for (;;) for (const p of phones) if (await p.locator('#guess:enabled').count()) return p; })();
  await typing.locator('#guess').fill('99');
  await typing.getByRole('button', { name: 'Abschicken' }).click();
  await expect(typing.getByText('Dein Tipp: 99 kg')).toBeVisible();
  await expect(typing.getByRole('button', { name: 'Ändern', exact: true })).toBeEnabled();
  expect(await designProblems(typing)).toEqual([]);
  await typing.locator('#guess').fill('12');
  const clock = page.locator('.stage-seconds').first();
  const before = Number(await clock.innerText());
  await menu(anna, '10 Sekunden mehr Zeit');
  await expect.poll(async () => Number(await clock.innerText())).toBeGreaterThan(before + 5);
  await expect(typing.locator('#guess')).toHaveValue('12');
  await anna.locator('[data-remote]').click();
  await expect(anna.getByRole('dialog').getByRole('button', { name: 'Frage überspringen' })).toBeVisible();
  await expect(anna.getByRole('dialog').getByRole('button', { name: 'Jemanden trinken lassen' })).toHaveCount(0);
  expect(await designProblems(anna)).toEqual([]);
  await anna.screenshot({ path: test.info().outputPath('menue.png') });
  await anna.keyboard.press('Escape');
  await menu(anna, 'Pause');
  await expect(page.getByRole('heading', { name: 'Pause' })).toBeVisible();
  await anna.locator('[data-forward]').click();
  const title = await page.locator('.stage-question').innerText();
  await menu(anna, 'Frage überspringen');
  await expect(page.locator('[data-body]')).not.toContainText(title);
  // Zur nächsten Auswertung, dort darf Anna jemanden trinken lassen.
  while (!await page.locator('.stage-question').isVisible()) { await next.click(); await page.waitForTimeout(150); }
  await next.click();
  await expect(page.getByRole('heading', { name: '4.711 kg' })).toBeVisible();
  await expect(anna.locator('.verdict')).toBeVisible();
  await menu(anna, 'Jemanden trinken lassen');
  await anna.getByRole('dialog').getByRole('button', { name: 'Ben' }).click();
  await expect(page.locator('.deal')).toContainText('Anna bestimmt');
  await page.screenshot({ path: test.info().outputPath('trinken.png') });
  await expect(ben.locator('[data-deal]')).toContainText('Anna bestimmt:');
  expect(await designProblems(ben)).toEqual([]);
  await ben.screenshot({ path: test.info().outputPath('ben.png') });
  await expect(anna.locator('[data-deal]')).toBeHidden();
  await anna.locator('[data-remote]').click();
  await expect(anna.getByRole('dialog').getByRole('button', { name: 'Spickzettel zeigen' })).toBeVisible();
  await expect(anna.getByRole('dialog').getByRole('button', { name: 'Jemanden trinken lassen' })).toHaveCount(0);
  await anna.keyboard.press('Escape');
  await expect(page.locator('.deal')).toHaveCount(0, { timeout: 10_000 });
  // Abgeben: Annas Knöpfe sind weg, Bens da.
  await menu(anna, 'Admin-Handy abgeben');
  await anna.getByRole('dialog').getByRole('button', { name: 'Ben' }).click();
  await expect(anna.locator('[data-remote]')).toBeHidden();
  await expect(ben.locator('[data-remote]')).toBeVisible();
  await expect(ben.getByText(/^Du hast jetzt das Admin-Handy/)).toBeVisible();
  expect(errors).toEqual([]);
  for (const phone of phones) await phone.context().close();
  await page.request.delete('/api/spiel');
});

test('Archiv: Aus Versehen beendet und zurückgeholt, die Handys sind von selbst wieder dabei', async ({ page, browser, baseURL }) => {
  test.setTimeout(90_000);
  const setup = page.getByRole('dialog').getByRole('button', { name: 'Fertig', exact: true });
  await page.addLocatorHandler(setup, () => setup.click());
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  await page.request.post('/api/spiel', { data: { name: 'Archivtest' } });
  await page.goto('/#/');
  const code = await page.locator('.stage-code').innerText();
  await page.request.put('/api/spiel/regeln', { data: { rounds: 2, per_player: 1, losers: 1, surprises: 0, bets: 0, partners: false, headlines: false, early: true, seconds: 60 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(`Bildschirm: ${e}`));
  const phones = [];
  for (const name of ['Anna', 'Ben', 'Cem']) {
    phones.push(await joinPhone(browser, baseURL, code, name, errors));
    await phones.at(-1).getByRole('button', { name: 'Mitspielen' }).click();
    await expect(phones.at(-1).getByText('Schritt 1 von 2')).toBeVisible();
    await phones.at(-1).request.post('/mit/api/frage', { data: { slot: 0, title: `Frage von ${name}?`, options: ['1', '2', '3', '4'], correct: 0 } });
    await phones.at(-1).request.post('/mit/api/strafen', { data: { truth: 'Warum?', dare: 'Hüpf' } });
  }
  const dialog = page.getByRole('dialog');
  const menu = async (name) => { await page.getByRole('button', { name: 'Menü' }).click(); await dialog.getByRole('button', { name, exact: true }).click(); };
  // Von Hand sichern, dann Ben samt seiner Frage entfernen und genau das zurücknehmen.
  await menu('Sichern und zurückholen');
  await dialog.getByRole('button', { name: 'Jetzt sichern' }).click();
  await expect(dialog.getByText('Von Hand gesichert. 3 Mitspieler, 3 Fragen, vor dem Start.')).toBeVisible();
  await page.keyboard.press('Escape');
  await page.request.delete('/api/spiel/spieler/2');
  await expect(phones[1].getByRole('heading', { name: 'Mitspielen' })).toBeVisible();
  await expect.poll(async () => (await page.request.get('/api/archiv')).text()).toContain('Bevor Ben');
  await menu('Sichern und zurückholen');
  await dialog.locator('section', { hasText: 'läuft gerade' }).getByText(/^Automatisch gesichert/).click();
  const undo = dialog.locator('.list-row', { hasText: 'Bevor Ben entfernt wurde' });
  await expect(undo).toBeVisible();
  expect(await designProblems(page)).toEqual([]);
  await page.screenshot({ path: test.info().outputPath('archiv.png') });
  await undo.getByRole('button', { name: /zurückholen$/ }).click();
  await page.getByRole('alertdialog').getByRole('button', { name: 'Zurückholen' }).click();
  await expect(phones[1].getByRole('heading', { name: 'Alles fertig' })).toBeVisible({ timeout: 15_000 });

  // Mitten in einer Frage beendet.
  const next = page.locator('[data-next]');
  for (let i = 0; i < 40 && !await page.locator('.stage-question').isVisible(); i++) { await next.click(); await page.waitForTimeout(200); }
  const question = await page.locator('.stage-question').innerText();
  await menu('Spiel beenden');
  await page.getByRole('alertdialog').getByRole('button', { name: 'Spiel beenden' }).click();
  await expect(page.getByText(/^Zuletzt gesichert: Archivtest/)).toBeVisible();
  for (const phone of phones) await expect(phone.getByRole('heading', { name: 'Mitspielen' })).toBeVisible();
  expect(await designProblems(page)).toEqual([]);
  await page.screenshot({ path: test.info().outputPath('start.png') });
  await page.getByRole('button', { name: 'Archiv öffnen' }).click();
  await dialog.locator('.list-row', { hasText: 'mitten im Spiel' }).first().getByRole('button', { name: /zurückholen$/ }).click();
  await page.getByRole('alertdialog').getByRole('button', { name: 'Zurückholen' }).click();
  await expect(page.getByRole('heading', { name: 'Pause' })).toBeVisible();
  await expect(phones[2].getByRole('heading', { name: 'Pause' })).toBeVisible({ timeout: 15_000 });
  await next.click();
  await expect(page.locator('.stage-question')).toHaveText(question);
  expect(errors).toEqual([]);
  for (const phone of phones) await phone.context().close();
  await page.request.delete('/api/spiel');
});

test('Jeder Knopf der Spielleitung trifft bei zwei offenen Quizzen das richtige', async ({ page, browser, baseURL }) => {
  test.setTimeout(120_000);
  const setup = page.getByRole('dialog').getByRole('button', { name: 'Fertig', exact: true });
  await page.addLocatorHandler(setup, () => setup.click());
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  const errors = [];
  const codes = {};
  for (const name of ['Echt', 'Probe']) {
    const { code } = await (await page.request.post('/api/spiel', { data: { name } })).json();
    await page.request.put(`/api/spiel/regeln?code=${code}`, { data: { headlines: false, per_player: 1, rounds: 2, early: true, surprises: 0, bets: 0, partners: false, polls: false, seconds: 10, losers: 1 } });
    codes[name] = code;
  }
  const join = async (quiz, name) => {
    const phone = await joinPhone(browser, baseURL, codes[quiz], name, errors);
    await phone.getByRole('button', { name: 'Mitspielen' }).click();
    await expect(phone.getByText('Schritt 1 von 2')).toBeVisible();
    await phone.request.post(`/mit/api/frage?code=${codes[quiz]}`, { data: { slot: 0, title: `Von ${name}?`, options: ['1', '2'], correct: 0 } });
    await phone.request.post(`/mit/api/strafen?code=${codes[quiz]}`, { data: { truth: 'Warum?', dare: 'Hüpf' } });
    return phone;
  };
  const real = await join('Echt', 'Echta');
  const phones = [];
  for (const name of ['Anna', 'Ben', 'Cem', 'Dora']) phones.push(await join('Probe', name));
  const [anna] = phones;
  const listed = async () => (await (await page.request.get('/api/spiel')).json()).games.find((g) => g.code === codes.Echt);
  const before = await listed();

  // Ab hier: Jede Anfrage zum Spiel nennt die Probe, und keine geht schief.
  const wrong = [];
  const seen = new Set();
  page.on('response', (r) => {
    const url = new URL(r.url());
    if (!url.pathname.startsWith('/api/spiel/') && !(url.pathname === '/api/archiv' && r.request().method() === 'POST')) return;
    seen.add(url.pathname);
    if (url.searchParams.get('code') !== codes.Probe || r.status() >= 400) wrong.push(`${r.status()} ${r.request().method()} ${url.pathname}${url.search}`);
  });
  await page.goto(`/#/?code=${codes.Probe}`);
  await expect(page.locator('.stage-code')).toHaveText(codes.Probe);
  const dialog = page.getByRole('dialog');
  const open = async (name) => { await page.getByRole('button', { name: 'Menü' }).click(); await dialog.getByRole('button', { name, exact: true }).click(); };
  const save = async (name = /^Speichern/) => { await dialog.getByRole('button', { name }).click(); await expect(dialog).toHaveCount(0); };
  await open('Name ändern');
  await dialog.getByLabel('Name des Quiz').fill('Probelauf');
  await save();
  await open('Mit PIN beitreten lassen');
  await dialog.getByLabel(/^PIN/).fill('4711');
  await save();
  await open('Farbe und Logo');
  await save();
  await open('Kategorien aussuchen');
  await save();
  await open('Einstellungen');
  await save();
  await open('Countdown einstellen');
  await save();
  await open('Admin-Handy festlegen');
  await dialog.getByLabel('Wer steuert das Spiel am Handy?').selectOption('Anna');
  await save();
  await expect(anna.locator('[data-forward]')).toHaveText('Spiel starten');
  await open('Mitspieler');
  await dialog.getByRole('button', { name: 'Handy von Cem tauschen' }).click();
  await expect(dialog).toHaveCount(0);
  await open('Mitspieler');
  await dialog.getByRole('button', { name: 'Dora entfernen' }).click();
  await page.getByRole('alertdialog').getByRole('button', { name: 'Entfernen' }).click();
  await expect(dialog).toHaveCount(0);
  await open('Gespeicherte Fragen');
  await dialog.getByRole('button', { name: /^Fragen speichern/ }).click();
  await dialog.getByRole('button', { name: /dazunehmen$/ }).first().click();
  await dialog.getByRole('button', { name: /herausnehmen$/ }).first().click();
  await expect(dialog.getByRole('button', { name: /dazunehmen$/ }).first()).toBeEnabled();
  await page.keyboard.press('Escape');
  await open('Sichern und zurückholen');
  await dialog.getByRole('button', { name: 'Jetzt sichern' }).click();
  await expect(dialog.getByText(/^Von Hand gesichert/).first()).toBeVisible();
  await page.keyboard.press('Escape');
  const next = page.locator('[data-next]');
  await open('Pause');
  await expect(page.getByRole('heading', { name: 'Pause' })).toBeVisible();
  await next.click();
  await expect(page.locator('.stage-code')).toBeVisible();

  // Mit dem Admin-Handy starten, dann am Bildschirm bis zu einer Strafe und dort wählen.
  await anna.locator('[data-forward]').click();
  await anna.getByRole('alertdialog').getByRole('button', { name: 'Jetzt starten' }).click();
  await expect(page.locator('.stage-code')).toHaveCount(0);
  const choose = page.locator('[data-choose]').first();
  for (let i = 0; i < 80 && !await choose.isVisible(); i++) { if (await next.isVisible() && await next.isEnabled()) await next.click(); await page.waitForTimeout(200); }
  await choose.click();
  await expect(choose).toHaveCount(0);
  await open('Spiel beenden');
  await page.getByRole('alertdialog').getByRole('button', { name: 'Spiel beenden' }).click();
  await expect(page.getByRole('link', { name: /Probelauf/ }).or(page.locator('.stage-code', { hasText: codes.Echt })).or(page.getByRole('link', { name: /Echt/ })).first()).toBeVisible();
  expect(wrong).toEqual([]);
  expect([...seen]).toEqual(expect.arrayContaining(['name', 'pin', 'farbe', 'kategorien', 'regeln', 'countdown', 'admin', 'pause', 'weiter', 'strafe', 'saetze', 'vorrat'].map((x) => `/api/spiel/${x}`)));
  // Das echte Quiz hat von alldem nichts gemerkt.
  expect(await listed()).toEqual(before);
  await real.reload();
  await expect(real.getByRole('heading', { name: 'Alles fertig' })).toBeVisible();
  expect(errors).toEqual([]);
  for (const phone of [real, ...phones]) await phone.context().close();
  await page.request.delete('/api/spiel');
});

test('Zurück am Bildschirm und am Handy, und das Admin-Handy kann alles im Spiel', async ({ page, browser, baseURL }) => {
  test.setTimeout(120_000);
  const setup = page.getByRole('dialog').getByRole('button', { name: 'Fertig', exact: true });
  await page.addLocatorHandler(setup, () => setup.click());
  await page.goto('/#/karten');
  await page.request.delete('/api/spiel');
  const errors = [];
  page.on('pageerror', (e) => errors.push(`Bildschirm: ${e}`));
  // Ein zweites Quiz ist offen. Es darf von alldem nichts merken.
  await page.request.post('/api/spiel', { data: { name: 'Anderes' } });
  const { code } = await (await page.request.post('/api/spiel', { data: { name: 'Probe' } })).json();
  const rules = { rounds: 2, per_player: 1, losers: 1, surprises: 0, bets: 0, partners: false, headlines: false, polls: false, estimates: false, vote: false, seconds: 60 };
  expect((await page.request.put(`/api/spiel/regeln?code=${code}`, { data: rules })).status()).toBe(204);
  await page.goto(`/#/?code=${code}`);
  const phones = [];
  for (const name of ['Anna', 'Ben', 'Cem']) {
    phones.push(await joinPhone(browser, baseURL, code, name, errors));
    await phones.at(-1).getByRole('button', { name: 'Mitspielen' }).click();
    await expect(phones.at(-1).getByRole('heading', { name: `Du bist dabei, ${name}` })).toBeVisible();
  }
  const [anna, ben, cem] = phones;
  const wrong = [];
  anna.on('response', (r) => { const url = new URL(r.url()); if (url.pathname.startsWith('/mit/api/') && (r.status() >= 400 || url.searchParams.get('code') !== code)) wrong.push(`${r.status()} ${r.request().method()} ${url.pathname}${url.search}`); });
  expect((await page.request.put(`/api/spiel/admin?code=${code}`, { data: { id: 1 } })).status()).toBe(204);
  const [next, back, forward, dialog] = [page.locator('[data-next]'), page.locator('[data-back]'), anna.locator('[data-forward]'), anna.getByRole('dialog')];
  const menu = async (name) => { await anna.locator('[data-remote]').click(); await dialog.getByRole('button', { name, exact: true }).click(); };
  const more = async (name) => { await menu('Mitspieler, Countdown und mehr'); await dialog.getByRole('button', { name, exact: true }).click(); };
  const save = async () => { await dialog.getByRole('button', { name: /^Speichern/ }).click(); await expect(dialog).toHaveCount(0); };
  const listed = async (name) => (await (await page.request.get('/api/spiel')).json()).games.find((g) => g.name === name);
  const other = await listed('Anderes');

  // In der Lobby: alle Fenster der Spielleitung am Handy.
  await expect(forward).toHaveText('Spiel starten');
  await menu('Mitspieler, Countdown und mehr');
  await expect(dialog.getByRole('button', { name: 'Spiel beenden' })).toBeVisible();
  expect(await designProblems(anna)).toEqual([]);
  await anna.screenshot({ path: test.info().outputPath('mehr.png') });
  await anna.keyboard.press('Escape');
  await more('Name ändern');
  await dialog.getByLabel('Name des Quiz').fill('Vom Handy');
  await save();
  await expect(page.locator('[data-part="name"]')).toHaveText('Vom Handy');
  await more('Kategorien aussuchen');
  await save();
  for (const name of ['Einstellungen', 'Countdown einstellen', 'Farbe und Logo', 'Mit PIN beitreten lassen']) {
    await more(name);
    expect(await designProblems(anna), name).toEqual([]);
    await save();
  }
  await more('Regeln');
  await expect(dialog.locator('.rule').first()).toBeVisible();
  expect(await designProblems(anna)).toEqual([]);
  await anna.keyboard.press('Escape');
  await more('Mitspieler');
  await expect(dialog.getByRole('button', { name: 'Anna entfernen' })).toHaveCount(0);
  await anna.screenshot({ path: test.info().outputPath('mitspieler.png') });
  await anna.keyboard.press('Escape');
  await menu('Ton am Bildschirm umschalten');
  await expect(page.getByText('Ton aus', { exact: true })).toBeVisible();

  // Regeln: eine Karte zurück, am Bildschirm und am Handy. Von der ersten geht es zurück in die Lobby.
  await expect(back).toBeHidden();
  await next.click();
  const card = page.locator('.rule:not([hidden]) strong');
  const first = await card.textContent();
  await next.click();
  await expect(card).not.toHaveText(first);
  await back.click();
  await expect(card).toHaveText(first);
  await next.click();
  await expect(card).not.toHaveText(first);
  await menu('Einen Schritt zurück');
  await expect(card).toHaveText(first);
  await menu('Einen Schritt zurück');
  await expect(page.locator('.stage-code')).toBeVisible();
  await next.click();
  await expect(card).toHaveText(first);
  while (await page.locator('.rule').count()) { await next.click(); await page.waitForTimeout(100); }
  const writing = page.getByRole('heading', { name: 'Denkt euch was aus' });
  await expect(writing).toBeVisible();

  // Alle schreiben, dann zurück zu den Regeln: die letzte Karte steht da, und nichts Geschriebenes fehlt.
  for (const phone of phones) {
    await phone.request.post(`/mit/api/frage?code=${code}`, { data: { slot: 0, title: 'Wer?', options: ['1', '2', '3', '4'], correct: 0 } });
    expect((await phone.request.post(`/mit/api/strafen?code=${code}`, { data: { truth: 'Warum?', dare: 'Hüpf' } })).status()).toBe(204);
  }
  await expect(page.getByText('3 von 3 sind fertig')).toBeVisible();
  await back.click();
  await expect(page.locator('.rule').last()).toBeVisible();
  await expect(page.locator('.rule:not([hidden])')).toHaveCount(1);
  await next.click();
  await expect(page.getByText('3 von 3 sind fertig')).toBeVisible();

  // Eine Frage, einer tippt, zu früh aufgelöst: zurück, noch einer tippt, dann zählt alles genau einmal.
  await next.click();
  await expect(page.getByText(/^Kategorie 1 von/)).toBeVisible();
  await next.click();
  await expect(page.locator('.stage-options')).toBeVisible({ timeout: 10_000 });
  const scores = async () => (await (await anna.request.get(`/mit/api/leitung?code=${code}`)).json()).players.map((p) => p.score);
  const asked = [];
  for (const phone of [ben, cem, anna]) if (await phone.locator('[data-answer]:enabled').count()) asked.push(phone);
  expect(asked).toHaveLength(2);
  await asked[0].locator('[data-answer]').first().click();
  await next.click();
  await expect(page.locator('.stage-solutions')).toBeVisible();
  const result = await scores();
  await menu('Einen Schritt zurück');
  await expect(page.getByRole('heading', { name: 'Pause' })).toBeVisible();
  await expect(back).toBeVisible();
  expect(await designProblems(page)).toEqual([]);
  expect(await scores()).toEqual([0, 0, 0]);
  await forward.click();
  await expect(page.locator('.stage-question')).toBeVisible();
  // Nichts geändert: „Auflösen“ führt genau dorthin zurück, wo es war.
  await next.click();
  await expect(page.locator('.stage-solutions')).toBeVisible();
  expect(await scores()).toEqual(result);
  await page.screenshot({ path: test.info().outputPath('zurueck.png') });
  await back.click();
  await next.click();
  await expect(asked[1].locator('[data-answer]:enabled').first()).toBeVisible();
  await asked[1].locator('[data-answer]').last().click();
  await expect(page.locator('.stage-solutions')).toBeVisible();

  // Eine Strafe: Das Handy wählt für jemanden, zurück ist die Wahl wieder offen.
  const choose = page.locator('[data-choose]').first();
  for (let i = 0; i < 60 && !await choose.isVisible(); i++) { if (await next.isEnabled()) await next.click(); await page.waitForTimeout(200); }
  await anna.locator('[data-remote]').click();
  const pick = dialog.getByRole('button', { name: 'Strafe für jemanden wählen' });
  if (await pick.count()) {
    await pick.click();
    expect(await designProblems(anna)).toEqual([]);
    await dialog.getByRole('button', { name: 'Pflicht' }).click();
  } else {
    await anna.keyboard.press('Escape');
    await anna.locator('[data-choose="pflicht"]').click();
  }
  await expect(page.locator('.stage-choice--pflicht')).toBeVisible();
  await back.click();
  await expect(choose).toBeVisible();

  // Beenden fragt vorher nach, danach liegt das Quiz im Archiv.
  expect(await listed('Anderes')).toEqual(other);
  await more('Spiel beenden');
  await anna.getByRole('alertdialog').getByRole('button', { name: 'Abbrechen' }).click();
  await expect(choose).toBeVisible();
  await more('Spiel beenden');
  await anna.getByRole('alertdialog').getByRole('button', { name: 'Für alle beenden' }).click();
  await expect.poll(async () => await listed('Vom Handy')).toBeUndefined();
  expect(JSON.stringify(await (await page.request.get('/api/archiv')).json())).toContain('Vom Handy');
  expect(wrong).toEqual([]);
  expect(errors).toEqual([]);
  for (const phone of phones) await phone.context().close();
  await page.request.delete('/api/spiel');
});
