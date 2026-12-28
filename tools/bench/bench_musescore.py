"""Las mismas partituras que bench_pos.py, pero grabadas con MuseScore, el programa del que salen casi todos los PDF que
circulan: otro reparto de barras, plicas y ligaduras, y otros dibujos. La solución es exacta: cada cabeza lleva en el MusicXML
un color distinto, MuseScore lo copia a su SVG y así se sabe dónde ha puesto cada nota; luego se pinta todo de negro.

Uso:
  apt install musescore3; pip install cairosvg; cd coretest && cargo build --release && cd ..
  python3 bench_musescore.py CARPETA N [carpeta_trabajo] [errores.json]      (CARPETA con MusicXML, como en bench_pos.py)
  FUENTE=Emmentaler (de serie), Bravura, Gonville o MuseJazz (la de aspecto manuscrito de las partituras de jazz)
  ESCALA=1.75 milímetros entre líneas; FOTO=1, 2 o 3 y DESDE, como en bench_pos.py. Una carpeta de trabajo por variante.
"""
import collections, glob, json, multiprocessing, os, re, subprocess, sys, tempfile, zipfile
import xml.etree.ElementTree as ET
import bench_pos as B
TIPO = {'breve': 8, 'whole': 4, 'half': 2, 'quarter': 1, 'eighth': .5, '16th': .25, '32nd': .125, '64th': .0625}
SIGNO = {-1: 'f', 0: 'n', 1: 's'}
ANTES = ('grace', 'cue', 'chord', 'pitch', 'unpitched', 'rest', 'duration', 'tie', 'instrument', 'footnote', 'level', 'voice', 'type', 'dot', 'accidental', 'time-modification', 'stem')

def raiz(p):
    if not p.endswith('.mxl'): return ET.parse(p).getroot()
    z = zipfile.ZipFile(p)
    return ET.fromstring(z.read(next(n for n in z.namelist() if n.endswith(('.xml', '.musicxml')) and 'META-INF' not in n)))

def pintar(p, sale):
    """Copia el MusicXML con un color por nota. Devuelve [[duración, adorno, alteración que suena]], en el orden de los colores."""
    r = raiz(p); g = []
    if r.tag != 'score-partwise': return None
    for e in list(r.iter('defaults')): r.remove(e)  # el tamaño y la fuente los pone la prueba
    for n in r.iter('note'):
        for h in n.findall('notehead'): n.remove(h)
        if n.find('rest') is not None: continue
        t = n.findtext('type'); d = TIPO.get(t)
        if d is not None:
            d *= B.puntos(len(n.findall('dot'))); m = n.find('time-modification')
            if m is not None: d *= float(m.findtext('normal-notes')) / float(m.findtext('actual-notes'))
        h = ET.Element('notehead', {'color': '#%06X' % (0x100000 + len(g))}); h.text = 'normal'
        n.insert(max([i for i, e in enumerate(n) if e.tag in ANTES] or [-1]) + 1, h)
        g.append([d, n.find('grace') is not None, round(float(n.findtext('pitch/alter') or 0)), n.find('accidental') is not None])
    ET.ElementTree(r).write(sale, encoding='utf-8', xml_declaration=True)
    return g

def cajas(d):
    q = [float(v) for v in re.findall(r'-?\d+\.?\d*(?:e-?\d+)?', d)]
    return min(q[::2]), min(q[1::2]), max(q[::2]), max(q[1::2])

def solucion(svg, g):
    """Notas de la página [[clase, x, y, duración, adorno, alteración]], con la x del borde izquierdo, y el SVG todo en negro."""
    k = B.PAG[0] / float(re.search(r'viewBox="0 0 ([\d.]+)', svg)[1]); out = []; signos = []
    for m in re.finditer(r'<path class="(Note|Accidental)"([^>]*)>', svg):
        d = re.search(r' d="([^"]*)"', m[2])
        if not d: continue
        x0, y0, x1, y1 = cajas(d[1]); t = re.search(r'transform="matrix\(([^)]*)\)', m[2])
        if t:
            a, b, c, e, tx, ty = [float(v) for v in t[1].split(',')]
            x0, y0, x1, y1 = a * x0 + tx, e * y0 + ty, a * x1 + tx, e * y1 + ty
        if m[1] == 'Accidental': signos.append((x0 * k, x1 * k, (y0 + y1) / 2 * k)); continue
        f = re.search(r'fill="#(\w{6})"', m[2]); i = int(f[1], 16) - 0x100000 if f else -1
        if not 0 <= i < len(g): return None, None
        if not 0 < x0 * k < B.PAG[0] - 10: continue  # (un sistema que no cabe en la hoja)
        out.append(['note', x0 * k, (y0 + y1) / 2 * k, g[i][0], g[i][1], None, g[i][2], g[i][3]])
    alto = max([1] + [n[2] for n in out])
    for x0, x1, y in signos:
        # el signo va a la izquierda de su cabeza, a la misma altura (el bemol, algo más arriba)
        q = [(n[1] - x1, n) for n in out if -4 < n[1] - x1 < 70 and -5 < n[2] - y < 12]
        # (en una segunda, los dos lados de la plica quedan casi igual de cerca: manda la altura)
        q = [v for v in q if v[0] < min(v[0] for v in q) + 25]
        if q:
            n = min(q, key=lambda v: (not v[1][7], round(abs(v[1][2] - y - (5 if v[1][6] == -1 else 0)) / 3), v[0]))[1]; n[5] = SIGNO.get(n[6], '?')
    return [n[:6] for n in out], re.sub(r'(class="Note"[^>]*fill=)"#\w{6}"', r'\1"#000000"', svg)

