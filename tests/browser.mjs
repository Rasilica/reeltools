// Optional offline browser check. The test runner needs Playwright, the package does not.
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { createRequire } from 'node:module'
import { test } from 'node:test'
const { chromium, firefox, webkit } = createRequire(import.meta.url)('playwright')
const asset = name => readFile(new URL('../target/browser/' + name, import.meta.url))
const files = new Map([
  ['/', ['text/html', '<!doctype html><title>Reeltools</title>']],
  ['/reeltools.mjs', ['text/javascript', await asset('reeltools.mjs')]],
  ['/reeltools.wasm', ['application/wasm', await asset('reeltools.wasm')]],
])

for (const [name, engine] of Object.entries({ chrome: chromium, firefox, webkit })) {
  test(name + ' imports the standalone pair and processes raw blocks without a server', async () => {
    const browser = await engine.launch(name === 'chrome' ? { channel: 'chrome', args: ['--mute-audio'] } : {})
    try {
      const page = await browser.newPage()
      const errors = []
      page.on('pageerror', e => errors.push(e.message))
      await page.route('**/*', async route => {
        const url = new URL(route.request().url())
        const file = url.origin === 'https://reeltools.test' && files.get(url.pathname)
        if (!file) return route.abort()
        return route.fulfill({ contentType: file[0], body: file[1] })
      })
      await page.goto('https://reeltools.test/')
      const result = await page.evaluate(async () => {
        const { loadReelTools } = await import('/reeltools.mjs')
        const tools = await loadReelTools()
        const scan = tools.audio(100, 2)
        const pair = new Float32Array(402)
        pair[199] = -0.5
        pair[400] = 0.25
        const gaps = scan.scan(pair)
        const normal = tools.audio(100, 2, { gain: scan.gain }).process(pair)
        const fx = tools.audio(48000, 2, { gate: true, duck: true })
        const speech = new Float32Array(8192).fill(0.1)
        const background = new Float32Array(8192).fill(0.2)
        const noise = new Float32Array(8192).fill(0.002)
        const mix = new Float32Array(8192)
        for (let i = 0; i < 2; i++) fx.process(speech, background, mix)
        const busy = mix.at(-1)
        for (let i = 0; i < 16; i++) fx.process(noise, background, mix)
        const frame = new ImageData(1920, 1080)
        frame.data.set([0,255,0,255, 0,0,255,160])
        const preview = new ImageData(1920, 1080)
        const apply = tools.filter(1920, 1080, 'green')
        apply(frame.data, preview.data)
        const pixels = ['blur', 'mosaic'].map(kind =>
          [...tools.filter(2, 1, kind, 2)(frame.data.subarray(0, 8))])
        return { gaps, normal: normal[199], peak: scan.peak, busy, quiet: mix.at(-1),
          keyed: [...preview.data.subarray(0, 8)], pixels }
      })
      assert.deepEqual(result.gaps, [[1.15, 1.85]])
      assert.equal(result.normal, Math.fround(-0.89))
      assert.equal(result.peak, 0.5)
      assert.ok(Math.abs(result.busy - 0.15) < 0.001 && Math.abs(result.quiet - 0.2) < 0.001)
      assert.deepEqual(result.keyed, [0,255,0,0, 0,0,255,160])
      for (const pixels of result.pixels) assert.deepEqual(pixels, [0,128,128,255, 0,128,128,160])
      assert.deepEqual(errors, [])
      console.log(name, browser.version())
    } finally {
      await browser.close()
    }
  })
}
