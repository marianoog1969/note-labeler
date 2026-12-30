"""Banco del nombre de las notas (Do, Re, Mi...): lo que ve el usuario. Los demás bancos miran dónde está cada cabeza y lo que
dura, pero una clave mal leída, o un cambio de clave a mitad de línea, deja mal el nombre de todas las notas que siguen.

Uso: python3 bench_claves.py CARPETA N [carpeta_trabajo] [errores.json]   (las mismas carpetas que bench_pos.py, del que
     toma el grabado; hace falta otra carpeta de trabajo. FUENTE, ESCALA, FOTO y DESDE valen igual; V=1 enseña cada obra)
El nombre sale de la clave como en src/names.ts: la del pentagrama, la del anterior si no se reconoce y Staff.clefs dentro de la línea.
"""
import collections, glob, json, multiprocessing, os, subprocess, sys
import xml.etree.ElementTree as ET
import bench_pos
from bench_pos import BIN, S, XID, grabar, local

BASE = {'treble': 2, 'bass': 4, 'alto': 3, 'tenor': 1, 'soprano': 0, 'mezzo': 5, 'baritone': 6}  # letra de la línea de abajo (0 = Do)

figuras_pos = bench_pos.figuras
def figuras(mei):
    """Las de bench_pos.py, con el nombre de la nota en el sitio de la alteración."""
    nombre = {e.get(XID): e.get('pname') for e in ET.fromstring(mei).iter() if local(e) == 'note'}
    return {i: (t, d, ad, nombre.get(i)) for i, (t, d, ad, _) in figuras_pos(mei).items()}
bench_pos.figuras = figuras

def medir(t):
    p, base = t
    try: g = grabar(p, base)
    except Exception as e: return p, None, [str(e)]
    if not g: return p, None, []
    a = json.loads(subprocess.run([BIN, base + '.png'], capture_output=True, text=True).stdout)
    if not a['staves']: return p, None, []
    clave, ult = [], 'treble'
    for s in a['staves']:
        ult = s['clef'] or ult; cambios = s.get('clefs') or []
        clave.append((ult, cambios))
        if cambios: ult = cambios[-1][1]
    c = collections.Counter(); err = []; libres = list(a['notes'])
    for cl, x, y, d, ad, nom in g:
        if cl != 'note' or ad or not nom or not libres: continue
        c['notas'] += 1; sp = a['staves'][0]['sp']; x += 0.6 * sp
        n = min(libres, key=lambda n: abs(n['x'] - x) + 2 * abs(n['y'] - y))
        if abs(n['x'] - x) > 0.9 * sp or abs(n['y'] - y) > 0.45 * sp: c['perdidas'] += 1; continue
        ini, cambios = clave[n['staff']]
        k = [q for cx, q in cambios if cx < n['x']][-1:] or [ini]
        lee = 'cdefgab'[(BASE[k[0]] + n['step']) % 7]
        if lee != nom: c['nombre_mal'] += 1; err.append((base + '.png', nom + '>' + lee, n['x'], n['y'], n['staff'], k[0]))
    return p, c, err

if __name__ == '__main__':
    R = sys.argv[1]; N = int(sys.argv[2]); W = os.path.abspath(sys.argv[3] if len(sys.argv) > 3 else S + '/bench_claves'); os.makedirs(W, exist_ok=True)
    ps = sorted(f for e in ('krn', 'mxl', 'musicxml', 'xml') for f in glob.glob(R + '/**/*.' + e, recursive=True))
    ps = ps[int(os.environ.get('DESDE', 0))::max(1, len(ps) // N)][:N]; nom = os.path.basename(R.rstrip('/'))
    T = collections.Counter(); E = []
    with multiprocessing.Pool(int(os.environ.get('J', os.cpu_count() or 1))) as pool:
        for p, c, err in pool.imap(medir, [(p, '%s/%s_%s' % (W, nom, os.path.splitext(os.path.basename(p))[0])) for p in ps]):
            if c is None: T['fuera'] += 1; continue
            T.update(c); T['obras'] += 1; T['obras_mal'] += c['nombre_mal'] > 0; E += err
            if os.environ.get('V'): print(os.path.basename(p)[:40].ljust(40), dict(c))
    if len(sys.argv) > 4: json.dump(E, open(sys.argv[4], 'w'))
    print('TOTAL', nom, dict(T), 'nombre mal %.2f%%' % (100 * T['nombre_mal'] / max(1, T['notas'])))
