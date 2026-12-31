// The first page of a new server: setup code, name and password.
require('../kit/web.cjs')(async (k) => {
  const p = await k.page({ width: 900, height: 1050 });
  await p.goto(k.url);
  const code = p.locator('#setupCode');
  await code.waitFor();
  await code.fill('k7m2-9xqd-4rtp');
  await p.locator('#setupUsername').fill('alice');
  await p.locator('#setupPassword').fill('sample-Pass-4821');
  await p.locator('#setupConfirm').fill('sample-Pass-4821');
  await p.locator('#setupConfirm').blur();
  await k.mark(p, [code, p.locator('#setupUsername'), p.locator('#setupPassword'), p.locator('.auth-submit-btn')]);
  await k.shot(p, 'first-page', { of: p.locator('.auth-card') });
}, { setup: true, empty: true });
