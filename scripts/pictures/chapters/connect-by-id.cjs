// Lunadesk's own pages (/remote, and where an account is allowed), from the
// built web page of lunaris-space (LUNADESK_WEB names its dist folder; the
// pictures are left as they are without it). Nothing is sent anywhere: what
// the page asks for is answered here.
const fs = require('fs'), path = require('path');
const dist = process.env.LUNADESK_WEB || path.join(__dirname, '../../../../lunaris-space/web/dist');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.wasm': 'application/wasm', '.webp': 'image/webp' };
if (!fs.existsSync(path.join(dist, 'index.html'))) {
  console.log('no web page of Lunadesk at', dist);
} else {
  require('../kit/web.cjs')(async (k) => {
    const page = await k.page({ width: 900, height: 760 });
    await page.context().addInitScript((l) => { for (const n of ['ld_lang', 'lang', 'lunadesk_lang']) localStorage.setItem(n, l); }, k.lang);
    await page.route('**/*', (route) => {
      const url = new URL(route.request().url());
      const json = (body, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(body) });
      if (url.pathname === '/api/me') return json({ user: { id: 'u1', email: 'alice@example.com', name: 'Alice', is_admin: false } });
      if (url.pathname.startsWith('/api/')) return json({ error: 'sample' }, 404);
      let file = path.join(dist, url.pathname);
      if (!file.startsWith(dist) || !path.extname(file) || !fs.existsSync(file)) file = path.join(dist, 'index.html');
      return route.fulfill({ contentType: types[path.extname(file)] || 'application/octet-stream', body: fs.readFileSync(file) });
    });
    await page.goto('https://app.lunadesk.net/remote');
    await page.locator('#qr-id').fill('730 158 492 616');
    await page.locator('#qr-password').fill('h3vw 8ntc p6ye');
    await page.locator('.qr-eye').first().click();
    await k.mark(page, [page.locator('#qr-id'), page.locator('#qr-password'), page.locator('.qr-go'), page.locator('.qr-adv')]);
    await k.shot(page, 'web', { of: page.locator('.qr-card'), pad: 20 });
    await page.goto('about:blank');
    await page.goto(`https://app.lunadesk.net/id/claim#482913067251.${'0123456789abcdef'.repeat(2)}`);
    await page.locator('.panel .btn-primary').waitFor();
    await k.shot(page, 'allow-account', { of: page.locator('.panel'), pad: 20 });
  }, { empty: true });
}
