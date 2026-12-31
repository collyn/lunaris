// The web page's sign-in, and the code of another device. The page is opened
// at the box's network address, as a phone would see it; the addresses of
// the devices shown are made up.
require('../kit/web.cjs')(async (k) => {
  const url = k.url.replace('127.0.0.1', '10.9.0.1');
  const open = async (o) => { const p = await k.page(o); await p.goto(url); await p.locator('#password').waitFor(); return p; };
  const p = await open({ width: 900, height: 940 });
  await p.locator('#username').fill('alice');
  await p.locator('#password').fill('sample-pass');
  await k.shot(p, 'web-form', { of: p.locator('.auth-card') });
  await p.locator('.device-login-switch').first().click();
  await p.locator('.device-login-qr').waitFor();
  const code = (await p.locator('.device-login-code').textContent()).trim();
  await k.shot(p, 'web-code', { of: p.locator('.auth-card') });

  const q = await k.page({ width: 1100, height: 760 });
  await q.route('**/api/auth/device/*', async (route) => {
    const r = await route.fetch(), d = await r.json();
    await route.fulfill({ response: r, json: { ...d, ip: '192.168.1.52', your_ip: '192.168.1.20', same_network: true } });
  });
  await q.goto(url);
  await q.locator('#username').fill('admin');
  await q.locator('#password').fill(k.password);
  await q.keyboard.press('Enter');
  await q.getByText('Office PC').first().waitFor();
  for (const b of await q.locator('.update-banner-close').all()) await b.click().catch(() => {});
  await k.wait(800);
  await k.mark(q, [q.locator('.nav-user-panel .icon-btn').first(), q.locator('.nav-user-panel .btn-logout')]);
  await k.shot(q, 'web-top', { clip: { x: 400, y: 0, width: 700, height: 64 } });
  await k.mark(q, []);
  await q.locator('.nav-user-panel .icon-btn').first().click();
  await q.locator('.device-login-input').fill(code);
  await q.locator('.admin-modal .btn-primary').click();
  await q.locator('.device-login-warning').waitFor();
  await k.shot(q, 'web-approve', { of: q.locator('.admin-modal'), pad: 0 });
});
