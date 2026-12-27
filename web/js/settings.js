// Inhalt der Einstellungen. Aufbau und Reihenfolge gibt das Kit vor, siehe kit/RULES.md.
import { nameOf } from '/kit/js/account.js';
import { html, render } from '/kit/js/dom.js';
import { lockBlock } from '/kit/js/lock.js';
import { appearanceBlocks, backupsBlock, deleteAccountBlock, jobsBlock, sessionBlock, settingsRoutes, versionBlock, versionValue } from '/kit/js/settings.js';
import { setupBlock } from '/kit/js/setup.js';
import { shortcutsBlock } from '/kit/js/shortcuts.js';
import { hapticsBlock } from '/kit/js/touch.js';
import { exportBlock, importBlock } from '/kit/js/transfer.js';
import { trashBlock } from '/kit/js/trash.js';

const firstSteps = {
  id: 'sec-erste-schritte', title: 'Erste Schritte',
  render: (host) => render(host, html`<p class="body-copy">Öffne unter „Spiel“ ein Spiel. Im Menü unten links gibt es Vollbild, Pause und Einstellungen. Die anderen scannen den QR-Code und brauchen kein Konto. Mit der Taste W geht es weiter.</p>`),
};

export const settings = settingsRoutes({
  konto: { value: nameOf, blocks: [lockBlock(), sessionBlock(), deleteAccountBlock()] },
  darstellung: { blocks: [...appearanceBlocks(), hapticsBlock()] },
  tools: {
    blocks: [
      importBlock({ hint: 'CSV-Datei mit den Spalten Art (Kategorie, Wahrheit, Pflicht oder Ersatz) und Text, auf Wunsch Hinweis. Du siehst vorher, was ankommt.' }),
      exportBlock({ files: [{ label: 'CSV für Excel', href: '/api/export.csv' }, { label: 'JSON', href: '/api/export.json' }] }),
      trashBlock(),
    ],
  },
  hilfe: { value: versionValue, blocks: [firstSteps, setupBlock(), shortcutsBlock(), versionBlock()] },
  verwaltung: { blocks: [backupsBlock(), jobsBlock()] },
});
