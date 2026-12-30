"""Fotos de verdad hechas con el móvil y escaneos de verdad de ediciones antiguas, con solución.

  fotos     github.com/liebharc/sheet-music-photos (CC0): páginas impresas de 1805 a 1929 fotografiadas en un atril, dobladas, con
            sombras... La solución de unas pocas está revisada (page.musicxml); la de las demás es la lectura de otro programa
            (reference.musicxml): sirve para comparar dos versiones del detector, no para decir cuánto acierta.
  escaneos  las mismas páginas, el escaneo de la biblioteca (page.pdf)
  olimpic   OLiMPiC 1.0 escaneado (CC BY-SA), de github.com/ufal/olimpic-icdar24 (Releases): 2.931 sistemas de piano de canciones,
            recortados de las ediciones de IMSLP, con la solución de OpenScore

Uso:
  pip install pillow; apt install poppler-utils; cd coretest && cargo build --release && cd ..
  python3 bench_fotos.py {fotos|escaneos} CARPETA_DEL_REPOSITORIO N [carpeta_trabajo] [errores.json]
  python3 bench_fotos.py olimpic CARPETA/olimpic-1.0-scanned N [carpeta_trabajo] [errores.json]
La imagen se pone en un A4 a 200 ppp, como hace la aplicación. Cada pentagrama se casa como sucesión de alturas; el acorde, de abajo
arriba. Si salen menos pentagramas de los que tiene un sistema, la página cuenta en «pentagramas» y sus notas, como perdidas. DESDE=5 empieza
por la 6.ª.
"""
import collections, difflib, glob, json, multiprocessing, os, subprocess, sys
import xml.etree.ElementTree as ET
from PIL import Image, ImageOps
from bench_pos import BIN, dur
TIPO = {'breve': 8, 'whole': 4, 'half': 2, 'quarter': 1, 'eighth': .5, '16th': .25, '32nd': .125, '64th': .0625}
CLAVE = {'G': (32, 2), 'F': (24, 4), 'C': (28, 3)}
A4 = (1654, 2339)

def solucion(p):
    """Por cada pentagrama del sistema, [(altura sobre la línea de abajo, duración en negras)] en orden de lectura."""
    out = []
    for parte in ET.parse(p).getroot().findall('part'):
        pent = collections.defaultdict(list); base = collections.defaultdict(lambda: 30); octava = collections.defaultdict(int); div = 1; t0 = 0.
        npent = max([int(e.text) for e in parte.iter('staves')] + [int(e.text) for e in parte.iter('staff')] + [1])
        # (un fragmento puede empezar ya debajo del «8»: sólo se ve dónde acaba)
        for s in range(1, npent + 1):
            v = [o for d in parte.iter('direction') if int(d.findtext('staff') or 1) == s for o in d.iter('octave-shift')]
            if v and v[0].get('type') == 'stop': octava[s] = -7 if s == 1 else 7
        for m in parte.findall('measure'):
            t = fin = antes = 0.; claves = []; notas = []; oct_ = []
            for e in m:
                if e.tag == 'attributes':
                    div = float(e.findtext('divisions') or div)
                    for c in e.findall('clef'):
                        s = c.findtext('sign')
                        if s in CLAVE: claves.append((t, int(c.get('number', 1)), CLAVE[s][0] - 2 * (int(c.findtext('line') or CLAVE[s][1]) - 1) + 7 * int(c.findtext('clef-octave-change') or 0)))
                elif e.tag == 'direction':  # lo que va bajo un «8» se imprime una octava más abajo (o más arriba)
                    for o in e.iter('octave-shift'): oct_.append((t, int(e.findtext('staff') or 1), {'down': -7, 'up': 7}.get(o.get('type'), 0) * (2 if o.get('size') == '15' else 1)))
                elif e.tag in ('backup', 'forward'):
                    t += float(e.findtext('duration') or 0) / div * (1 if e.tag == 'forward' else -1)
                elif e.tag == 'note' and e.find('grace') is None:
                    d = float(e.findtext('duration') or 0) / div; on = antes if e.find('chord') is not None else t
                    if e.find('chord') is None: antes = t; t += d
                    if e.find('pitch') is not None:
                        q = TIPO.get(e.findtext('type')); tm = e.find('time-modification')
                        if q is None: q = d
                        else:
                            q *= {0: 1, 1: 1.5}.get(len(e.findall('dot')), 1.75)
                            if tm is not None: q *= int(tm.findtext('normal-notes')) / int(tm.findtext('actual-notes'))
                        notas.append((on, int(e.findtext('staff') or 1), 'CDEFGAB'.index(e.findtext('pitch/step')) + 7 * int(e.findtext('pitch/octave')), q))
                fin = max(fin, t)
            for on, s, h, q in sorted(notas, key=lambda n: n[0]):
                for c in [c for c in claves if c[0] <= on + 1e-6 and c[1] == s]: base[s] = c[2]
                for c in [c for c in oct_ if c[0] <= on + 1e-6 and c[1] == s]: octava[s] = c[2]
                pent[s].append((round(t0 + on, 3), h - base[s] + octava[s], q))
            for _, s, b in claves: base[s] = b
            for _, s, b in oct_: octava[s] = b
            t0 += fin
        # (dos voces al unísono comparten cabeza: vale cualquiera de sus figuras)
        for s in range(1, npent + 1):
            u = {}
            for on, h, q in pent[s]: u.setdefault((on, h), []).append(q)
            out.append([(h, tuple(q)) for (on, h), q in sorted(u.items())])
    return out

