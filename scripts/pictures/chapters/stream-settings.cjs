// The web page's pictures of the page "Picture, sound and stream settings".
require('../kit/web.cjs')(async (k) => {
  const p = await k.signIn({ width: 1000, height: 760 });
  await p.getByText(k.lang === 'vi' ? 'Cài đặt stream mặc định' : 'Default stream settings').first().click();
  await p.locator('.ssd').waitFor();
  await k.shot(p, 'web-dialog', { of: p.locator('.ssd'), pad: 0 });
});
