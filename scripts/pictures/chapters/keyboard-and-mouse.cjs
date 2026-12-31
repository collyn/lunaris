// The web page's pictures of the page "Keyboard, mouse and gamepad".
require('../kit/web.cjs')(async (k) => {
  const p = await k.signIn({ width: 1280, height: 560 });
  await p.evaluate(() => localStorage.setItem('lunaris_header_pinned', 'true'));
  await p.reload(); await p.getByText('Office PC').first().waitFor(); await k.wait(1500);
  await p.locator('.host-card', { hasText: 'Office PC' }).locator('.host-card-connect').click();
  await p.waitForFunction(() => { const v = document.querySelector('.stream-video-view.visible'); return v && v.videoWidth > 0; }, null, { timeout: 30000 });
  await k.wait(3000);
  await p.locator('.stream-header-bar').getByRole('button', { name: k.lang === 'vi' ? 'Phím đặc biệt' : 'Special keys' }).first().click();
  await k.shot(p, 'web-keys');
}, { live: true });
