// The sample screens (desktop.html) as PNG files: screens.cjs <out dir>
const { chromium } = require('playwright');
(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROME || undefined });
  const page = await browser.newPage({ viewport: { width: 1600, height: 900 } });
  for (const kind of ['work', 'design', 'server']) {
    await page.goto('about:blank');
    await page.goto(`file://${__dirname}/desktop.html#${kind}`);
    await page.screenshot({ path: `${process.argv[2]}/screen-${kind}.png` });
  }
  await browser.close();
})();
