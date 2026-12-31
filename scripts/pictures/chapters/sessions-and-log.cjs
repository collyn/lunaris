// Sign-ins, the access log and the sessions on a computer: a few sample
// people do things first, so that there is something to see.
require('../kit/web.cjs')(async (k) => {
  const vi = k.lang === 'vi';
  const t = (en, v) => (vi ? v : en);
  const p = await k.signIn({ width: 1180, height: 760 });
  const token = await p.evaluate(() => Object.values(localStorage).find((v) => /^eyJ/.test(v)));
  const agent = await p.evaluate(() => navigator.userAgent);
  const api = async (method, path, body) => {
    const r = await fetch(k.url + path, { method, headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json', 'User-Agent': agent }, body: body && JSON.stringify(body) });
    if (!r.ok) throw new Error(`${path}: ${r.status} ${await r.text()}`);
    return r.json().catch(() => null);
  };
  const login = (username, password, ip, ua) => fetch(`${k.url}/api/auth/login`, { method: 'POST', headers: { 'Content-Type': 'application/json', 'User-Agent': ua, 'X-Forwarded-For': ip }, body: JSON.stringify({ username, password }) });
  const firefox = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0';
  const safari = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15';
  const pass = 'sample-Pass-7310';
  const minh = await api('POST', '/api/admin/users', { username: 'minh', role: 'user', password: pass });
  await api('POST', '/api/admin/users', { username: 'lan', role: 'user', password: pass });
  const hosts = await api('GET', '/api/hosts');
  const office = hosts.find((h) => h.name === 'Office PC').id;
  const group = await api('POST', '/api/admin/groups', { name: t('Office', 'Văn phòng'), note: '' });
  await api('PUT', `/api/admin/groups/${group.id}`, { name: t('Office', 'Văn phòng'), note: '', user_ids: [minh.id], host_ids: [office], manager_id: '' });
  await login('lan', 'wrong-password', '203.0.113.25', firefox);
  await login('lan', pass, '192.168.1.52', safari);
  await login('lan', pass, '192.168.1.31', firefox);

  // minh and the administrator on Office PC at once.
  const m = await k.signIn({ user: 'minh', password: pass, width: 1100, height: 640 });
  await m.getByRole('button', { name: t('Connect', 'Kết nối'), exact: true }).first().click();
  await k.wait(4000);
  const a = await k.signIn({ width: 1100, height: 700 });
  await a.locator('.host-card', { hasText: 'Office PC' }).getByRole('button', { name: t('Connect', 'Kết nối'), exact: true }).click();
  await k.wait(5000);
  const local = (page) => page.evaluate(() => {
    const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (w.nextNode()) w.currentNode.data = w.currentNode.data.replace('127.0.0.1', '192.168.1.10').replace('10.9.0.1', '192.168.1.20').replace(/http:\/\/192\.168\.1\.10:18090/, 'https://desk.example');
  });
  await a.mouse.move(550, 300);
  const show = a.getByTitle(t('Show the bar', 'Hiện thanh công cụ')).first();
  if (await show.isVisible().catch(() => false)) await show.click();
  await a.getByRole('button', { name: t('More', 'Thêm'), exact: true }).click();
  await a.getByText(t('Session settings…', 'Cài đặt phiên…')).click();
  await a.locator('.ssd-nav-item', { hasText: t('Sessions', 'Phiên kết nối') }).click();
  await a.locator('[data-session]').nth(1).waitFor();
  await local(a);
  await k.shot(a, 'sessions', { of: a.locator('.ssd').last(), pad: 10 });
  await m.close();
  await k.wait(1500);
  await a.close();
  await k.wait(1000);

  await p.bringToFront();
  await p.getByRole('button', { name: t('Administration', 'Quản trị'), exact: true }).click();
  await p.locator('.admin-sub-tabs').getByText(t('Users', 'Người dùng'), { exact: true }).click();
  await p.setViewportSize({ width: 1180, height: 1100 });
  await p.getByText(t('Sign-in sessions', 'Phiên đăng nhập'), { exact: true }).waitFor();
  await k.wait(1500);
  await local(p);
  const head = await p.locator('.section-header').nth(1).boundingBox(), table = await p.locator('.admin-table-container').nth(1).boundingBox();
  await k.shot(p, 'sign-ins', { clip: { x: 0, y: head.y - 12, width: 1180, height: Math.min(1100, table.y + table.height + 16) - head.y + 12 } });

  await p.locator('.admin-sub-tabs').getByText(t('Access log', 'Nhật ký truy cập'), { exact: true }).click();
  await p.locator('.audit-table tbody tr').nth(5).waitFor();
  await k.wait(800);
  await local(p);
  await k.mark(p, [p.locator('.audit-filters label').nth(0), p.locator('.audit-filters label').nth(1), p.locator('.audit-filters label').nth(2), p.locator('.audit-filters label').nth(3), p.locator('.section-header .btn-secondary')]);
  await p.locator('.picture-mark').evaluateAll((all) => all.slice(0, 4).forEach((e) => { e.style.top = `${parseFloat(e.style.top) - 8}px`; }));
  const log = await p.locator('.section-header').first().boundingBox();
  await k.shot(p, 'log', { clip: { x: 0, y: log.y - 14, width: 1180, height: (await p.locator('.audit-table tbody tr').nth(10).boundingBox()).y - log.y + 14 } });
  await k.mark(p, []);
  const keep = p.locator('.audit-retention');
  await keep.scrollIntoViewIfNeeded();
  await k.shot(p, 'keep', { of: keep, pad: 14 });
}, { live: true });
