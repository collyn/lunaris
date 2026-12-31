// Administration, Server: every part of it, as on a server installed from
// the Linux package with a newer release out.
require('../kit/web.cjs')(async (k) => {
  const p = await k.page({ width: 1100, height: 860 });
  await p.route('**/api/server/info', async (r) => {
    const a = await r.fetch(), body = await a.json();
    const [x, y, z] = body.version.split('.').map(Number), latest = `${x}.${y}.${z + 1}`;
    Object.assign(body, { data_dir: '/var/lib/lunaris', install: { kind: 'deb', arch: 'x86_64' }, self_update: { supported: true },
      ports: { http: 8090, https: 8443, editable: true },
      update: { checks: true, checked_at: Math.floor(new Date(2026, 5, 12, 9, 30) / 1000), latest, available: true, url: 'https://github.com/collyn/lunaris/releases/latest' },
      gateway: { enabled: true, state: 'running', program: '/usr/bin/lunaris-agent', failures: 0 } });
    await r.fulfill({ response: a, json: body });
  });
  await p.route('**/api/admin/server/lunadesk', (r) => r.fulfill({ json: { phase: 'connected', linked: true, service: 'https://lunadesk.net', url: 'https://quiet-maple.lunadesk.link' } }));
  await p.goto(k.url);
  await p.locator('input').first().fill('admin');
  await p.locator('input[type=password]').fill(k.password);
  await p.keyboard.press('Enter');
  await p.getByText('Office PC').first().waitFor();
  const notice = p.locator('.update-banner:not(.remote-card)').first();
  await notice.waitFor();
  await k.shot(p, 'notice', { of: notice, pad: 10 });
  await p.locator('.admin-nav-tabs .nav-tab').nth(1).click();
  await p.locator('.admin-sub-tabs .nav-tab').nth(6).click();
  await p.locator('.server-self-update').waitFor();
  const all = p.locator('.admin-page-container');
  await k.shot(p, 'version', { of: all });
  await p.setViewportSize({ width: 1100, height: 700 });
  const tab = (en, vi) => p.getByRole('button', { name: k.lang === 'vi' ? vi : en, exact: true }).or(p.getByRole('tab', { name: k.lang === 'vi' ? vi : en, exact: true })).last();
  await tab('Network', 'Mạng').click();
  await k.shot(p, 'network', { of: all });
  await tab('Server gateway', 'Cổng kết nối của máy chủ').click();
  await k.shot(p, 'gateway', { of: all });
  await p.setViewportSize({ width: 1100, height: 860 });
  await tab('Storage & backup', 'Lưu trữ & sao lưu').click();
  await k.shot(p, 'backup', { of: all });
});
