"""Armadura con la que se lee cada nota, también después de un cambio a mitad de línea: mismas partituras y mismo trazo
(verovio) que bench_pos.py, pero sólo las obras con más de una armadura.

Uso:
  python3 bench_keys.py CARPETA/{lieder|cuartetos|joplin|mozart|violin|gallego|gralla} N [carpeta_trabajo] [errores.json]
Mide las notas (no adornos) casadas por posición: cuántas tienen mal la armadura, aparte las que van detrás de un cambio dentro
de la línea.
"""
import collections, glob, json, multiprocessing, os, re, subprocess, sys, zipfile
import xml.etree.ElementTree as ET
from bench_pos import BIN, PAG, S, XID, local

def texto(p):
    if not p.endswith('.mxl'): return open(p, encoding='utf-8', errors='replace').read()
    z = zipfile.ZipFile(p)
    return z.read(next(n for n in z.namelist() if n.endswith(('.xml', '.musicxml')) and 'META-INF' not in n)).decode('utf-8', 'replace')

def cambia(p):
    t = texto(p)
    return len(set(re.findall(r'<fifths>\s*(-?\d+)', t) or re.findall(r'\*k\[([^\]]*)\]', t))) > 1

def quintas(sig):
    return 0 if not sig or not sig[0].isdigit() or sig[0] == '0' else int(sig[0]) * (1 if sig[1] == 's' else -1)

def armaduras(mei):
    """id de cada nota que no es adorno -> armadura en vigor en su pentagrama."""
    out = {}; en = collections.defaultdict(int)
    def pone(e, n):
        sig = e.get('keysig') or next((h.get('sig') for h in e if local(h) == 'keySig'), None)
        if sig is None: return
        if n is None:
            for k in range(1, 20): en[k] = quintas(sig)
        else: en[n] = quintas(sig)
    def baja(e, n):
        t = local(e)
        if t == 'scoreDef': pone(e, None)
        if t in ('staffDef', 'staff'): n = int(e.get('n', 1))
        if t == 'staffDef': pone(e, n)
        if t == 'keySig' and n and e.get('sig') is not None: en[n] = quintas(e.get('sig'))
        if t == 'note' and e.get('grace') is None: out[e.get(XID)] = en[n]
        for h in e: baja(h, n)
    baja(ET.fromstring(mei), None)
    return out

def grabar(p, base):
    if os.path.exists(base + '.json'): return json.load(open(base + '.json'))
    import cairosvg, verovio
    verovio.enableLog(verovio.LOG_OFF)
    tk = verovio.toolkit()
    tk.setOptions({'pageWidth': 2100, 'pageHeight': 2970, 'scale': 38, 'adjustPageHeight': False, 'breaks': 'auto', 'svgViewBox': True})
    if not tk.loadFile(p): return None
    ks = armaduras(tk.getMEI()); g = []
    for pag in range(1, min(tk.getPageCount(), 4) + 1):  # la primera página con dos armaduras
        svg = tk.renderToSVG(pag); g = []
        def baja(e, ox, oy, k, dueño):
            tr = e.get('transform', '')
            if tr.startswith('translate('):
                a, b = tr[10:tr.index(')')].replace(',', ' ').split(); ox += float(a); oy += float(b)
            vb = e.get('viewBox')
            if local(e) == 'svg' and vb: k = PAG[0] / float(vb.split()[2])
            c = (e.get('class') or '').split()
            if c and c[0] == 'note': dueño = e.get('id') if e.get('id') in ks else None
            if c and c[0] in ('accid', 'artic', 'dots', 'verse', 'flag', 'stem'): return
            if local(e) == 'use' and dueño:
                x, y = (0, 0) if tr.startswith('translate(') else (float(e.get('x', 0)), float(e.get('y', 0)))
                g.append([(ox + x) * k, (oy + y) * k, ks[dueño]]); dueño = None
            for h in e: baja(h, ox, oy, k, dueño)
        baja(ET.fromstring(svg), 0.0, 0.0, 1.0, None)
        if len({n[2] for n in g}) > 1: break
    else: g = []
    if g: cairosvg.svg2png(bytestring=svg.encode(), write_to=base + '.png', output_width=PAG[0], output_height=PAG[1], background_color='white')
    json.dump(g, open(base + '.json', 'w'))
    return g

def medir(t):
    p, base = t
    try: g = grabar(p, base)
    except Exception as e: return p, None, [str(e)]
    if not g: return p, None, []
    a = json.loads(subprocess.run([BIN, base + '.png'], capture_output=True, text=True).stdout); c = collections.Counter(); err = []
    ini, k = [], 0  # armadura al empezar cada pentagrama, como effectiveStaffSetup de la app
    for s in a['staves']:
        k = k if s['key'] is None else s['key']; ini.append(k)
        if s.get('keys'): k = s['keys'][-1][1]
    inicio = {}  # armadura verdadera al empezar cada pentagrama
    for n in sorted(a['notes'], key=lambda n: n['x']):
        s = a['staves'][n['staff']]; sp = s['sp']
        v = min(((abs(x + 0.6 * sp - n['x']) + 2 * abs(y - n['y']), q) for x, y, q in g if abs(x + 0.6 * sp - n['x']) < 0.9 * sp and abs(y - n['y']) < 0.45 * sp), default=None)
        if v is None: continue
        k = ini[n['staff']]
        for x, q in s.get('keys') or []:
            if x < n['x']: k = q
        dentro = inicio.setdefault(n['staff'], v[1]) != v[1]
        c['notas'] += 1; c['tras_cambio'] += dentro
        if k != v[1]:
            c['mal_tras_cambio' if dentro else 'mal'] += 1; err.append((base + '.png', 'armadura %d>%d' % (v[1], k), n['x'], n['y']))
    return p, c, err

if __name__ == '__main__':
    R = sys.argv[1]; N = int(sys.argv[2]); W = os.path.abspath(sys.argv[3] if len(sys.argv) > 3 else S + '/bench_keys'); os.makedirs(W, exist_ok=True)
    ps = [p for p in sorted(f for e in ('krn', 'mxl', 'musicxml', 'xml') for f in glob.glob(R + '/**/*.' + e, recursive=True)) if cambia(p)]
    ps = ps[int(os.environ.get('DESDE', 0))::max(1, len(ps) // N)][:N]; nom = os.path.basename(R.rstrip('/')); T = collections.Counter(); E = []
    with multiprocessing.Pool(int(os.environ.get('J', os.cpu_count() or 1))) as pool:
        for p, c, err in pool.imap(medir, [(p, '%s/%s_%s' % (W, nom, os.path.splitext(os.path.basename(p))[0])) for p in ps]):
            if c is None: T['fuera'] += 1; continue
            T.update(c); E += err
            if err: print(os.path.basename(p)[:40].ljust(40), dict(c))
    if len(sys.argv) > 4: json.dump(E, open(sys.argv[4], 'w'))
    print('TOTAL', nom, dict(T))
