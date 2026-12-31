// Turning remote access on (what Lunadesk answers is given here), the
// address, the relays, the connection check.
const luna = { phase: 'unlinked', service: 'https://lunadesk.net', linked: false, require_mfa: true };
let state = luna;
require('../kit/web.cjs')(async (k) => {
  const p = await k.page({ width: 1100, height: 800 });
  await p.route('**/api/admin/server/lunadesk', (r) => r.fulfill({ json: state }));
  await p.route('**/api/admin/server/lunadesk/link', (r) => {
    state = { ...luna, phase: 'pending', code: 'WXQT-7304', verify_url: 'https://lunadesk.net/link', expires_in: 600 };
    return r.fulfill({ json: state });
  });
  await p.goto(k.url);
  await p.locator('input').first().fill('admin');
  await p.locator('input[type=password]').fill(k.password);
  await p.keyboard.press('Enter');
  await p.getByText('Office PC').first().waitFor();
  await p.locator('.remote-card').waitFor();
  await k.shot(p, 'offer', { of: p.locator('.remote-card'), pad: 10 });

  await p.locator('.remote-card .btn-primary').click();
  const wizard = p.locator('.remote-wizard');
  await wizard.waitFor();
  await wizard.locator('.host-confirm-actions .btn-primary').click();
  await wizard.locator('.remote-code').waitFor();
  await k.mark(p, [wizard.locator('.remote-open-btn'), wizard.locator('.remote-code')]);
  await k.shot(p, 'code', { of: wizard });
  await k.mark(p, []);
  state = { ...luna, phase: 'connected', linked: true, name: 'quiet-maple', url: 'https://quiet-maple.lunadesk.link' };
  await wizard.locator('.remote-warn').waitFor();
  await k.shot(p, 'done', { of: wizard });
  await wizard.locator('.host-confirm-actions .btn-primary').click();

  // Administration, Remote access.
  await p.locator('.admin-nav-tabs .nav-tab').nth(1).click();
  await p.locator('.admin-sub-tabs .nav-tab').nth(3).click();
  await p.locator('.ssd-info').first().waitFor();
  await p.setViewportSize({ width: 1100, height: 1100 });
  await k.shot(p, 'page', { of: p.locator('.admin-page-container') });

  // The relays: what the built-in one says on a server at 192.168.1.5.
  await p.route('**/api/admin/turn-servers/builtin', (r) => r.fulfill({ json: { enabled: true, port: 3478, relay_ports: [49160, 49260], public_ip: null,
    urls: ['turn:192.168.1.5:3478?transport=udp'], started_at: Math.floor(new Date(2026, 5, 12, 9, 30) / 1000), total_allocations: 14, total_bytes: 734003200, active: [] } }));
  await p.locator('.admin-sub-tabs .nav-tab').nth(4).click();
  await p.locator('.badge-tech').first().waitFor();
  await k.wait(600);
  await k.shot(p, 'relays', { of: p.locator('.admin-page-container') });

  // The check of the connection to a real agent.
  await p.locator('.admin-nav-tabs .nav-tab').first().click();
  const office = p.locator('.host-card').filter({ hasText: 'Office PC' }).first();
  await office.locator('.card-menu-btn').click();
  await p.getByRole('menuitem', { name: k.lang === 'vi' ? 'Kiểm tra kết nối' : 'Check the connection' }).click();
  await p.locator('.connection-check-lines').waitFor();
  await k.shot(p, 'check', { of: p.locator('.connection-check-card') });
}, { live: true });
