// The account: two-step sign-in, recovery codes, sign-ins, the notice of a
// new one, signing in with a code. The QR code and the key are blurred, the
// recovery codes made up.
const { createHmac } = require('crypto');
function totp(secret) {
  let bits = '';
  for (const c of secret.replace(/=+$/, '')) bits += 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'.indexOf(c).toString(2).padStart(5, '0');
  const key = Buffer.from(bits.match(/.{8}/g).map((b) => parseInt(b, 2)));
  const step = Buffer.alloc(8);
  step.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30000)));
  const h = createHmac('sha1', key).update(step).digest(), o = h[19] & 15;
  return String((h.readUInt32BE(o) & 0x7fffffff) % 1000000).padStart(6, '0');
}
require('../kit/web.cjs')(async (k) => {
  const p = await k.signIn({ width: 1180, height: 760 });
  const host = () => p.getByText(k.url, { exact: true }).evaluate((e) => { e.textContent = 'https://desk.example'; }).catch(() => {});
  await host();
  const vi = k.lang === 'vi';
  const t = (en, v) => (vi ? v : en);

  // Another browser signs in to the same account.
  await fetch(`${k.url}/api/auth/login`, { method: 'POST', headers: { 'Content-Type': 'application/json', 'User-Agent': 'Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0', 'X-Forwarded-For': '203.0.113.25' }, body: JSON.stringify({ username: 'admin', password: k.password }) });
  await p.reload();
  await p.locator('.signin-notice').first().waitFor({ timeout: 10000 });
  await host();
  await k.shot(p, 'notice', { of: p.locator('.signin-notices'), pad: 12 });

  const shield = p.getByRole('button', { name: t('Account security', 'Bảo mật tài khoản'), exact: true });
  await k.mark(p, [p.getByRole('button', { name: t('Sign in another device', 'Đăng nhập thiết bị khác') }), shield, p.locator('.btn-logout')]);
  await k.shot(p, 'where', { clip: { x: 540, y: 0, width: 640, height: 56 } });
  await k.mark(p, []);

  await shield.click();
  const card = p.locator('.mfa-card');
  await p.locator('#mfaSetupPassword').fill(k.password);
  await k.shot(p, 'off', { of: card, pad: 16 });

  await p.getByRole('button', { name: t('My sign-ins', 'Phiên đăng nhập của tôi') }).click();
  const mine = p.locator('.admin-modal').last();
  await mine.locator('tbody tr').first().waitFor();
  await mine.locator('code').evaluateAll((all) => all.forEach((e) => { if (e.textContent === '127.0.0.1') e.textContent = '192.168.1.10'; }));
  await k.shot(p, 'sign-ins', { of: mine, pad: 12 });
  await mine.locator('.btn-close-modal').click();
  if (!await card.isVisible().catch(() => false)) await shield.click();

  await p.locator('#mfaSetupPassword').fill(k.password);
  await card.locator('button[type=submit]').click();
  await p.locator('.mfa-secret').waitFor();
  const secret = (await p.locator('.mfa-secret').textContent()).replace(/\s/g, '');
  await p.addStyleTag({ content: '.mfa-qr img { filter: blur(7px); } .mfa-secret { filter: blur(6px); }' });
  await k.mark(p, [p.locator('.mfa-qr'), p.locator('.mfa-secret-row'), p.locator('#mfaSetupCode')]);
  await k.shot(p, 'setup', { of: card, pad: 16 });
  await k.mark(p, []);
  await p.locator('#mfaSetupCode').fill(totp(secret));
  await card.locator('button[type=submit]').click();
  await p.locator('.mfa-recovery-list').waitFor();
  await p.locator('.mfa-recovery-list code').evaluateAll((all) => all.forEach((e, i) => { e.textContent = `${'abcdefghjk'[i]}x7m-0000-samp`; }));
  await k.shot(p, 'codes', { of: card, pad: 16 });

  // A device that wants to sign in shows a code.
  const other = await k.page({ width: 900, height: 860 });
  await other.goto(k.url);
  await other.getByText(t('Sign in with a QR code or a code', 'Đăng nhập bằng mã QR hoặc mã')).click();
  const code = other.locator('.device-login-code');
  await code.waitFor();
  await code.evaluate((e) => { e.textContent = 'BCDF-GHJK'; });
  await other.addStyleTag({ content: '.device-login-qr { filter: blur(7px); } .device-login-note { display: none; }' });
  await k.shot(other, 'code', { of: other.locator('.auth-card'), pad: 12 });
});
