"""Banco con solución nota a nota y por posición: partituras reales con todas sus partes, acordes y voces, grabadas con
verovio. La posición de cada cabeza sale del SVG y su figura del MEI, así que cada error se ve en su sitio y no hace falta
casar sucesiones (los otros bancos de verovio sólo miran la primera parte y saltan los acordes).

Uso:
  pip install verovio cairosvg; ./bancos_libres.sh CARPETA; cd coretest && cargo build --release && cd ..
  python3 bench_pos.py CARPETA/{lieder|cuartetos|joplin|mozart|violin|gallego} N [carpeta_trabajo] [errores.json]
  gallego  300 melodías gallegas (muiñeiras, alboradas, jotas, pasodobles...) en MusicXML de github.com/hromerovelo/folkroot (BSD-2,
           fichero LICENSE), carpeta folkroot/data/origin/musicxml_gal_dataset; ./bancos_libres.sh la descarga. La carpeta
           musicxml_irl_dataset NO se usa (sale de TheSession), ni el corpus FGRC de la misma autora (su licencia sólo permite
           investigación científica).
  gralla   gralla y dulzaina, los .mxl de github.com/josepsanzcamp/gralla: sin licencia, sólo en local (ver bench_pdf.py).
  FUENTE=Bravura (o Leipzig) cambia los dibujos, ESCALA=25 el tamaño (38: 14 píxeles entre líneas)
  y FOTO=1 imita un escaneo: medio grado de giro, desenfoque, grano y luz desigual.
  FOTO=2 imita una foto hecha con el móvil: perspectiva, papel algo curvado, una sombra y más desenfoque.
  FOTO=3, una foto peor: torcida, con el papel más curvado y la mesa oscura alrededor. Usar una carpeta de trabajo por variante.
  FOTO=4 es FOTO=1 con poca luz: el papel queda en gris oscuro.
  DESDE=5 empieza por la 6.ª obra: otra muestra, para comprobar un cambio con partituras que no se miraron al hacerlo.
Mide sobre las notas que no son adorno: perdidas, sobrantes (una cabeza de adorno no cuenta), duración mal y
alteración impresa mal leída. Dos voces al unísono que comparten cabeza cuentan como una nota, con cualquiera de sus figuras.
"""
import collections, glob, json, multiprocessing, os, subprocess, sys
import xml.etree.ElementTree as ET
S = os.path.dirname(os.path.abspath(__file__))
BIN = S + '/coretest/target/release/coretest'
XID = '{http://www.w3.org/XML/1998/namespace}id'; HREF = '{http://www.w3.org/1999/xlink}href'
PAG = (1653, 2339)  # A4 a 200 ppp
ALT = {None: None, 's': '#', 'f': 'b', 'n': 'n'}  # las dobles no las distingue el detector
puntos = lambda d: 1.75 if d >= 2 else 1.5 if d == 1 else 1
local = lambda e: e.tag.split('}')[-1]

def figuras(mei):
    """id de cada nota o silencio -> (clase, duración en negras, adorno, alteración impresa)."""
    out = {}
    def baja(e, f, grupo, acorde):
        t = local(e)
        if t == 'tuplet': grupo = float(e.get('numbase', 2)) / float(e.get('num', 3))
        if t == 'chord': acorde = e
        if t in ('note', 'rest', 'mRest') and e.get('visible') != 'false':  # (los adornos escritos sólo para que suenen no se imprimen)
            de = lambda k: e.get(k) if e.get(k) is not None or acorde is None else acorde.get(k)
            d = de('dur')
            if t == 'mRest' or d is None or not d.isdigit(): out[e.get(XID)] = (t, None, False, None)
            else: out[e.get(XID)] = (t, 4 / int(d) * puntos(int(de('dots') or 0)) * grupo, de('grace') is not None or de('cue') == 'true',
                                    next((h.get('accid') for h in e if local(h) == 'accid' and h.get('accid')), e.get('accid')))
        for h in e: baja(h, f, grupo, acorde)
    baja(ET.fromstring(mei), None, 1.0, None)
    return out