def grabar_todas(ts):
    """Un solo arranque de MuseScore graba un lote de obras."""
    ts = [t for t in ts if not os.path.exists(t[1] + '.json')]
    if not ts: return
    import cairosvg
    with tempfile.TemporaryDirectory() as W:
        esp = float(os.environ.get('ESCALA', 1.75))
        open(W + '/e.mss', 'w').write('<?xml version="1.0"?><museScore version="3.01"><Style><pageWidth>8.27</pageWidth><pageHeight>11.69</pageHeight><pagePrintableWidth>7.4826</pagePrintableWidth><musicalSymbolFont>%s</musicalSymbolFont><musicalTextFont>%s Text</musicalTextFont><Spatium>%g</Spatium></Style></museScore>' % (os.environ.get('FUENTE', 'Emmentaler'), os.environ.get('FUENTE', 'Emmentaler'), esp))
        for i, (p, base) in enumerate(ts):
            try: g = pintar(p, '%s/%d.musicxml' % (W, i))
            except Exception as e: print(p, e, file=sys.stderr); g = None
            if not g: json.dump([], open(base + '.json', 'w')); continue
            for ext in ('mscx', 'svg'):
                ent = '%s/%d.%s' % (W, i, 'musicxml' if ext == 'mscx' else 'mscx')
                subprocess.run(['timeout', '60', 'mscore3', '-S', W + '/e.mss', '-o', '%s/%d.%s' % (W, i, ext), ent], capture_output=True, env={**os.environ, 'QT_QPA_PLATFORM': 'offscreen'})
            f = next((f for f in ('%s/%d-%s.svg' % (W, i, c) for c in ('1', '01', '001')) if os.path.exists(f)), None)
            s, svg = solucion(open(f).read(), g) if f else (None, None)
            if s:
                cairosvg.svg2png(bytestring=svg.encode(), write_to=base + '.png', output_width=B.PAG[0], output_height=B.PAG[1], background_color='white')
                if os.environ.get('FOTO'): (B.movil if os.environ['FOTO'] in '23' else B.foto)(base + '.png', s)
            json.dump(s or [], open(base + '.json', 'w'))

def una(t):
    grabar_todas([t])
    return B.medir(t)

if __name__ == '__main__':
    R = sys.argv[1]; N = int(sys.argv[2]); W = os.path.abspath(sys.argv[3] if len(sys.argv) > 3 else B.S + '/bench_musescore'); os.makedirs(W, exist_ok=True)
    ps = sorted(f for e in ('mxl', 'musicxml', 'xml') for f in glob.glob(R + '/**/*.' + e, recursive=True))
    ps = ps[int(os.environ.get('DESDE', 0))::max(1, len(ps) // N)][:N]; nom = os.path.basename(R.rstrip('/'))
    T = collections.Counter(); E = []
    with multiprocessing.Pool(int(os.environ.get('J', os.cpu_count() or 1))) as pool:
        for p, c, err in pool.imap(una, [(p, '%s/%s_%s' % (W, nom, os.path.splitext(os.path.basename(p))[0])) for p in ps]):
            if c is None: T['fuera'] += 1; continue
            T.update(c); E += err
            print(os.path.basename(p)[:40].ljust(40), dict(c))
    if len(sys.argv) > 4: json.dump(E, open(sys.argv[4], 'w'))
    print('errores más frecuentes:', collections.Counter(e[1] for e in E).most_common(20))
    n = max(1, T['notas'])
    print('TOTAL', nom, dict(T), 'perdidas %.2f%% sobrantes %.2f%% duración mal %.2f%% alteración mal %.2f%%' % (100 * T['perdidas'] / n, 100 * T['sobrantes'] / n, 100 * T['dur_mal'] / n, 100 * T['alt_mal'] / n))
