// Renders scripts/thumb.html to public/thumb.png (1200×630) with headless Chrome.
// playwright-core is not a dependency of the site: point PLAYWRIGHT_CORE at an
// installed copy, or run it where `playwright-core` resolves. CHROME names a
// browser to use instead of the one that copy downloads.
import { fileURLToPath } from 'node:url'

const core = await import(process.env.PLAYWRIGHT_CORE || 'playwright-core')
const { chromium } = core.default ?? core
const browser = await chromium.launch({ headless: true, ...(process.env.CHROME && { executablePath: process.env.CHROME }) })
const page = await browser.newPage({ viewport: { width: 1200, height: 630 }, deviceScaleFactor: 1, colorScheme: 'dark' })
await page.goto(new URL('thumb.html', import.meta.url).href)
await page.waitForLoadState('networkidle')
await page.evaluate(() => document.fonts.ready)
await page.screenshot({ path: fileURLToPath(new URL('../public/thumb.png', import.meta.url)) })
await browser.close()
