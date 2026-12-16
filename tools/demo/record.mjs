// The page side of tools/demo/make_demo.py: node record.mjs <url> <outdir> <wait_s> <len_s>
// Opens <url> in the headless Chromium make_demo.py started (DevTools on
// port 9222), presses play, waits <wait_s>, then records <len_s> seconds of
// screencast frames (JPEG) with their timestamps (times.json).
import fs from 'node:fs';
const [url, out, waitS, lenS] = process.argv.slice(2);
fs.mkdirSync(out, { recursive: true });
const t = await (await fetch('http://127.0.0.1:9222/json/new?about:blank', { method: 'PUT' })).json();
const ws = new WebSocket(t.webSocketDebuggerUrl);
await new Promise(r => ws.onopen = r);
let id = 0; const pending = new Map(); const handlers = {};
ws.onmessage = e => {
  const m = JSON.parse(e.data);
  if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
  else if (m.method && handlers[m.method]) handlers[m.method](m.params);
};
const send = (method, params = {}) => new Promise(r => { const i = ++id; pending.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
const sleep = ms => new Promise(r => setTimeout(r, ms));
await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 720, deviceScaleFactor: 1, mobile: false });
await send('Page.enable'); await send('Runtime.enable');
await send('Page.navigate', { url });
await sleep(4000);
const click = async (x, y) => {
  for (const type of ['mousePressed', 'mouseReleased'])
    await send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });
};
// The play button: find it by its label.
const r = await send('Runtime.evaluate', { returnByValue: true, expression:
  `(() => { const b = [...document.querySelectorAll('button')].find(b => /play/i.test(b.getAttribute('aria-label')||b.title||'')); const r = b.getBoundingClientRect(); return [r.x + r.width/2, r.y + r.height/2]; })()` });
const [px, py] = r.result.result.value;
await click(px, py);
const t0 = Date.now();
await sleep(waitS * 1000);
const times = [];
handlers['Page.screencastFrame'] = p => {
  const n = times.length;
  fs.writeFileSync(`${out}/f${String(n).padStart(5, '0')}.jpg`, Buffer.from(p.data, 'base64'));
  times.push(p.metadata.timestamp);
  send('Page.screencastFrameAck', { sessionId: p.sessionId });
};
const start = Date.now();
await send('Page.startScreencast', { format: 'jpeg', quality: 92, maxWidth: 1280, maxHeight: 720 });
await sleep(lenS * 1000);
await send('Page.stopScreencast');
const status = await send('Runtime.evaluate', { returnByValue: true, expression: 'document.body.innerText' });
fs.writeFileSync(`${out}/times.json`, JSON.stringify({ offset: (start - t0) / 1000, times }));
fs.writeFileSync(`${out}/text.txt`, status.result.result.value);
console.log(out, times.length, 'frames, offset', (start - t0) / 1000);
ws.close();
// Close this player before the next capture so muted tabs stop rendering audio.
await fetch('http://127.0.0.1:9222/json/close/' + t.id);
