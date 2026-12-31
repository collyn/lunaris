// "Check the connection" of a computer, with a real one to answer.
require('../kit/web.cjs')(async (k) => {
  const t = (en, v) => (k.lang === 'vi' ? v : en);
  const p = await k.signIn({ width: 1180, height: 800 });
  await p.getByRole('button', { name: t('More actions for Office PC', 'Thao tác khác với Office PC') }).click();
  await p.getByRole('menuitem', { name: t('Check the connection', 'Kiểm tra kết nối') }).click();
  await p.locator('.connection-check-lines').waitFor({ timeout: 40000 });
  await k.shot(p, 'check', { of: p.locator('.connection-check-card'), pad: 14 });
}, { live: true });
