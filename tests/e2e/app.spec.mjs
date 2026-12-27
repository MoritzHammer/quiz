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
  await phone.getByLabel('Dein Name').fill(name);
  return phone;
}

async function writeAll(phone, name, tasks) {
  for (let i = 0; i < tasks; i++) {
    await expect(phone.getByText(`Schritt ${i + 1} von ${tasks + 1}`)).toBeVisible();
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
  await page.getByRole('button', { name: 'Spiel eröffnen' }).click();
  const code = await page.locator('.stage-code').innerText();
  expect(code).toMatch(/^[A-HJ-NP-Z]{4}$/);
  await expect(page.getByRole('img', { name: 'QR-Code' })).toHaveJSProperty('complete', true);
  await expect(page.getByRole('button', { name: 'Spiel starten' })).toBeDisabled();

  await page.getByRole('button', { name: 'Einstellungen' }).click();
  await expect(page.getByLabel('Timer je Frage')).toHaveValue('15');
  await page.getByLabel('Timer je Frage').selectOption('10');
  await page.getByLabel('Kategorien').selectOption('1');
  await page.getByLabel('Fragen, die jeder schreibt').selectOption('1');
  await page.getByRole('button', { name: 'Speichern' }).click();
  await expect(page.getByText('Jeder schreibt eine Frage, 10 Sekunden zum Tippen.')).toBeVisible();

  const names = ['Anna', 'Ben', 'Cem'];
  const phones = [];
  for (const name of names) phones.push(await joinPhone(browser, baseURL, code, name, errors));
  await check(phones[0], 'Beitreten');
  await phones[0].locator('#photo').setInputFiles('../../web/icons/icon-192.png');
  await expect(phones[0].getByRole('button', { name: 'Anderes Foto' })).toBeVisible();
  for (const [i, phone] of phones.entries()) {
    await phone.getByRole('button', { name: 'Mitspielen' }).click();
    await expect(phone.getByRole('heading', { name: `Du bist dabei, ${names[i]}` })).toBeVisible();
  }
  await expect(page.getByText('3 von 20 dabei')).toBeVisible();
  await expect(page.locator('.people img.face')).toHaveJSProperty('naturalWidth', 360);
  // Neu geladen ist man noch derselbe.
  await phones[1].reload();
  await expect(phones[1].getByRole('heading', { name: 'Du bist dabei, Ben' })).toBeVisible();
  await check(page, 'Lobby');

  await page.getByRole('button', { name: 'Spiel starten' }).click();
  await expect(phones[0].getByRole('heading', { name: 'Kurz zuhören' })).toBeVisible();
  await expect(page.locator('.rule:visible')).toHaveCount(1);
  for (let n = 2; n <= 5; n++) {
    await page.getByRole('button', { name: 'Weiter' }).click();
    await expect(page.locator('.rule:visible')).toHaveCount(n);
  }
  await check(page, 'Erklärung');
  await page.getByRole('button', { name: 'Weiter' }).click();
  // Ein Entwurf übersteht das Neuladen.
  await phones[0].getByLabel('Deine Frage').fill('Angefangen');
  await phones[0].reload();
  await expect(phones[0].getByLabel('Deine Frage')).toHaveValue('Angefangen');
  await check(phones[0], 'Schreiben');
  for (const [i, phone] of phones.entries()) await writeAll(phone, names[i], 1);
  await expect(page.getByText('3 von 3 sind fertig')).toBeVisible();
  await check(page, 'Bildschirm beim Schreiben');
  await page.getByRole('button', { name: 'Spielphase starten' }).click();
  await expect(page.getByText('Kategorie 1 von 1')).toBeVisible();
  await check(page, 'Kategorie');
  await page.keyboard.press('w');

  for (let round = 0; round < 3; round++) {
    await expect(page.getByText(`Frage ${round + 1} von 3`)).toBeVisible();
    const title = await page.locator('.stage-question').innerText();
    expect(title).toContain(TRICKY);
    const author = names.findIndex((n) => title.startsWith(n));
    const [right, wrong] = phones.filter((_, i) => i !== author);
    await expect(phones[author].getByRole('heading', { name: 'Deine Frage' })).toBeVisible();
    await expect(right.getByRole('button', { name: 'Richtig' })).toBeDisabled();
    await right.getByRole('button', { name: 'Richtig' }).click();
    await expect(page.getByText('1 von 2 getippt')).toBeVisible();
    if (!round) { await check(page, 'Frage'); await check(wrong, 'Tippen'); }
    await wrong.getByRole('button', { name: 'Falsch A' }).click();
    // Haben alle getippt, wartet niemand auf den Timer.
    await expect(page.getByText('Am schnellsten richtig')).toBeVisible();
    await expect(page.getByText(`Frage von ${names[author]}`)).toBeVisible();
    await expect(right.getByRole('heading', { name: 'Richtig' })).toBeVisible();
    await expect(wrong.getByRole('heading', { name: 'Falsch' })).toBeVisible();
    if (!round) { await check(page, 'Auswertung'); await check(right, 'Richtig'); await check(wrong, 'Falsch'); }
    await page.getByRole('button', { name: 'Zu den Strafen' }).click();
    await expect(wrong.getByRole('heading', { name: 'Du bist dran' })).toBeVisible();
    if (!round) { await check(page, 'Strafe'); await check(wrong, 'Strafe wählen'); }
    if (round === 2) {
      await page.getByRole('button', { name: 'Pflicht' }).click();
      await expect(page.getByText(/^Pflicht von /)).toBeVisible();
      await wrong.getByRole('button', { name: 'Lieber 2 Schlucke trinken' }).click();
      await expect(page.getByText('2 Schlucke, ohne Alkohol. Prost!')).toBeVisible();
      await page.getByRole('button', { name: 'Erledigt' }).click();
    } else {
      await wrong.getByRole('button', { name: 'Wahrheit' }).click();
      await expect(page.getByText(/^Wahrheit von /)).toBeVisible();
      await wrong.getByRole('button', { name: 'Erledigt' }).click();
    }
  }
  await expect(page.getByRole('heading', { name: 'Rangliste' })).toBeVisible();
  await check(page, 'Rangliste');
  await expect(phones[0].getByRole('heading', { name: /^Platz \d von 3$/ })).toBeVisible();
  await page.getByRole('button', { name: 'Zur Siegerehrung' }).click();
  // Von unten nach oben: Der letzte Platz ist zuerst zu sehen.
  await expect(page.locator('.rank.is-in')).toHaveCount(1);
  await expect(page.locator('.rank').last()).toHaveClass(/is-in/);
  await expect(page.getByText(/ gewinnt!$|^Gewonnen haben /)).toBeVisible({ timeout: 10_000 });
  await expect(page.locator('.rank.is-in')).toHaveCount(3);

  await page.getByRole('button', { name: 'Verwalten' }).click();
  await page.getByRole('button', { name: 'Spiel beenden' }).click();
  await page.getByRole('alertdialog').getByRole('button', { name: 'Spiel beenden' }).click();
  await expect(page.getByRole('button', { name: 'Spiel eröffnen' })).toBeVisible();
  await expect(phones[2].getByRole('heading', { name: 'Mitspielen' })).toBeVisible();
  expect(errors).toEqual([]);
  for (const phone of phones) await phone.context().close();
});

test('Karte anlegen, finden, löschen und zurückholen', async ({ page }) => {
  await page.goto('/#/karten');
  await expect(page.locator('.list-row')).toHaveCount(10);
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
  expect(plain).toEqual([]);
});

designTests(test, expect, ['#/', '#/karten', '#/karten?art=pflicht', '#/suche', '#/suche?q=e', '#/mehr', '#/settings', '#/settings/konto', '#/settings/darstellung', '#/settings/werkzeuge', '#/settings/hilfe', '#/settings/verwaltung', '#/gibt-es-nicht', 'mit/index.html']);
