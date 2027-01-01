// The pictures of the page "On a phone or tablet".
require('../kit/web.cjs')(async (k) => {
  const p = await k.signIn({ phone: true });
  await k.shot(p, 'computers');
  await p.locator('.host-card', { hasText: 'Office PC' }).locator('.host-card-connect').tap();
  await p.waitForFunction(() => { const v = document.querySelector('.stream-video-view.visible'); return v && v.videoWidth > 0; }, null, { timeout: 30000 });
  await k.wait(4000);
  const buttons = p.locator('.mobile-footer-bar .mobile-footer-btn');
  const n = await buttons.count();
  console.log(n, await buttons.evaluateAll((all) => all.map((b) => b.getAttribute('aria-label') || b.title)));
  await k.mark(p, Array.from({ length: n }, (_, i) => buttons.nth(i)));
  await k.shot(p, 'bar', { clip: { x: 0, y: 260, width: 390, height: 520 } });
  await k.mark(p, []);
  await buttons.nth(n - 2).tap();
  await k.shot(p, 'controls', { wait: 900 });
  await p.locator('.mobile-sheet-backdrop').tap({ position: { x: 100, y: 20 } });
  await k.wait(700);
  await buttons.nth(2).tap();
  await k.shot(p, 'keys', { wait: 1500, clip: { x: 0, y: 240, width: 390, height: 540 } });

  // A tablet held sideways: the bar at the top, with the keyboard and the touch controls.
  const w = await k.signIn({ phone: true, width: 1180, height: 820 });
  await w.locator('.host-card', { hasText: 'Office PC' }).locator('.host-card-connect').tap();
  await w.waitForFunction(() => { const v = document.querySelector('.stream-video-view.visible'); return v && v.videoWidth > 0; }, null, { timeout: 30000 });
  await k.wait(4000);
  // The bar hides by itself: its tab brings it back.
  const tab = w.locator('.stream-header-pull-tab');
  if (await tab.isVisible()) await tab.tap();
  await k.wait(700);
  const button = (en, vi) => w.locator('.simple-btn[aria-label="' + (k.lang === 'vi' ? vi : en) + '"]');
  const keyboard = button('Keyboard', 'Bàn phím'), touch = button('Touch control', 'Cách điều khiển bằng cảm ứng');
  await k.mark(w, [keyboard, touch]);
  await k.shot(w, 'tablet', { wait: 100, clip: { x: 0, y: 0, width: 1180, height: 420 } });
  await k.mark(w, []);
  await keyboard.tap();
  await w.locator('.mobile-keys-bar').waitFor({ timeout: 5000 });
  await keyboard.tap();
  await w.locator('.mobile-keys-bar').waitFor({ state: 'detached', timeout: 5000 });
  await touch.tap();
  await w.locator('.mobile-segmented').first().waitFor({ timeout: 5000 });
}, { live: true });
