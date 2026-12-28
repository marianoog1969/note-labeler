// Graba partituras con las dos bibliotecas que usan casi todas las webs de música, abcjs (ABC) y OpenSheetMusicDisplay (MusicXML,
// con VexFlow), y saca de la propia página dónde queda cada cabeza. Lo llama bench_web.py.
// node bench_web.js LISTA.json      LISTA: [[entrada, base de salida, colores | null], ...]
const { chromium } = require('playwright'); const fs = require('fs'); const path = require('path');
const W = 1653, H = 2339, MOD = process.env.MODULOS || path.join(process.cwd(), 'node_modules');
const abc = ({ txt, W }) => {
  document.body.innerHTML = '<div id=o style="width:' + W + 'px"></div>';
  const v = ABCJS.renderAbc('o', txt, { staffwidth: (W - 160) / 1.8, scale: 1.8, paddingleft: 40, paddingright: 40, add_classes: true, wrap: { minSpacing: 1.2, maxSpacing: 2.7, preferredMeasuresPerLine: 5 } })[0];
  const signo = { sharp: 's', flat: 'f', natural: 'n', dblsharp: 'x', dblflat: 'ff' }, out = [], vistas = new Set();
  const caja = (p) => { const r = p.getBoundingClientRect(); return [r.left + scrollX, (r.top + r.bottom) / 2 + scrollY]; };
  for (const voz of v.makeVoicesArray()) for (const { elem: e } of voz) {
    if (!e || e.type !== 'note' || !e.abcelem || !e.abcelem.pitches) continue;
    for (const h of e.heads) {
      const p = h.graphelem; if (!p || vistas.has(p)) continue; vistas.add(p);
      const q = e.abcelem.pitches.find((q) => q.verticalPos === h.pitch) || {};
      out.push(['note', ...caja(p), e.duration * 4, false, signo[q.accidental] || null]);
    }
  }
  return out;
};
const osmd = async ({ txt, W, colores }) => {
  document.body.innerHTML = '<div id=o style="width:' + W + 'px;padding-top:40px"></div>';
  const o = new opensheetmusicdisplay.OpenSheetMusicDisplay('o', { autoResize: false, backend: 'svg', drawingParameters: 'default', coloringEnabled: true });
  await o.load(txt); o.zoom = 1.4; o.render();
  const out = [];
  for (const p of document.querySelectorAll('.vf-stavenote path')) {
    const c = (p.getAttribute('fill') || '').toUpperCase(); if (!/^#1[0-9A-F]{5}$/.test(c)) continue;
    const g = colores[parseInt(c.slice(1), 16) - 0x100000]; if (!g) continue;
    // (sin puntillos ni calderones, que llevan el mismo color)
    const r = p.getBoundingClientRect(); if (r.width < 9 || r.width > 28 || r.height > 24 || r.height < 7) continue;
    out.push(['note', r.left + scrollX, (r.top + r.bottom) / 2 + scrollY, g[0], g[1], '?']); // (la alteración impresa no la da)
  }
  for (const p of document.querySelectorAll('svg *')) for (const a of ['fill', 'stroke']) if (/^#1[0-9A-Fa-f]{5}$/.test(p.getAttribute(a) || '')) p.setAttribute(a, '#000000');
  return out;
};
(async () => {
  const lista = JSON.parse(fs.readFileSync(process.argv[2])); const b = await chromium.launch();
  const page = await b.newPage({ viewport: { width: W, height: H } }); await page.setContent('<body style="margin:0;background:white"></body>');
  await page.addScriptTag({ path: MOD + (lista[0][2] ? '/opensheetmusicdisplay/build/opensheetmusicdisplay.min.js' : '/abcjs/dist/abcjs-basic-min.js') });
  for (const [ent, base, colores] of lista) {
    let g = [];
    try {
      g = await page.evaluate(colores ? osmd : abc, { txt: fs.readFileSync(ent, 'utf8'), W, colores });
      if (g.length) await page.screenshot({ path: base + '.png', clip: { x: 0, y: 0, width: W, height: Math.min(4000, Math.ceil(await page.evaluate(() => document.querySelector('svg').getBoundingClientRect().bottom + scrollY)) + 40) }, fullPage: true });
    } catch (e) { console.error(ent, String(e).split('\n')[0]); g = []; }
    fs.writeFileSync(base + '.json', JSON.stringify(g));
  }
  await b.close();
})();
