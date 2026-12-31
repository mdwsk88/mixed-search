// node scripts/icons.cjs <folder of playwright-core>: draws icon.svg as the files the app needs, and the picture
// behind the window of the disk image. Needs Chrome and macOS.
const { execFileSync } = require("child_process"), fs = require("fs"), path = require("path"), os = require("os")
const { chromium } = require(process.argv[2])
const dir = path.join(__dirname, "../app/icons"), dmg = path.join(__dirname, "../app/dmg")
const icon = fs.readFileSync(path.join(dir, "icon.svg"), "utf8"), back = fs.readFileSync(path.join(dmg, "window.svg"), "utf8")
;(async () => {
  const browser = await chromium.launch({ channel: "chrome" })
  const work = fs.mkdtempSync(path.join(os.tmpdir(), "icons-")), set = path.join(work, "icon.iconset")
  fs.mkdirSync(set)
  const draw = async (width, file, svg = icon, height = width) => {
    const page = await browser.newPage({ viewport: { width, height } })
    await page.setContent(`<style>body{margin:0}svg{display:block;width:${width}px;height:${height}px}</style>${svg}`)
    await page.screenshot({ path: file, omitBackground: true })
    await page.close()
  }
  for (const s of [16, 32, 128, 256, 512]) {
    await draw(s, path.join(set, `icon_${s}x${s}.png`))
    await draw(s * 2, path.join(set, `icon_${s}x${s}@2x.png`))
  }
  const [one, two] = ["1x.png", "2x.png"].map((name) => path.join(work, name))
  await draw(1000, one, back, 700)
  await draw(2000, two, back, 1400)
  await browser.close()
  // both sizes in one file: Finder takes the one that suits the screen
  execFileSync("sips", ["-E", "/System/Library/ColorSync/Profiles/sRGB Profile.icc", one, two])
  execFileSync("tiffutil", ["-cathidpicheck", one, two, "-out", path.join(work, "plain.tiff")])
  execFileSync("tiffutil", ["-lzw", path.join(work, "plain.tiff"), "-out", path.join(dmg, "window.tiff")])
  execFileSync("iconutil", ["-c", "icns", set, "-o", path.join(dir, "icon.icns")])
  fs.copyFileSync(path.join(set, "icon_512x512.png"), path.join(dir, "icon.png"))
  // an .ico may hold a PNG as it is: header, one entry, the picture
  const png = fs.readFileSync(path.join(set, "icon_256x256.png")), head = Buffer.alloc(22)
  head.writeUInt16LE(1, 2); head.writeUInt16LE(1, 4); head.writeUInt16LE(1, 10); head.writeUInt16LE(32, 12)
  head.writeUInt32LE(png.length, 14); head.writeUInt32LE(22, 18)
  fs.writeFileSync(path.join(dir, "icon.ico"), Buffer.concat([head, png]))
})()
