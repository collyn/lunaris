// Pictures of the web page: a server of its own in a temporary folder,
// sample computers that only say hello, and a browser. Use:
//   require('../kit/web.cjs')(async (k) => { const p = await k.signIn(); await k.shot(p, 'computers'); })
// Options (second argument):
//   live: true | 'design' | 'server'   a real agent, "Office PC", shares a hidden
//         screen with the sample desktop: for pictures of a session
//   answer(computer, message, send)    plays a sample computer's part
//   setup: true    no administrator yet (the first page)
//   empty: true    no sample computers
//   env: {}        more settings of the server
// What the server has no way to have here (updates, Lunadesk, ...) can be
// given with Playwright's page.route().
// Only through make.sh: the box it makes keeps all of this off the real
// computer (its Lunaris, its screen, its network).
const { chromium } = require('playwright');
const { spawn, execFileSync } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path');
if (!process.env.LUNARIS_PICTURES_BOX) throw new Error('run it through scripts/pictures/make.sh');
const program = process.env.SERVER, out = process.env.OUT, lang = process.env.PICTURE_LANG || 'en';
const port = 18090, token = 'sample-token-pictures', password = 'sample-Pass-4821';
const url = `http://127.0.0.1:${port}`;
const computers = [
  { id: 'office', name: 'Office PC', os: 'windows', ip: '192.168.1.20' },
  { id: 'studio', name: 'Studio Mac', os: 'macos', ip: '192.168.1.31' },
  { id: 'web', name: 'Web server', os: 'linux', ip: '10.0.0.3' },
  { id: 'living', name: 'Living room', os: 'windows', ip: '192.168.1.44', off: true },
  { id: 'laptop', name: 'Laptop', os: 'linux', ip: '192.168.1.52' },
  { id: 'reception', name: 'Reception', os: 'windows', ip: '192.168.1.60' },
];
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

