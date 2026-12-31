// Users, groups and rights: sample people and groups are made through the
// server's API, the pictures through the page.
require('../kit/web.cjs')(async (k) => {
  const p = await k.signIn({ width: 1180, height: 640 });
  const t = k.lang === 'vi'
    ? { admin: 'Quản trị', users: 'Người dùng', groups: 'Nhóm', addUser: 'Thêm người dùng', edit: 'Sửa người dùng', shop: 'Cửa hàng', office: 'Văn phòng', shopNote: 'Quầy và lễ tân', officeNote: 'Máy của phòng kế toán' }
    : { admin: 'Administration', users: 'Users', groups: 'Groups', addUser: 'Add user', edit: 'Edit User', shop: 'Shop', office: 'Office', shopNote: 'Counter and reception', officeNote: 'The accounting computers' };
  const token = await p.evaluate(() => Object.values(localStorage).find((v) => /^eyJ/.test(v)));
  const api = async (method, path, body) => {
    const r = await fetch(k.url + path, { method, headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json', 'User-Agent': await p.evaluate(() => navigator.userAgent) }, body: body && JSON.stringify(body) });
    if (!r.ok) throw new Error(`${path}: ${r.status} ${await r.text()}`);
    return r.json().catch(() => null);
  };
  const user = (username, role = 'user') => api('POST', '/api/admin/users', { username, role, password: 'sample-Pass-7310' });
  const lan = await user('lan'), minh = await user('minh'), tom = await user('tom'), ha = await user('ha', 'admin');
  void ha;
  const office = await api('POST', '/api/admin/groups', { name: t.office, note: t.officeNote });
  const shop = await api('POST', '/api/admin/groups', { name: t.shop, note: t.shopNote });
  await api('PUT', `/api/admin/groups/${office.id}`, { name: t.office, note: t.officeNote, user_ids: [lan.id, minh.id], host_ids: ['office', 'laptop', 'web'], manager_id: '' });
  await api('PUT', `/api/admin/groups/${shop.id}`, { name: t.shop, note: t.shopNote, user_ids: [minh.id], host_ids: ['reception', 'living'], manager_id: lan.id });
  await api('PUT', `/api/admin/users/${tom.id}`, { is_active: false });

  await p.getByRole('button', { name: t.admin, exact: true }).click();
  await p.locator('.admin-sub-tabs').getByText(t.users, { exact: true }).click();
  await p.getByText('minh').first().waitFor();
  await p.getByText(k.url, { exact: true }).evaluate((e) => { e.textContent = 'https://desk.example'; });
  const table = p.locator('.admin-table-container').first();
  const row = p.locator('.admin-table tbody tr', { hasText: 'minh' }).first();
  await k.mark(p, [p.getByRole('button', { name: t.addUser }), row.locator('.edit'), row.locator('.delete')]);
  const b = await table.boundingBox();
  await k.shot(p, 'users', { clip: { x: 0, y: 0, width: 1180, height: Math.min(640, b.y + b.height + 16) } });
  await k.mark(p, []);

  await p.getByRole('button', { name: t.addUser }).click();
  const box = p.locator('.admin-modal');
  await box.locator('input').nth(0).fill('mai');
  await box.locator('input').nth(1).fill('sample-Pass-7310');
  await k.shot(p, 'add', { of: box, pad: 20 });
  await box.locator('.btn-close-modal').click();

  await p.setViewportSize({ width: 1180, height: 820 });
  await row.locator('.edit').click();
  await k.mark(p, await box.locator('.form-group').all());
  await p.locator('.picture-mark').evaluateAll((all) => all.forEach((e) => { e.style.left = `${parseFloat(e.style.left) - 20}px`; e.style.top = `${parseFloat(e.style.top) + 8}px`; }));
  await k.shot(p, 'edit', { of: box, pad: 20 });
  await k.mark(p, []);
  await box.locator('.btn-close-modal').click();

  await p.setViewportSize({ width: 1180, height: 1120 });
  await p.locator('.admin-sub-tabs').getByText(t.groups, { exact: true }).click();
  await p.locator('.admin-group-card', { hasText: t.shop }).click();
  await k.mark(p, [p.locator('.admin-group-card', { hasText: t.shop }), p.locator('#groupManager'), p.locator('.membership-column').nth(0), p.locator('.membership-column').nth(1), p.locator('.group-detail-header .btn-primary')]);
  const d = await p.locator('.admin-groups-layout').boundingBox();
  await k.shot(p, 'groups', { clip: { x: 0, y: 190, width: 1180, height: Math.min(1120, d.y + d.height + 16) - 190 } });
});
