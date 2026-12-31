// Looking after computers from the web page: settings (a sample computer
// answers), an update, one that is off.
const settings = { remote_changes: true, direct_enabled: true, direct_port: 8091, has_password: true, approve_mode: 'password-click', server_sessions: 'trusted',
  allow_clipboard: true, allow_file_transfer: true, file_access: 'home', rustdesk_enabled: false, rustdesk_port: 21128, rustdesk_file_transfer: false,
  wayland_capture: 'auto', input_ready: true, version: '0.13.1', os: 'windows', cover_text: '', id_ask_new: true };
require('../kit/web.cjs')(async (k) => {
  const vi = k.lang === 'vi';
  const t = (en, v) => (vi ? v : en);
  // Reception has an older agent; Living room said its network card before it went off.
  const say = (ws, ip, build, more) => ws.send(JSON.stringify({ event: 'Sources', data: { sources: [], connectors: [], manageable: true, addresses: [ip], ...more,
    build: { version: '0.13.1', os: 'windows', install: 'windows', remote_restart: true, remote_update: true, guests: true, ...build } } }));
  say(k.sockets.reception, '192.168.1.60', { version: '0.13.0' });
  await k.wait(1000);
  const living = await k.join({ id: 'living', name: 'Living room', ip: '192.168.1.44', os: 'windows' });
  say(living, '192.168.1.44', {}, { interfaces: [{ ip: '192.168.1.44', prefix: 24, mac: '02:00:00:00:00:44' }] });
  await k.wait(500);
  living.close();
  await k.wait(500);
  const p = await k.signIn({ width: 1180, height: 760 });
  const menu = async (name, item) => {
    await p.getByRole('button', { name: t(`More actions for ${name}`, `Thao tác khác với ${name}`) }).click();
    await p.getByRole('menuitem', { name: item }).click();
  };
  await menu('Office PC', t('Computer settings', 'Cài đặt máy tính'));
  const box = p.locator('.csd');
  await box.locator('.csd-password-value').waitFor();
  await k.shot(p, 'web-settings', { of: box, pad: 10 });
  await box.locator('.ssd-nav-item').nth(3).click();
  await k.shot(p, 'web-cover', { of: box, pad: 10 });
  await box.locator('.ssd-close').click();

  await menu('Reception', t(/Agent and updates/, /Agent và cập nhật/));
  await p.locator('.agent-update-card').waitFor();
  await p.locator('.agent-update-card code').evaluateAll((all, url) => all.forEach((e) => { e.textContent = e.textContent.replaceAll(url, 'https://desk.example'); }), k.url);
  await k.shot(p, 'web-update', { of: p.locator('.agent-update-card'), pad: 14 });
  await p.keyboard.press('Escape');
  await p.locator('.agent-update-card .host-confirm-actions button').click().catch(() => {});

  const card = p.locator('.host-card', { hasText: 'Living room' });
  await k.mark(p, [card.getByText(t('Wake up', 'Bật máy'), { exact: true })]);
  await k.shot(p, 'web-wake', { of: card, pad: 14 });
}, { answer(c, m, send) { if (m.event === 'Settings') send('SettingsAnswer', { request_id: m.data.request_id, settings }); } });
