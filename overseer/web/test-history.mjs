// node overseer/web/test-history.mjs: the history downsampling (history.mjs fold) keeps means, sums levels, stays bounded
import assert from 'node:assert/strict';
process.env.MEDIA_DIR = '/nonexistent-history-test';
const { __test } = await import('./history.mjs');
const H = 3600_000, now = Date.now();
const p5 = [], p60 = [];
// 3 days of 5-minute points: house x online 10 or 20 alternating, 1 level each, paid rising
for (let t = now - 72 * H; t < now; t += 5 * 60_000) {
    const i = p5.length;
    p5.push({ t, n: 1, wp: 100, tick: 100, h: { x: { on: i % 2 ? 20 : 10, xph: 1000, lv: 1, tot: 50 } }, w: { a: i / 10 }, sg: { x: { Mining: 5 } } });
}
const before = p5.length;
__test.fold(p5, p60, 48 * H, H);
assert.ok(p5.every(p => p.t >= now - 48 * H), 'only 48 h stay fine-grained');
assert.ok(p60.length >= 23 && p60.length <= 25, `about 24 hourly means (${p60.length})`);
const full = p60.find(q => q.n === 12);
assert.ok(full, 'a full hour holds 12 points');
assert.equal(full.h.x.on, 15, 'online is the mean');
assert.equal(full.h.x.lv, 12, 'levels gained are summed');
assert.equal(full.sg.x.Mining, 60, 'xp gained by skill is summed');
assert.equal(p60.reduce((a, q) => a + q.n, 0) + p5.length, before, 'no point lost or doubled');
console.log(`ok: ${before} points -> ${p5.length} fine + ${p60.length} hourly`);
process.exit(0);
