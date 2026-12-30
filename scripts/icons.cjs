// node scripts/icons.cjs <folder of playwright-core>: draws icon.svg as the files the app needs. Needs Chrome and macOS.
const { execFileSync } = require("child_process"), fs = require("fs"), path = require("path"), os = require("os")
const { chromium } = require(process.argv[2])
const dir = path.join(__dirname, "../app/icons"), svg = fs.readFileSync(path.join(dir, "icon.svg"), "utf8")
;(async () => {
  const browser = await chromium.launch({ channel: "chrome" })
  const set = path.join(fs.mkdtempSync(path.join(os.tmpdir(), "icons-")), "icon.iconset")
  fs.mkdirSync(set)
  const draw = async (px, file) => {
    const page = await browser.newPage({ viewport: { width: px, height: px } })
    await page.setContent(`<style>body{margin:0}svg{display:block;width:${px}px;height:${px}px}</style>${svg}`)
    await page.screenshot({ path: file, omitBackground: true })
    await page.close()
  }
  for (const s of [16, 32, 128, 256, 512]) {
    await draw(s, path.join(set, `icon_${s}x${s}.png`))
    await draw(s * 2, path.join(set, `icon_${s}x${s}@2x.png`))
  }
  await browser.close()
  execFileSync("iconutil", ["-c", "icns", set, "-o", path.join(dir, "icon.icns")])
  fs.copyFileSync(path.join(set, "icon_512x512.png"), path.join(dir, "icon.png"))
  // an .ico may hold a PNG as it is: header, one entry, the picture
  const png = fs.readFileSync(path.join(set, "icon_256x256.png")), head = Buffer.alloc(22)
  head.writeUInt16LE(1, 2); head.writeUInt16LE(1, 4); head.writeUInt16LE(1, 10); head.writeUInt16LE(32, 12)
  head.writeUInt32LE(png.length, 14); head.writeUInt32LE(22, 18)
  fs.writeFileSync(path.join(dir, "icon.ico"), Buffer.concat([head, png]))
})()