def grabar(p, base):
    """PNG de la primera página y su solución [[clase, x, y, duración, adorno, alteración]]."""
    if os.path.exists(base + '.json'): return json.load(open(base + '.json'))
    import cairosvg, verovio
    verovio.enableLog(verovio.LOG_OFF)
    tk = verovio.toolkit(); z = 38 / float(os.environ.get('ESCALA', 38))
    tk.setOptions({'pageWidth': round(2100 * z), 'pageHeight': round(2970 * z), 'scale': 38, 'font': os.environ.get('FUENTE', 'Leipzig'), 'adjustPageHeight': False, 'breaks': 'auto', 'svgViewBox': True})
    if not tk.loadFile(p): return None
    svg = tk.renderToSVG(1); fig = figuras(tk.getMEI()); raiz = ET.fromstring(svg); g = []
    def baja(e, ox, oy, k, dueño):
        tr = e.get('transform', '')
        if tr.startswith('translate('):
            a, b = tr[10:tr.index(')')].replace(',', ' ').split(); ox += float(a); oy += float(b)
        vb = e.get('viewBox')
        if local(e) == 'svg' and vb: k = PAG[0] / float(vb.split()[2])
        c = (e.get('class') or '').split()
        if c and c[0] in ('note', 'rest', 'mRest') and e.get('id') in fig: dueño = e.get('id')
        if c and c[0] in ('accid', 'artic', 'dots', 'verse', 'flag', 'stem'): return
        if local(e) == 'use' and dueño:
            t, d, ad, al = fig[dueño]; x, y = float(e.get('x', 0)), float(e.get('y', 0))
            if tr.startswith('translate('): x, y = 0, 0
            g.append([t, (ox + x) * k, (oy + y) * k, d, ad, al]); dueño = None
        for h in e: baja(h, ox, oy, k, dueño)
    baja(raiz, 0.0, 0.0, 1.0, None)
    cairosvg.svg2png(bytestring=svg.encode(), write_to=base + '.png', output_width=PAG[0], output_height=PAG[1], background_color='white')
    if os.environ.get('FOTO'): (movil if os.environ['FOTO'] in '23' else foto)(base + '.png', g)
    json.dump(g, open(base + '.json', 'w'))
    return g

def foto(png, g):
    """Estropea la página como un escaneo corriente y gira igual las posiciones de la solución."""
    import math, random, numpy as np
    from PIL import Image, ImageFilter
    azar = random.Random(os.path.basename(png)); gr = azar.choice([-1, 1]) * azar.uniform(0.2, 0.6)
    im = Image.open(png).convert('L'); w, h = im.size
    im = im.rotate(gr, Image.BICUBIC, fillcolor=255).filter(ImageFilter.GaussianBlur(azar.uniform(0.6, 1.0)))
    ruido = np.random.default_rng(azar.randrange(1 << 30)).normal(0, 7, (h, w))
    luz = np.linspace(1.0, azar.uniform(0.82, 0.92), w)[None, :]
    if os.environ['FOTO'] == '4': luz = luz * 0.6
    a = (30 + np.asarray(im, np.float32) * (215 / 255)) * luz + ruido
    Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).save(png, quality=80)
    c, s = math.cos(math.radians(gr)), math.sin(math.radians(gr))
    for n in g:
        x, y = n[1] - w / 2, n[2] - h / 2
        n[1], n[2] = x * c + y * s + w / 2, -x * s + y * c + h / 2

def movil(png, g):
    """Deforma la página como una foto de móvil y mueve igual las posiciones de la solución."""
    import math, random, numpy as np
    from PIL import Image, ImageFilter
    from scipy.ndimage import map_coordinates
    azar = random.Random('m' + os.path.basename(png)); mala = os.environ['FOTO'] == '3'; k = 2.5 if mala else 1
    kx, ky = k * azar.uniform(-0.03, 0.03), k * azar.uniform(-0.02, 0.02)
    comba, onda, fase = k * azar.uniform(2, 9), azar.uniform(0.7, 1.4), azar.uniform(0, 2 * math.pi)
    im = Image.open(png).convert('L'); w, h = im.size
    giro, lejos = (azar.uniform(-0.035, 0.035), azar.uniform(0.03, 0.09)) if mala else (0, 0)
    def va(u, v):  # de la foto al original
        a, b = (u - w / 2) / w, (v - h / 2) / h
        return kx * a * b * w + (lejos * a - giro * b * h / w) * w, ky * a * b * h + (lejos * b + giro * a * w / h) * h + comba * np.sin(math.pi * onda * u / w + fase)
    v, u = np.mgrid[0:h, 0:w].astype(np.float32)
    dx, dy = va(u, v)
    a = map_coordinates(np.asarray(im, np.float32), [v + dy, u + dx], order=1, cval=60 if mala else 255)
    im = Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(azar.uniform(0.8, 1.2)))
    # la sombra de la mano o del móvil: una franja en diagonal, de borde suave
    borde = (u / w * math.cos(fase) + v / h * math.sin(fase) - azar.uniform(0.1, 0.6)) / 0.08
    luz = 1 - azar.uniform(0.2, 0.45) / (1 + np.exp(-np.clip(borde, -30, 30)))
    ruido = np.random.default_rng(azar.randrange(1 << 30)).normal(0, 6, (h, w))
    a = (35 + np.asarray(im, np.float32) * (200 / 255)) * luz + ruido
    Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).save(png)
    for n in g:
        x, y = n[1], n[2]
        for _ in range(12):
            ex, ey = va(x, y)
            x, y = n[1] - ex, n[2] - ey
        n[1], n[2] = float(x), float(y)

