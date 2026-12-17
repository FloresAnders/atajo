import { deflateSync } from "node:zlib";
import { writeFileSync } from "node:fs";

const SIZE = 1024;
const SAMPLES = 3;

const crcTable = new Uint32Array(256).map((_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});

function crc32(buffer) {
  let c = 0xffffffff;
  for (const byte of buffer) c = crcTable[(c ^ byte) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}

const bolt = [
  [0.63, 0.12],
  [0.29, 0.56],
  [0.48, 0.56],
  [0.39, 0.88],
  [0.73, 0.43],
  [0.54, 0.43],
];

function insideBolt(x, y) {
  let inside = false;
  for (let i = 0, j = bolt.length - 1; i < bolt.length; j = i++) {
    const [xi, yi] = bolt[i];
    const [xj, yj] = bolt[j];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}

function roundedRect(x, y, inset, radius) {
  const dx = Math.max(inset + radius - x, 0, x - (1 - inset - radius));
  const dy = Math.max(inset + radius - y, 0, y - (1 - inset - radius));
  return dx * dx + dy * dy <= radius * radius;
}

function sampleColor(x, y) {
  if (!roundedRect(x, y, 0.035, 0.21)) return [0, 0, 0, 0];
  if (insideBolt(x, y)) return [255, 248, 240, 255];
  const t = Math.min(1, Math.max(0, (x * 0.45 + y * 0.55 - 0.05) / 0.9));
  const r = 255;
  const g = Math.round(142 - 62 * t);
  const b = Math.round(84 - 44 * t);
  const shade = 1 - 0.1 * Math.max(0, y - 0.6);
  return [Math.round(r * shade), Math.round(g * shade), Math.round(b * shade), 255];
}

const raw = Buffer.alloc((SIZE * 4 + 1) * SIZE);
for (let py = 0; py < SIZE; py++) {
  raw[py * (SIZE * 4 + 1)] = 0;
  for (let px = 0; px < SIZE; px++) {
    let r = 0, g = 0, b = 0, a = 0;
    for (let sy = 0; sy < SAMPLES; sy++) {
      for (let sx = 0; sx < SAMPLES; sx++) {
        const [cr, cg, cb, ca] = sampleColor(
          (px + (sx + 0.5) / SAMPLES) / SIZE,
          (py + (sy + 0.5) / SAMPLES) / SIZE,
        );
        r += cr * ca;
        g += cg * ca;
        b += cb * ca;
        a += ca;
      }
    }
    const offset = py * (SIZE * 4 + 1) + 1 + px * 4;
    const alpha = a / (SAMPLES * SAMPLES);
    raw[offset] = alpha ? Math.round(r / a) : 0;
    raw[offset + 1] = alpha ? Math.round(g / a) : 0;
    raw[offset + 2] = alpha ? Math.round(b / a) : 0;
    raw[offset + 3] = Math.round(alpha);
  }
}

const header = Buffer.alloc(13);
header.writeUInt32BE(SIZE, 0);
header.writeUInt32BE(SIZE, 4);
header[8] = 8;
header[9] = 6;
const png = Buffer.concat([
  Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
  chunk("IHDR", header),
  chunk("IDAT", deflateSync(raw, { level: 9 })),
  chunk("IEND", Buffer.alloc(0)),
]);
writeFileSync(process.argv[2] ?? "icon-source.png", png);
