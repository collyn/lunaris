// Adding a computer on the web page, and the page its link opens.
require('../kit/web.cjs')(async (k) => {
  // The addresses of a real server; here there is only this box's own.
  const hex = '3F9A0C5E7B21D4866A9FE2C1078B45D03F9A0C5E7B21D4866A9FE2C1078B45D0';
  const install = { script_origin: 'https://192.168.1.5:8443', spki_sha256: 'c2FtcGxlLXNhbXBsZS1zYW1wbGUtc2FtcGxlLTEyMzQ=', cert_sha256: hex };
  let remote = false;
  const samples = async (p) => {
    await p.route('**/api/admin/install-tokens**', async (r) => {
      const a = await r.fetch();
      const body = await a.json().catch(() => null);
      if (body && body.token) Object.assign(body, { token: 'lit_sample0sample0sample0', add_code: '7KQ2M-4XNRD', install });
      await r.fulfill({ response: a, json: body });
    });
    await p.route('**/api/admin/server/lunadesk', (r) => r.fulfill({ json: remote
      ? { phase: 'connected', service: 'https://lunadesk.net', linked: true, name: 'quiet-maple', url: 'https://quiet-maple.lunadesk.link', require_mfa: true }
      : { phase: 'unlinked', service: 'https://lunadesk.net', linked: false } }));
  };
  const open = async (o) => {
    const p = await k.page(o);
    await samples(p);
    await p.goto(k.url);
    await p.locator('input').first().fill('admin');
    await p.locator('input[type=password]').fill(k.password);
    await p.keyboard.press('Enter');
    await p.getByText('Office PC').first().waitFor();
    await k.wait(1200);
    return p;
  };
  const card = '.add-host-card';
  // One computer that also reaches RustDesk, Sunshine, RDP and VNC ones.
  const kinds = [['rustdesk', 'RustDesk'], ['sunshine', 'Sunshine'], ['rdp', 'Remote Desktop (RDP)'], ['vnc', 'VNC']].map(([id, name]) => ({ id, name, fields: [] }));
  k.sockets.office.send(JSON.stringify({ event: 'Sources', data: { sources: [], connectors: kinds, manageable: true, addresses: ['192.168.1.20'],
    build: { version: '0.13.1', os: 'windows', install: 'manual', remote_restart: true, remote_update: true, guests: true } } }));

  let p = await open({ width: 1100, height: 1000 });
  await p.locator('.section-actions .btn-primary').click();
  await p.locator('.add-link code').waitFor();
  await k.mark(p, [p.locator('.add-link-places button').nth(0), p.locator('.add-link-places button').nth(1), p.locator('.add-link .install-copy-btn'), p.locator('.add-link-wait')]);
  await k.shot(p, 'web-private', { of: p.locator(card) });
  await k.mark(p, []);

  // The other ways: how many, the join code.
  await p.setViewportSize({ width: 1100, height: 2200 });
  await p.addStyleTag({ content: '.add-host-card, .add-host-card .add-host-body { max-height: none !important }' });
  await p.locator('details.install-more summary').click();
  const count = p.locator('.add-link-count'), code = p.locator('.install-join-after');
  await k.mark(p, [count, p.locator('.install-os-tabs'), code]);
  const a = await p.locator('details.install-more').boundingBox(), b = await code.boundingBox();
  await k.shot(p, 'web-other-ways', { clip: { x: a.x - 14, y: a.y - 14, width: a.width + 28, height: b.y + b.height - a.y + 28 } });
  await p.context().close();

  remote = true;
  p = await open({ width: 1100, height: 1000 });
  await p.locator('.section-actions .btn-primary').click();
  await p.locator('.add-link code').waitFor();
  await k.wait(1500);
  await k.shot(p, 'web-public', { of: p.locator(card) });
  await p.context().close();

  // The menu of a computer.
  p = await open({ width: 1100, height: 1300 });
  await p.locator('.card-menu-btn').first().click();
  await k.shot(p, 'web-menu', { of: p.locator('.card-menu').first(), pad: 6 });

  // What the link opens on a Windows computer: a real token of this server.
  const login = await (await fetch(`${k.url}/api/auth/login`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: k.password }) })).json();
  const made = await (await fetch(`${k.url}/api/admin/install-tokens`, { method: 'POST', headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${login.token}` }, body: JSON.stringify({ label: 'x', valid_hours: 24, max_uses: 1 }) })).json();
  const context = await k.browser.newContext({ viewport: { width: 760, height: 560 }, locale: k.lang === 'vi' ? 'vi-VN' : 'en-US',
    userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36' });
  const w = await context.newPage();
  await w.goto(`${k.url}/a/${made.add_code}`);
  await k.shot(w, 'link-windows', { of: w.locator('main'), pad: 0 });
});
