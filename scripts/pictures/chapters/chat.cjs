// The pictures of the page "Chat" (the web page), and the window that the
// person at the other computer sees (the real one, on the sample desktop).
const { spawn, spawnSync } = require('child_process');
const path = require('path');
require('../kit/web.cjs')(async (k) => {
  const say = (en, vi) => (k.lang === 'vi' ? vi : en);
  const p = await k.signIn({ width: 1180, height: 660 });
  await p.evaluate(() => localStorage.setItem('lunaris_header_pinned', 'true'));
  await p.reload(); await p.getByText('Office PC').first().waitFor(); await k.wait(3500);
  // The agent starts the tray program in English; again in the picture's language.
  const x = { ...process.env, DISPLAY: ':97' };
  spawnSync('pkill', ['-x', 'lunaris-approva']); await k.wait(500);
  const helper = spawn(path.join(path.dirname(process.env.AGENT), 'lunaris-approval-helper'), [], { stdio: 'ignore',
    env: { PATH: process.env.PATH, HOME: k.dir, DISPLAY: ':97', XDG_SESSION_TYPE: 'x11', XDG_RUNTIME_DIR: path.join(k.dir, 'run'), LANG: say('en_US.UTF-8', 'vi_VN.UTF-8') } });
  await k.wait(2500);
  await p.locator('.host-card', { hasText: 'Office PC' }).locator('.host-card-connect').click();
  await p.waitForFunction(() => { const v = document.querySelector('.stream-video-view.visible'); return v && v.videoWidth > 0; }, null, { timeout: 30000 });
  await k.wait(3000);
  const chat = p.locator('.simple-btn', { hasText: 'Chat' }).first();
  const write = async (text) => { await p.locator('.chat-input').fill(text); await p.keyboard.press('Enter'); await k.wait(1200); };
  const xdo = (...a) => spawnSync('xdotool', a, { env: x, encoding: 'utf8' }).stdout.trim();
  await chat.click();
  await write(say('Hello, I will set up the printer for you.', 'Chào bạn, mình sẽ cài máy in giúp bạn nhé.'));
  await k.wait(1500);
  const id = xdo('search', '--onlyvisible', '--name', say('Lunaris chat', 'Trò chuyện Lunaris')).split('\n')[0];
  if (!id) throw new Error('no chat window on the other computer');
  xdo('windowsize', id, '400', '330'); xdo('windowmove', id, '190', '430');
  await k.wait(600);
  const reply = async (text) => {
    const box = Object.fromEntries(xdo('getwindowgeometry', '--shell', id).split('\n').map(l => l.split('=')));
    const at = (dx, dy) => { xdo('mousemove', String(+box.X + dx), String(+box.Y + dy)); xdo('click', '1'); };
    at(200, +box.HEIGHT - 26);
    xdo('type', '--delay', '25', text); await k.wait(400);
    at(+box.WIDTH - 45, +box.HEIGHT - 26); await k.wait(1200);
    xdo('mousemove', '900', '800');
  };
  await reply(say('Thank you! It is the one in the hall.', 'Cảm ơn bạn! Là máy in ở sảnh.'));
  await p.locator('.chat-panel input[type=file]').setInputFiles([{ name: say('Printer guide.pdf', 'Hướng dẫn máy in.pdf'), mimeType: 'application/pdf', buffer: Buffer.alloc(734003) }]);
  await k.wait(2500);
  await write(say('Here is its guide.', 'Đây là hướng dẫn của máy.'));
  await k.wait(800);
  await k.shot(p, 'web');
  spawnSync('import', ['-display', ':97', '-window', id, path.join(process.env.OUT, `chat-host-${k.lang}.png`)], { env: x });
  await chat.click();
  await reply(say('It prints now.', 'In được rồi.'));
  await k.shot(p, 'unread', { of: p.locator('.stream-header-bar'), pad: 12 });
  helper.kill();
}, { live: true });