module.exports = async function pictures(take, options = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pictures-'));
  const version = execFileSync(program, ['--version']).toString().match(/\d+\.\d+\.\d+/)[0];
  const programs = [], sockets = {};
  const run = (what, args, env, log) => {
    const to = fs.openSync(path.join(dir, `${log}.log`), 'a');
    const p = spawn(what, args, { cwd: dir, stdio: ['ignore', to, to], env: { PATH: process.env.PATH, HOME: dir, ...env } });
    programs.push(p);
    return p;
  };
  let browser;
  try {
    run(program, ['run'], { SERVER_PORT: port, LUNARIS_HTTPS_PORT: 0, LUNARIS_DATA_DIR: dir, LUNARIS_TOKEN: token,
      ...(options.setup ? {} : { LUNARIS_ADMIN_PASSWORD: password }), LUNARIS_GATEWAY: 'off', ...options.env }, 'server');
    for (let i = 0; i < 50; i++) { try { await fetch(url); break; } catch { await wait(200); } }

    const join = async (c, answer) => {
      const ws = new WebSocket(`${url.replace('http', 'ws')}/ws/agent?id=${c.id}&name=${encodeURIComponent(c.name)}&codec_support=1&multi_viewer=true&chat=true&token=${token}`);
      await new Promise((ok, no) => { ws.onopen = ok; ws.onerror = no; });
      const send = (event, data) => ws.send(JSON.stringify({ event, data }));
      ws.onmessage = (m) => { if (answer) answer(JSON.parse(m.data), send); };
      send('Sources', { sources: c.sources || [], connectors: c.connectors || [], manageable: true, addresses: [c.ip],
        build: { version, os: c.os, install: 'manual', remote_restart: true, remote_update: true, guests: true, ...c.build } });
      sockets[c.id] = ws;
      if (c.off) setTimeout(() => ws.close(), 500);
      return ws;
    };

    if (options.live) {
      const x = { DISPLAY: ':97', XDG_SESSION_TYPE: 'x11', LUNARIS_CAPTURE: 'x11', LIBGL_ALWAYS_SOFTWARE: '1', XDG_RUNTIME_DIR: path.join(dir, 'run'),
        __EGL_VENDOR_LIBRARY_FILENAMES: '/usr/share/glvnd/egl_vendor.d/50_mesa.json' };
      fs.mkdirSync(x.XDG_RUNTIME_DIR, { mode: 0o700 });
      fs.mkdirSync('/tmp/.X11-unix', { recursive: true });
      fs.chmodSync('/tmp/.X11-unix', 0o1777);
      run('Xvfb', [':97', '-ac', '-screen', '0', '1600x900x24', '-nolisten', 'tcp'], {}, 'xvfb');
      await wait(1000);
      run(process.env.CHROME, ['--no-sandbox', '--no-first-run', '--no-default-browser-check', '--kiosk', '--window-size=1600,900', '--window-position=0,0',
        `--user-data-dir=${dir}/desktop`, `file://${__dirname}/desktop.html#${options.live === true ? 'work' : options.live}`], x, 'desktop');
      const config = path.join(dir, 'agent_config.json');
      fs.writeFileSync(config, JSON.stringify({ server_url: url.replace('http', 'ws'), server_token: token, host_name: 'Office PC' }));
      run(process.env.AGENT, ['--config', config, '--name', 'Office PC', '--cli'], x, 'agent');
      await wait(5000);
    }
    if (!options.empty) {
      for (const c of computers) if (!(options.live && c.id === 'office')) await join(c, options.answer && ((m, send) => options.answer(c, m, send)));
    }
    browser = await chromium.launch({ executablePath: process.env.CHROME || undefined, args: ['--no-sandbox', '--autoplay-policy=no-user-gesture-required'] });

    const kit = {
      url, lang, password, computers, sockets, browser, wait, join, dir,
      log: (name) => fs.readFileSync(path.join(dir, `${name}.log`), 'utf8'),
      // A page that is not signed in; { phone: true } for a phone's.
      page: async (o = {}) => {
        const context = await browser.newContext(o.phone
          ? { viewport: { width: o.width || 390, height: o.height || 780 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true, colorScheme: 'dark' }
          : { viewport: { width: o.width || 1280, height: o.height || 720 }, colorScheme: 'dark' });
        await context.addInitScript((l) => { try { localStorage.setItem('lunaris_lang', l); } catch { /* no storage */ } }, lang);
        return context.newPage();
      },
      // The computers, signed in as the administrator (or { user, password }).
      signIn: async (o = {}) => {
        const page = await kit.page(o);
        await page.goto(url);
        await page.locator('input[type=password]').waitFor();
        await page.locator('input').first().fill(o.user || 'admin');
        await page.locator('input[type=password]').fill(o.password || password);
        await page.keyboard.press('Enter');
        await page.getByText('Office PC').first().waitFor();
        await wait(1500);
        if (!o.banner) for (const b of await page.locator('.update-banner-close').all()) await b.click().catch(() => {});
        await wait(500);
        return page;
      },
      // Numbered marks on parts of the page: mark(page, [locator, ...]); [] takes them away.
      mark: async (page, parts) => {
        const boxes = [];
        for (const p of parts) boxes.push(await p.boundingBox());
        await page.evaluate((all) => {
          document.querySelectorAll('.picture-mark').forEach((e) => e.remove());
          all.forEach((b, i) => {
            if (!b) return;
            const e = document.createElement('div');
            e.className = 'picture-mark';
            e.textContent = String(i + 1);
            e.style.cssText = `position:fixed;z-index:2147483647;left:${Math.max(2, b.x - 11)}px;top:${Math.max(2, b.y - 11)}px;width:22px;height:22px;border-radius:50%;background:#f59e0b;color:#111;font:700 13px/22px sans-serif;text-align:center;box-shadow:0 0 0 2px #111;pointer-events:none`;
            document.body.append(e);
          });
        }, boxes);
      },
      // Saves <chapter>-<name>-<lang>; { of: locator, pad } for a part only.
      shot: async (page, name, o = {}) => {
        await wait(o.wait ?? 400);
        // The box's own addresses read as a sample server and computer.
        await page.evaluate(() => {
          const texts = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
          while (texts.nextNode()) {
            const n = texts.currentNode, to = n.data.replace(/http:\/\/(127\.0\.0\.1|10\.9\.0\.1):18090/g, 'https://desk.example').replace(/\b10\.9\.0\.1\b/g, '192.168.1.20');
            if (to !== n.data) n.data = to;
          }
        });
        let clip = o.clip;
        if (o.of) {
          const b = await o.of.boundingBox(), pad = o.pad ?? 16, v = page.viewportSize();
          const x = Math.max(0, b.x - pad), y = Math.max(0, b.y - pad);
          clip = { x, y, width: Math.min(v.width - x, b.width + 2 * pad), height: Math.min(v.height - y, b.height + 2 * pad) };
        }
        await page.screenshot({ path: `${out}/${process.env.CHAPTER}-${name}-${lang}.png`, clip });
        console.log('picture', name, lang);
      },
    };
    await take(kit);
  } catch (e) {
    console.error(e);
    for (const l of fs.readdirSync(dir).filter((f) => f.endsWith('.log'))) {
      console.error(`--- ${l}\n${fs.readFileSync(path.join(dir, l), 'utf8').split('\n').slice(-12).join('\n')}`);
    }
    process.exitCode = 1;
  } finally {
    if (browser) await browser.close();
    for (const p of programs.reverse()) p.kill();
    await wait(500);
    process.exit(process.exitCode || 0);
  }
};