def principio(p):
    """(clave, armadura) con que empieza cada pentagrama."""
    out = []
    for parte in ET.parse(p).getroot().findall('part'):
        m = parte.find('measure'); n = max([int(e.text) for e in parte.iter('staves')] + [1]); cl = {}; k = 0
        for a in m.findall('attributes')[:1]:
            for c in a.findall('clef'): cl.setdefault(int(c.get('number', 1)), {'G': 'treble', 'F': 'bass', 'C': 'alto' if c.findtext('line') == '3' else 'tenor'}.get(c.findtext('sign')))
            k = int(a.findtext('key/fifths') or 0)
        out += [(cl.get(s), k) for s in range(1, n + 1)]
    return out

def hoja(im):
    """La imagen centrada en un A4, como la pone la aplicación."""
    im = ImageOps.exif_transpose(im).convert('L'); W, H = A4 if im.width <= im.height else A4
    k = min(W / im.width, H / im.height); im = im.resize((max(1, round(im.width * k)), max(1, round(im.height * k))), Image.LANCZOS)
    o = Image.new('L', (W, H), 255); o.paste(im, ((W - im.width) // 2, (H - im.height) // 2)); return o

def columnas(a, i):
    """Las notas de un pentagrama en orden: por columnas (lo que cae a menos de un espacio y pico es del mismo momento) y de abajo arriba."""
    sp = a['staves'][i]['sp']; g0 = []; det = []
    for n in sorted((n for n in a['notes'] if n['staff'] == i), key=lambda n: n['x']):
        if g0 and n['x'] - g0[0]['x'] > 0.75 * sp and not (n['x'] - g0[0]['x'] < 1.35 * sp and any(abs(n['step'] - m['step']) == 1 for m in g0)):
            det += sorted(g0, key=lambda n: n['step']); g0 = []
        g0.append(n)
    return det + sorted(g0, key=lambda n: n['step'])

def medir(t):
    img, sol, png = t; nom = os.path.basename(png)[:-4]
    if not os.path.exists(png):
        if img.endswith('.pdf'):
            subprocess.run(['pdftoppm', '-r', '200', '-gray', '-png', '-singlefile', img, png + '.t'], check=True); im = Image.open(png + '.t.png')
        else: im = Image.open(img)
        if 'samples' in img:  # un sistema suelto: a lo ancho de la hoja, con su margen
            im = im.convert('L'); k = 1490 / im.width; im = im.resize((1490, round(im.height * k)), Image.LANCZOS)
            o = Image.new('L', (A4[0], im.height + 300), 255); o.paste(im, (82, 150)); im = o
        else: im = hoja(im)
        im.save(png + '.tmp.png'); os.rename(png + '.tmp.png', png)
        if os.path.exists(png + '.t.png'): os.remove(png + '.t.png')
    try: g = solucion(sol)
    except Exception as e: return nom, None, [str(e)]
    a = json.loads(subprocess.run([BIN, png], capture_output=True, text=True).stdout or '{"staves":[],"notes":[]}')
    P = len(g); c = collections.Counter(obras=1, notas=sum(map(len, g))); err = []; S = len(a['staves'])
    # qué pentagrama de la solución es cada uno (la voz falta en los sistemas en que calla): aquél con el que comparte más grupos de tres notas
    lee = {i: columnas(a, i) for i in range(S)}
    trios = lambda v: collections.Counter(zip(v, v[1:], v[2:]))
    G = [trios([n[0] for n in q]) for q in g]
    toca = {i: i % P if S == P else max(range(P), key=lambda k: (sum((trios([n['step'] for n in lee[i]]) & G[k]).values()), k == i % P)) for i in range(S)} if P else {}
    if not P or not S or S < P or 'samples' in img and S != P:
        c['pentagramas'] = 1; c['sin_leer'] = c['notas']; return nom, c, [(png, 'pentagramas %d de %d' % (S, P), 800, 300)]
    if S == P:
        for s, (cl, k) in zip(a['staves'], principio(sol)):
            if cl:
                c['pent'] += 1; ok = s['clef'] == cl; c['clave_mal'] += not ok; c['arm_mal'] += ok and s['key'] != k
                if not ok: err.append((png, 'clave %s>%s' % (cl, s['clef']), s['x0'] + 30, (s['top'] + s['bottom']) / 2))
                elif s['key'] != k: err.append((png, 'armadura %d>%d' % (k, s['key']), s['x0'] + 50, (s['top'] + s['bottom']) / 2))
    for k, sol_k in enumerate(g):
        det = [n for i in range(S) if toca[i] == k for n in lee[i]]
        c['det'] += len(det)
        for tag, i1, i2, j1, j2 in difflib.SequenceMatcher(None, [n['step'] for n in det], [n[0] for n in sol_k], autojunk=False).get_opcodes():
            if tag == 'equal':
                c['altura'] += i2 - i1
                for n, (_, q) in zip(det[i1:i2], sol_k[j1:j2]):
                    if all(abs(dur(n) - v) > 2e-3 for v in q): c['dur_mal'] += 1; err.append((png, '%g>%g' % (round(q[0], 3), round(dur(n), 3)), n['x'], n['y']))
                continue
            c['sobrantes'] += i2 - i1; c['perdidas'] += j2 - j1
            if tag == 'replace' and i2 - i1 == j2 - j1:  # las que sólo están un grado más arriba o más abajo
                for n, (h, _) in zip(det[i1:i2], sol_k[j1:j2]):
                    if abs(n['step'] - h) == 1: c['grado_dentro' if 0 <= h <= 8 else 'grado_fuera'] += 1
            for n in det[i1:i2]: err.append((png, 'sobra %g' % round(dur(n), 3), n['x'], n['y']))
            if j2 > j1 and det:
                n = det[max(0, i1 - 1)]
                for h, q in sol_k[j1:j2]: err.append((png, 'perdida %g' % round(q[0], 3), n['x'], n['y']))
    return nom, c, err

if __name__ == '__main__':
    B, R, N = sys.argv[1], os.path.abspath(sys.argv[2]), int(sys.argv[3]); W = os.path.abspath(sys.argv[4] if len(sys.argv) > 4 else 'bench_fotos'); os.makedirs(W, exist_ok=True)
    if B == 'olimpic': ts = [(f, f[:-4] + '.musicxml', f'{W}/ol_{f.split("/")[-2]}_{os.path.basename(f)}') for f in sorted(glob.glob(R + '/samples/*/*.png'))]
    else:
        ts = []
        for d in sorted(glob.glob(R + '/scans/*/')):
            v = os.path.exists(d + 'page.musicxml'); s = d + ('page.musicxml' if v else 'reference.musicxml'); n = ('v_' if v else 'r_') + d.split('/')[-2]
            if os.path.exists(s): ts += [(f, s, f'{W}/{n}_{os.path.basename(f)[:-4]}.png') for f in (sorted(glob.glob(d + 'photos/*.jpg')) if B == 'fotos' else [d + 'page.pdf'])]
    ts = ts[int(os.environ.get('DESDE', 0))::max(1, len(ts) // N)][:N]; T = collections.Counter(); E = []
    with multiprocessing.Pool(int(os.environ.get('J', os.cpu_count() or 1))) as pool:
        for nom, c, err in pool.imap(medir, ts):
            if c is None: T['fuera'] += 1; print(nom, err); continue
            T.update(c); E += err; print(nom[:60].ljust(60), dict(c))
    if len(sys.argv) > 5: json.dump(E, open(sys.argv[5], 'w'))
    print('errores más frecuentes:', collections.Counter(e[1] for e in E).most_common(20)); n = max(1, T['notas'] - T['sin_leer'])
    print('TOTAL', B, dict(T), 'perdidas %.2f%% sobrantes %.2f%% duración mal %.2f%%' % (100 * T['perdidas'] / n, 100 * T['sobrantes'] / n, 100 * T['dur_mal'] / n))
