// Golden fixtures for rs-proto, produced by the ENGINE's own code (the oracle):
//  - isaac.json: first 1024 outputs of engine Isaac for fixed seeds
//  - rsa.json:   modulus/exponent from public.pem + one plaintext/ciphertext vector (textbook RSA, deterministic),
//                verified here by decrypting with the engine's Packet.rsadec + private.pem
// Run: scripts/gen-fixtures.sh
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const eng = path.join(root, 'server/engine');
const out = path.join(root, 'bots/crates/rs-proto/tests/fixtures');

const Isaac = (await import(path.join(eng, 'src/io/Isaac.ts'))).default;
const Packet = (await import(path.join(eng, 'src/io/Packet.ts'))).default;
const forge = (await import(path.join(eng, 'node_modules/node-forge/lib/index.js'))).default;

// ---- ISAAC
const seeds = [[0, 0, 0, 0], [1, 2, 3, 4], [-123456789, 987654321, 0x7fffffff, -1], [11, 22, 33 + 50, 44]];
const isaac = seeds.map(seed => {
    const r = new Isaac([...seed]);
    const outs: number[] = [];
    for (let i = 0; i < 1024; i++) outs.push(r.nextInt() | 0);
    return { seed, outputs: outs };
});
fs.writeFileSync(path.join(out, 'isaac.json'), JSON.stringify(isaac));

// ---- RSA (same math as the webclient: m^e mod n, magnitude bytes with a leading 0 if the top bit is set)
// NOTE: data/config/public.pem stores n and e SWAPPED (openssl reads a 256-bit "modulus"). The authoritative pair is the
// one the server decrypts with (private.pem: 512-bit n, 256-bit e), which is also what the webclient bundle bakes in.
const priv = forge.pki.privateKeyFromPem(fs.readFileSync(path.join(eng, 'data/config/private.pem'), 'ascii'));
const n = BigInt('0x' + priv.n.toString(16)), e = BigInt('0x' + priv.e.toString(16));
const modpow = (b: bigint, x: bigint, m: bigint) => { let r = 1n; b %= m; while (x > 0n) { if (x & 1n) r = r * b % m; b = b * b % m; x >>= 1n; } return r; };
const toBytes = (v: bigint) => { const a: number[] = []; while (v > 0n) { a.unshift(Number(v & 0xffn)); v >>= 8n; } if (a[0] & 0x80) a.unshift(0); return a; };

// a realistic login block: 10, 4 seeds, uid, "bot1\n", "pass\n"
const plain = new Packet(new Uint8Array(64));
plain.p1(10); plain.p4(0x01020304); plain.p4(0x7eadbeef); plain.p4(0x0badf00d); plain.p4(0x00c0ffee); plain.p4(1337);
plain.pjstr('bot1'); plain.pjstr('pass');
const plainBytes = Array.from(plain.data.subarray(0, plain.pos));
const m = BigInt('0x' + Buffer.from(plainBytes).toString('hex'));
const cipher = toBytes(modpow(m, e, n));

// oracle check: the engine's rsadec must recover the plaintext
const buf = new Packet(new Uint8Array(256));
buf.p1(cipher.length); buf.pdata(Uint8Array.from(cipher), 0, cipher.length); buf.pos = 0;
buf.rsadec(priv);
const got = Array.from(buf.data.subarray(0, plainBytes.length));
if (JSON.stringify(got) !== JSON.stringify(plainBytes)) throw new Error('engine rsadec did not recover plaintext');

// the bot's runtime key file (same values)
fs.mkdirSync(path.join(root, 'bots/keys'), { recursive: true });
fs.writeFileSync(path.join(root, 'bots/keys/login-rsa.json'), JSON.stringify({ n_hex: n.toString(16), e_hex: e.toString(16), source: 'server/engine/data/config/private.pem' }, null, 1) + '\n');
fs.writeFileSync(path.join(out, 'rsa.json'), JSON.stringify({ n_hex: n.toString(16), e_hex: e.toString(16), plain: plainBytes, cipher }));
console.log(`wrote isaac.json (${isaac.length} seeds x 1024) and rsa.json (cipher ${cipher.length} B, verified by engine rsadec)`);
