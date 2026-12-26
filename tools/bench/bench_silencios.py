"""Silencios en partituras editadas de verdad: los mismos PDF con solución de bench_pdf.py, que sólo mide las notas.

Uso: python3 bench_silencios.py CARPETA N [carpeta_trabajo] [errores.json]
Cada parte se casa como sucesión de alturas y silencios. Salen los perdidos, los falsos y los que se leen con otra figura.
Un silencio de compás entero vale 4 y sólo cuenta si hay uno por compás (los de varios compases se saltan).
"""
import collections, difflib, glob, json, multiprocessing, os, re, subprocess, sys, zipfile
import xml.etree.ElementTree as ET
import bench_pdf
from bench_pos import BIN, dur
TIPO = {**bench_pdf.TIPO, '64th': .0625}
FIG = {'whole': 4, 'half': 2, 'quarter': 1, 'eighth': .5, 'sixteenth': .25, 'thirtysecond': .125}

def solucion(p):
    """Por cada parte, [altura o None si es silencio, figura en negras con puntillos]."""
    z = zipfile.ZipFile(p); f = next(n for n in z.namelist() if n.endswith(('.xml', '.musicxml')) and 'META-INF' not in n); partes = []
    for parte in ET.fromstring(z.read(f)).findall('part'):
        g = []; base = 30
        for n in parte.iter():
            if n.tag == 'clef' and n.findtext('sign') in bench_pdf.CLAVE:
                s = n.findtext('sign'); C = bench_pdf.CLAVE[s]; base = C[0] - 2 * (int(n.findtext('line') or C[1]) - 1) + 7 * int(n.findtext('clef-octave-change') or 0)
            if n.tag != 'note' or n.find('grace') is not None: continue
            d = TIPO.get(n.findtext('type'), 4 if n.find('rest') is not None else 0) * {0: 1, 1: 1.5}.get(len(n.findall('dot')), 1.75)
            if n.find('rest') is not None:
                if n.get('print-object') != 'no': g.append((None, 4 if n.find('rest').get('measure') == 'yes' else d))
            else: g.append(('CDEFGAB'.index(n.findtext('pitch/step')) + 7 * int(n.findtext('pitch/octave')) - base, d))
        partes.append(g)
    return partes

def medir(t):
    d, base = t; nom = os.path.basename(d); c = collections.Counter(); err = []
    try:
        if not bench_pdf.solucion(f'{d}/{nom}.mxl'): return c, err
        partes = solucion(f'{d}/{nom}.mxl')
    except Exception: return c, err
    if not glob.glob(glob.escape(base) + '-*.png'): subprocess.run(['pdftoppm', '-r', '200', '-gray', '-png', f'{d}/{nom}.pdf', base], capture_output=True)
    pent, cortes = [], []
    for png in sorted(glob.glob(glob.escape(base) + '-*.png')):
        a = json.loads(subprocess.run([BIN, png], capture_output=True, text=True).stdout or '{"staves":[]}')
        for i in range(len(a['staves'])):
            pent.append(sorted([(n['step'], 0, n['x'], n['y'], png) for n in a['notes'] if n['staff'] == i] + [(None, FIG[r['kind']] * {0: 1, 1: 1.5}.get(r['dots'], 1.75), r['x'], r['y'], png) for r in a['rests'] if r['staff'] == i], key=lambda n: n[2]))
        cortes.append(len(pent))
    # (tras la partitura general pueden venir las particellas, como en bench_pdf.py)
    P = len(partes); total = sum(n[0] is not None for g in partes for n in g); cortes = [k for k in cortes if k and k % P == 0]
    if not cortes: return c, err
    pent = pent[:min(cortes, key=lambda k: abs(sum(n[0] is not None for s in pent[:k] for n in s) - total))]
    for k, g in enumerate(partes):
        det = [n for s in pent[k::P] for n in s]; ops = difflib.SequenceMatcher(None, [n[0] for n in det], [n[0] for n in g], autojunk=False).get_opcodes()
        if sum(o[2] - o[1] for o in ops if o[0] == 'equal') < 0.6 * len(g): continue
        c['silencios'] += sum(n[0] is None for n in g)
        for tag, i1, i2, j1, j2 in ops:
            if tag == 'equal':
                for n, q in zip(det[i1:i2], g[j1:j2]):
                    if n[0] is None and abs(n[1] - q[1]) > 1e-3 and not (q[1] >= 3 and n[1] == 4): c['otra figura'] += 1; err.append((n[4], '%g>%g' % (q[1], n[1]), n[2], n[3]))
                continue
            for n in det[i1:i2]:
                if n[0] is None: c['falsos'] += 1; err.append((n[4], 'sobra %g' % n[1], n[2], n[3]))
            n = det[max(0, i1 - 1)] if det else (0, 0, 0, 0, '')
            for q in g[j1:j2]:
                if q[0] is None: c['perdidos'] += 1; err.append((n[4], 'perdido %g' % q[1], n[2], n[3]))
    return c, err

if __name__ == '__main__':
    R = os.path.abspath(sys.argv[1]); N = int(sys.argv[2]); W = os.path.abspath(sys.argv[3] if len(sys.argv) > 3 else 'bench_pdf'); os.makedirs(W, exist_ok=True)
    ds = sorted(d for d in glob.glob(R + '/*') if all(os.path.exists(f'{d}/{os.path.basename(d)}.{e}') for e in ('mxl', 'pdf')))
    ds = ds[::max(1, len(ds) // N)][:N]; T = collections.Counter(); E = []
    with multiprocessing.Pool(int(os.environ.get('J', os.cpu_count() or 1))) as pool:
        for c, err in pool.imap(medir, [(d, f'{W}/{re.sub(r"[^0-9A-Za-z_-]", "_", os.path.basename(d))}') for d in ds]): T.update(c); E += err
    if len(sys.argv) > 4: json.dump(E, open(sys.argv[4], 'w'))
    print('TOTAL silencios', dict(T)); print(collections.Counter(e[1] for e in E).most_common(25))
