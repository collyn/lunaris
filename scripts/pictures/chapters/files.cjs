const fs = require('fs'), path = require('path');
// The pictures of the page "Files and clipboard" (the web page): the file
// manager with the files of the sample "Office PC".
require('../kit/web.cjs')(async (k) => {
  const at = (...p) => path.join(k.dir, ...p);
  for (const d of ['Desktop', 'Documents/Invoices', 'Documents/Reports', 'Downloads']) fs.mkdirSync(at(d), { recursive: true });
  for (const [name, size] of [['Budget 2026.xlsx', 48200], ['Meeting notes.docx', 26100], ['Price list.pdf', 734003], ['Poster.png', 2734003]]) fs.writeFileSync(at('Documents', name), Buffer.alloc(size));
  const p = await k.signIn({ width: 1180, height: 640 });
  await p.locator('.host-card', { hasText: 'Office PC' }).locator('.host-card-files').click();
  await p.locator('.fm-path input').waitFor();
  await k.wait(1500);
  await p.locator('.fm-row', { hasText: 'Documents' }).dblclick();
  await p.locator('.fm-row', { hasText: 'Budget 2026' }).waitFor();
  // Something in the list of transfers.
  await p.locator('.fm-actions input[type=file]').first().setInputFiles([{ name: 'Travel plan.docx', mimeType: 'application/octet-stream', buffer: Buffer.alloc(31000) }]);
  await k.wait(1500);
  await p.locator('.fm-row', { hasText: 'Price list' }).click();
  // The sample computer's folder is a temporary one: shown as a usual path.
  await p.evaluate(() => { document.querySelector('.fm-path input').value = '/home/alice/Documents'; });
  await k.mark(p, [p.locator('.fm-places'), p.locator('.fm-path'), p.locator('.fm-actions'), p.locator('.fm-transfers-head strong')]);
  await k.shot(p, 'web', { of: p.locator('.fm'), pad: 14 });
}, { live: true });
