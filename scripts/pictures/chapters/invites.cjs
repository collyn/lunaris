// Inviting a guest: the dialog, the link, what the guest sees.
require('../kit/web.cjs')(async (k) => {
  const p = await k.signIn({ width: 1180, height: 860 });
  const vi = k.lang === 'vi';
  const t = (en, v) => (vi ? v : en);
  const more = p.getByRole('button', { name: t('More actions for Office PC', 'Thao tác khác với Office PC') });
  const open = async () => {
    await more.click();
    await p.getByRole('menuitem', { name: t('Invite someone (a link)', 'Mời người khác (gửi link)') }).click();
    await p.locator('.invite-dialog').waitFor();
  };
  await more.click();
  const menu = p.locator('.card-menu[role=menu]');
  await k.mark(p, [more, menu.getByRole('menuitem', { name: t('Invite someone (a link)', 'Mời người khác (gửi link)') })]);
  const m = await menu.boundingBox(), b = await more.boundingBox();
  const x = Math.min(m.x, b.x) - 40, y = b.y - 190;
  await k.shot(p, 'menu', { clip: { x: Math.max(0, x), y, width: Math.max(m.x + m.width, b.x + b.width) + 24 - Math.max(0, x), height: Math.min(860, m.y + m.height + 16) - y } });
  await k.mark(p, []);
  await p.keyboard.press('Escape');
  await p.mouse.click(5, 850);

  await open();
  const box = p.locator('.invite-dialog');
  await box.locator('input').first().fill(t('IT support', 'Kỹ thuật viên'));
  await box.locator('input[type=checkbox]').first().check();
  await k.mark(p, [box.locator('form > label').nth(0), box.locator('.invite-row label').nth(0), box.locator('.invite-row label').nth(1), box.locator('.invite-check').nth(0), box.locator('.invite-check').nth(1)]);
  // Beside the words, not on them.
  await p.locator('.picture-mark').evaluateAll((all) => all.forEach((e) => { e.style.left = `${parseFloat(e.style.left) - 13}px`; e.style.top = `${parseFloat(e.style.top) + 9}px`; }));
  await k.shot(p, 'dialog', { of: box, pad: 16 });
  await k.mark(p, []);
  await box.locator('button[type=submit]').click();
  await box.locator('.invite-link-box').waitFor();
  const link = box.locator('.invite-link-box input');
  await box.locator('.invite-list').waitFor();
  await k.wait(1200);
  const real1 = await link.inputValue();
  if (!real1.includes('lnv_')) throw new Error('no link');
  await link.evaluate((e) => { e.value = 'https://desk.example/invite#lnv_sample…'; });
  await k.mark(p, [box.locator('.invite-link-box .btn-primary'), box.locator('.invite-item .btn-secondary')]);
  await k.shot(p, 'link', { of: box, pad: 16 });
  await k.mark(p, []);

  // The guest: a link that lets in without asking (nobody sits here).
  await box.getByText(t('Make another', 'Tạo link khác')).click();
  await box.locator('input[type=checkbox]').nth(1).uncheck();
  await box.locator('button[type=submit]').click();
  await box.locator('.invite-link-box').waitFor();
  const real = await link.inputValue();
  const g = await k.page({ width: 1100, height: 640 });
  await g.goto(real);
  await g.locator('#guestName').fill('Tom');
  await k.shot(g, 'guest-name', { of: g.locator('.auth-card'), pad: 14 });
  await g.locator('button[type=submit]').click();
  await k.wait(6000);
  await g.mouse.move(550, 300);
  await g.getByTitle(t('Show the bar', 'Hiện thanh công cụ')).first().click();
  await k.wait(700);
  await k.shot(g, 'guest');
}, { live: true });
