// The list of computers on the web page: Office PC is reached in three ways
// (two of them through the web server), Living room can be woken.
const version = require('child_process').execFileSync(process.env.SERVER, ['--version']).toString().match(/\d+\.\d+\.\d+/)[0];
require('../kit/web.cjs')(async (k) => {
  const tell = (id, data) => k.sockets[id].send(JSON.stringify({ event: 'Sources', data }));
  const build = (os) => ({ version, os, install: 'manual', guests: true });
  const kinds = [
    { id: 'rustdesk', name: 'RustDesk (by IP address)', fields: [], capabilities: {} },
    { id: 'sunshine', name: 'Sunshine', fields: [], capabilities: {} },
    { id: 'rdp', name: 'Remote Desktop (RDP)', fields: [], capabilities: {} },
  ];
  const at = (id, name, connector, host, group) => ({ id, name, connector, group, online: true, values: { host } });
  tell('web', { build: build('linux'), addresses: ['10.0.0.3'], manageable: true, connectors: kinds, sources: [
    at('s1', 'Office PC', 'rustdesk', '192.168.1.20', 'host:office'), at('s2', 'Office PC', 'sunshine', '192.168.1.20', 'host:office'),
    at('s3', 'Accounting', 'rdp', '192.168.1.71'),
  ] });
  await k.wait(800);
  await k.join({ ...k.computers.find((c) => c.id === 'living'), off: false });
  tell('living', { sources: [], connectors: [], manageable: true, addresses: ['192.168.1.44'], build: build('windows'),
    interfaces: [{ ip: '192.168.1.44', prefix: 24, mac: '02:00:00:00:00:44' }] });
  await k.wait(500);
  k.sockets.living.close();
  await k.wait(500);

  const p = await k.signIn({ height: 760 });
  const card = (name) => p.locator('.host-card').filter({ has: p.locator('.host-name', { hasText: name }) });
  const box = async (...parts) => {
    const b = [];
    for (const l of parts) b.push(await l.boundingBox());
    const x = Math.min(...b.map((r) => r.x)) - 14, y = Math.min(...b.map((r) => r.y)) - 14;
    return { x, y, width: Math.max(...b.map((r) => r.x + r.width)) + 14 - x, height: Math.max(...b.map((r) => r.y + r.height)) + 14 - y };
  };
  await card('Office PC').locator('.card-star').click();
  await p.mouse.move(5, 400);
  await k.mark(p, [p.locator('.finder-search'), p.locator('.type-chips'), p.locator('.show-chips'), p.locator('.finder-select').first(), p.locator('.finder-select').last(), p.locator('.view-toggle'), p.locator('.mode-switch')]);
  await k.shot(p, 'web-list');
  await k.mark(p, []);
  await p.setViewportSize({ width: 1280, height: 1000 });
  await card('Office PC').locator('.connect-more').click();
  await k.shot(p, 'web-ways', { clip: await box(card('Office PC'), p.locator('.connect-menu')) });
  await p.keyboard.press('Escape');
  await p.mouse.click(5, 500);
  await p.setViewportSize({ width: 1280, height: 1300 });
  await p.locator('.mode-switch button').first().click();
  await card('Office PC').locator('.card-menu-btn').click();
  await k.wait(300);
  await k.shot(p, 'web-simple', { clip: await box(card('Office PC'), card('Studio Mac'), p.locator('.simple-card-menu')) });
});