def dur(n):
    b = (2 if n['stem'] else 8 if n['beams'] else 4) if n['hollow'] else [1, 0.5, 0.25, 0.125, 0.0625][min(max(n['beams'], 0), 4)]
    return b * puntos(n['dots']) * {2: 3 / 2, 3: 2 / 3, 4: 3 / 4, 5: 4 / 5, 6: 4 / 6, 7: 4 / 7, 9: 8 / 9, 34: 4 / 3, 46: 3 / 2, 53: 3 / 5, 56: 6 / 5, 76: 6 / 7, 21: 1 / 2}.get(n['tuplet'], 1)

def medir(t):
    p, base = t
    try: g = grabar(p, base)
    except Exception as e: return p, None, [str(e)]
    if not g: return p, None, []
    a = json.loads(subprocess.run([BIN, base + '.png'], capture_output=True, text=True).stdout)
    if not a['staves']: return p, None, []
    sp = a['staves'][0]['sp']; c = collections.Counter(); err = []
    pend = {i: n for i, n in enumerate(a['notes'])}
    # unísonos: la misma cabeza para dos voces
    juntas = []
    for cl, x, y, d, ad, al in g:
        if cl != 'note' or not 0 < x < PAG[0] - 10 or y > PAG[1] - 15: continue  # (una orquesta que no cabe en la hoja)
        q = next((q for q in juntas if abs(q[0] - x) < 0.3 * sp and abs(q[1] - y) < 0.2 * sp and q[3] == ad), None)
        if q: q[2].append(d); q[4] = q[4] or al
        else: juntas.append([x, y, [d], ad, al])
    pares = []
    for j, (x, y, d, ad, al) in enumerate(juntas):
        x += (1.2 if max([v or 0 for v in d]) >= 8 else 0.6) * sp  # el origen del glifo es su borde izquierdo (los palos, en la cuadrada)
        for i, n in pend.items():
            dx, dy = abs(n['x'] - x), abs(n['y'] - y)
            if dx < 0.9 * sp and dy < 0.45 * sp: pares.append((dx + 2 * dy, j, i))
    casada = {}
    for _, j, i in sorted(pares):
        if j not in casada and i in pend: casada[j] = pend.pop(i)
    for j, (x, y, ds, ad, al) in enumerate(juntas):
        ds = [d for d in ds if d is not None]
        if ad or not ds: continue
        d = ds[0]
        c['notas'] += 1; n = casada.get(j)
        if n is None:
            c['perdidas'] += 1; err.append((base + '.png', 'perdida %g' % round(d, 3), x + 0.6 * sp, y)); continue
        if al in ALT and n['acc'] != ALT[al]: c['alt_mal'] += 1; err.append((base + '.png', 'alt %s>%s' % (al, n['acc']), n['x'], n['y']))
        if all(abs(dur(n) - q) > 1e-3 for q in ds) and d >= 0.08:
            c['dur_mal'] += 1; err.append((base + '.png', '%g>%g' % (round(d, 3), round(dur(n), 3)), n['x'], n['y']))
    for n in pend.values(): c['sobrantes'] += 1; err.append((base + '.png', 'sobra %g' % round(dur(n), 3), n['x'], n['y']))
    return p, c, err

if __name__ == '__main__':
    R = sys.argv[1]; N = int(sys.argv[2]); W = os.path.abspath(sys.argv[3] if len(sys.argv) > 3 else S + '/bench_pos'); os.makedirs(W, exist_ok=True)
    ps = sorted(f for e in ('krn', 'mxl', 'musicxml', 'xml') for f in glob.glob(R + '/**/*.' + e, recursive=True))
    ps = ps[int(os.environ.get('DESDE', 0))::max(1, len(ps) // N)][:N]; nom = os.path.basename(R.rstrip('/'))
    T = collections.Counter(); E = []
    with multiprocessing.Pool(int(os.environ.get('J', os.cpu_count() or 1))) as pool:
        for p, c, err in pool.imap(medir, [(p, '%s/%s_%s' % (W, nom, os.path.splitext(os.path.basename(p))[0])) for p in ps]):
            if c is None: T['fuera'] += 1; continue
            T.update(c); E += err
            print(os.path.basename(p)[:40].ljust(40), dict(c))
    if len(sys.argv) > 4: json.dump(E, open(sys.argv[4], 'w'))
    print('errores más frecuentes:', collections.Counter(e[1] for e in E).most_common(20))
    n = max(1, T['notas'])
    print('TOTAL', nom, dict(T), 'perdidas %.2f%% sobrantes %.2f%% duración mal %.2f%% alteración mal %.2f%%' % (100 * T['perdidas'] / n, 100 * T['sobrantes'] / n, 100 * T['dur_mal'] / n, 100 * T['alt_mal'] / n))
