// Rebuild original SVG as multi-size Windows resources. Only needed if the mark changes.
const fs = require('node:fs');
const path = require('node:path');
const { chromium } = require('playwright');
const ui = name => path.join(__dirname, '..', 'ui', name);

function bitmap(side, rgba) {
  const size = side * side * 4;
  const stride = Math.ceil(side / 32) * 4;
  const raw = Buffer.alloc(40 + size + stride * side);
  raw.writeUInt32LE(40);
  raw.writeInt32LE(side, 4);
  raw.writeInt32LE(side * 2, 8);
  raw.writeUInt16LE(1, 12);
  raw.writeUInt16LE(32, 14);
  raw.writeUInt32LE(size, 20);
  for (let y = 0; y < side; y++) for (let x = 0; x < side; x++) {
    const src = 4 * ((side - 1 - y) * side + x);
    const dst = 40 + 4 * (y * side + x);
    raw[dst] = rgba[src + 2];
    raw[dst+1] = rgba[src + 1];
    raw[dst+2] = rgba[src];
    raw[dst+3] = rgba[src + 3];
    if (!rgba[src + 3]) raw[40 + size + stride * y + (x >> 3)] |= (128 >> (x % 8));
  }
  return raw;
}
async function build() {
  const svg = fs.readFileSync(ui('focus.svg'), 'utf8');
  const sizes = [16,20,24,28,32,36,40,48,56,64,72,80,96,128,256];
  const browser = await chromium.launch({channel: process.env.FOCUS_BROWSER || 'chrome', headless: true});
  const header = Buffer.alloc(6 + sizes.length * 16);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(sizes.length, 4);
  const images = [];
  let offset = header.length;
  try {
    const page = await browser.newPage();
    for (const [i, side] of [...sizes,1024].entries()) {
      const img = await page.evaluate(async ({svg,side})=>{
        const size = side * (side <= 32 ? 8 : side >= 1024 ? 2 : 4);
        const art = new DOMParser().parseFromString(svg,'image/svg+xml');
        const root = art.documentElement;
        root.setAttribute('width',size);
        root.setAttribute('height',size);
        // Preserve a full pixel of blue between folded paper and the short
        // crossbar. Broaden the stem to three physical pixels at 16 px.
        if (side <= 24) {
          art.getElementById('monogram').removeAttribute('transform');
          art.getElementById('stem').setAttribute('d',
            'M32 104V54L56 42V80C56 95 47 104 32 104Z');
          art.getElementById('page').setAttribute('d',
            'M32 80V56Q32 28 60 28H104Q104 51 80 51H64Q32 51 32 80Z');
          art.getElementById('leaf').setAttribute('d',
            'M64 82Q64 60 86 60H96Q96 82 74 82Z');
        }
        const im = new Image();
        im.src = 'data:image/svg+xml;charset=utf-8,'+
          encodeURIComponent(new XMLSerializer().serializeToString(root));
        await im.decode();
        const canvas = n=>{const c=document.createElement('canvas'); c.width=c.height=n; return c};
        const source = canvas(size), target = canvas(side);
        source.getContext('2d').drawImage(im,0,0,size,size);
        const ctx = target.getContext('2d');
        ctx.imageSmoothingQuality = 'high';
        ctx.drawImage(source,0,0,side,side);
        return side >= 128 ? target.toDataURL().split(',')[1] : [...ctx.getImageData(0,0,side,side).data];
      },{svg,side});
      const bytes = side >= 128 ? Buffer.from(img,'base64') : bitmap(side,img);
      if (side===1024) {
        fs.writeFileSync(ui('../docs/Focus-Icon.png'),bytes);
        continue;
      }
      if (side===256) fs.writeFileSync(ui('focus.png'),bytes);
      const entry = 6 + i * 16;
      header[entry] = header[entry+1] = side % 256;
      header.writeUInt16LE(1,entry+4);
      header.writeUInt16LE(32,entry+6);
      header.writeUInt32LE(bytes.length,entry+8);
      header.writeUInt32LE(offset,entry+12);
      offset += bytes.length;
      images.push(bytes);
    }
  } finally { await browser.close(); }
  fs.writeFileSync(ui('focus.ico'),Buffer.concat([header,...images]));
}
build().catch(e=>{console.error(e); process.exitCode=1;});

