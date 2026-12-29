"""Banco de partituras editadas de verdad (MuseScore, Sibelius, Encore...) con solución: el PDF que publicó su autor y su
MusicXML. Los demás bancos los graba una herramienta aquí mismo; éste es el tipo de PDF que abre un usuario.

  gralla  Repertorio de gralla y dulzaina (parientes de la gaita: doble caña, toques de calle y de baile), de
          github.com/josepsanzcamp/gralla. SIN licencia declarada: el autor de Note Labeler pidió usarlo igualmente, sólo para
          medir el detector en local. Se descarga a la carpeta de trabajo y nunca se copia ni se distribuye.
  folkoteca  Piezas de gaita gallega de la Folkoteca Galega (CC BY-NC 4.0), con el PDF que publica; las baja folkoteca.py.

Uso:
  apt install poppler-utils; cd coretest && cargo build --release && cd ..
  python3 bench_pdf.py {CARPETA_DEL_REPOSITORIO/files|CARPETA_DE_FOLKOTECA} N [carpeta_trabajo] [errores.json]
Entran las obras con .mxl y .pdf en las que ninguna parte tiene acordes ni dos voces y el PDF tiene un número de pentagramas
múltiplo del de partes. Cada parte se casa como sucesión de alturas; las obras en las que casa menos del 60 % se
apartan (el PDF es otra versión) y salen en la cuenta «dudosas», con su nombre. Lo mismo, dentro de una obra, los pasajes en los que
fallan seis notas o más en 300 píxeles («otra_version»), y las notas con otro nombre y el mismo sonido («enarmonicas»).
"""
import collections, difflib, glob, json, multiprocessing, os, re, subprocess, sys, zipfile
import xml.etree.ElementTree as ET
from bench_pos import BIN, dur
TIPO = {'whole': 4, 'half': 2, 'quarter': 1, 'eighth': .5, '16th': .25, '32nd': .125}
TIPOS = tuple('0123456789')
CLAVE = {'G': (32, 2), 'F': (24, 4), 'C': (28, 3)}  # altura de la línea que marca la clave y línea habitual

def solucion(p):
    """Por cada parte, [(altura diatónica escrita, duración en negras)]; None si no se puede casar en orden."""
    z = zipfile.ZipFile(p)
    f = next(n for n in z.namelist() if n.endswith(('.xml', '.musicxml')) and 'META-INF' not in n)
    partes = []
    for parte in ET.fromstring(z.read(f)).findall('part'):
        g = []; base = 30  # altura diatónica de la línea de abajo: mi4 en clave de sol
        for n in parte.iter():
            if n.tag == 'clef' and n.get('number', '1') == '1' and n.findtext('sign') in CLAVE:
                s = n.findtext('sign'); base = CLAVE[s][0] - 2 * (int(n.findtext('line') or CLAVE[s][1]) - 1) + 7 * int(n.findtext('clef-octave-change') or 0)
            if n.tag != 'note': continue
            if n.find('grace') is not None or n.find('rest') is not None: continue
            if n.find('chord') is not None or n.findtext('voice', '1') != '1' or n.find('pitch') is None: return None
            t = TIPO.get(n.findtext('type'))
            if t is None: return None
            d = t * {0: 1, 1: 1.5}.get(len(n.findall('dot')), 1.75); tm = n.find('time-modification')
            if tm is not None: d *= int(tm.findtext('normal-notes')) / int(tm.findtext('actual-notes'))
            g.append(('CDEFGAB'.index(n.findtext('pitch/step')) + 7 * int(n.findtext('pitch/octave')) - base, d))
        partes.append(g)
    return partes if partes and all(len(g) > 7 for g in partes) else None

def medir(t):
    d, base = t; nom = os.path.basename(d)
    try: partes = solucion(f'{d}/{nom}.mxl')
    except Exception: return nom, None, []
    if not partes: return nom, None, []
    if not glob.glob(glob.escape(base) + '-*.png'):
        subprocess.run(['pdftoppm', '-r', '200', '-gray', '-png', f'{d}/{nom}.pdf', base], capture_output=True)
    pent, cortes, P = [], [0], len(partes)
    for png in sorted(glob.glob(glob.escape(base) + '-*.png')):
        a = json.loads(subprocess.run([BIN, png], capture_output=True, text=True).stdout or '{"staves":[]}')
        for i in range(len(a['staves'])): pent.append(sorted(((n['step'], round(dur(n), 3), n['x'], n['y'], png) for n in a['notes'] if n['staff'] == i), key=lambda n: n[2]))
        cortes.append(len(pent))
    # tras la partitura general pueden venir las particellas: se corta en la página que deja un número de notas más parecido
    total = sum(map(len, partes))
    cortes = [k for k in cortes if k and k % P == 0]
    if not cortes: return nom, collections.Counter(dudosas=1), []
    pent = pent[:min(cortes, key=lambda k: abs(sum(map(len, pent[:k])) - total))]
    c = collections.Counter(obras=1); err = []
    for k, g in enumerate(partes):
        det = [n for s in pent[k::P] for n in s]
        c['notas'] += len(g); c['det'] += len(det); j0 = i0 = 0
        for tag, i1, i2, j1, j2 in difflib.SequenceMatcher(None, [n[0] for n in det], [n[0] for n in g], autojunk=False).get_opcodes():
            if tag == 'equal':
                c['altura'] += i2 - i1
                for n, (_, q) in zip(det[i1:i2], g[j1:j2]):
                    if abs(n[1] - q) > 2e-3: c['dur_mal'] += 1; err.append((n[4], '%g>%g' % (round(q, 3), n[1]), n[2], n[3]))
                continue
            # la misma tecla escrita con otro nombre (fa sostenido por sol bemol): el PDF y el MusicXML no se escribieron igual
            if tag == 'replace' and i2 - i1 == j2 - j1 and all(abs(n[0] - s) == 1 and abs(n[1] - q) <= 2e-3 for n, (s, q) in zip(det[i1:i2], g[j1:j2])):
                c['enarmonicas'] += i2 - i1; c['altura'] += i2 - i1; continue
            for n in det[i1:i2]: err.append((n[4], 'sobra %g' % n[1], n[2], n[3]))
            if j2 > j1 and det:  # se señala la nota leída justo antes del hueco
                n = det[max(0, i1 - 1)]
                for _, q in g[j1:j2]: err.append((n[4], 'perdida %g' % round(q, 3), n[2], n[3]))
    if c['altura'] < 0.6 * c['notas']: return nom, collections.Counter(dudosas=1), []
    # pasajes en los que casi nada coincide: el PDF lleva otra versión de esos compases y no dicen nada del detector
    xs = collections.defaultdict(list)
    for e in err: xs[e[0], round(e[3] / 60)].append(e)
    otra = {id(e) for l in xs.values() for e in l if sum(abs(q[2] - e[2]) < 300 for q in l) >= 6}
    c['otra_version'] = len(otra); err = [(e[0], 'otra ' + e[1] if id(e) in otra else e[1], *e[2:]) for e in err]
    c['perdidas'], c['sobrantes'], c['dur_mal'] = (sum(e[1].startswith(k) for e in err) for k in ('perdida', 'sobra', TIPOS))
    return nom, c, err

if __name__ == '__main__':
    R = os.path.abspath(sys.argv[1]); N = int(sys.argv[2]); W = os.path.abspath(sys.argv[3] if len(sys.argv) > 3 else 'bench_pdf'); os.makedirs(W, exist_ok=True)
    ds = sorted(d for d in glob.glob(R + '/*') if all(os.path.exists(f'{d}/{os.path.basename(d)}.{e}') for e in ('mxl', 'pdf')))
    ds = ds[::max(1, len(ds) // N)][:N]; T = collections.Counter(); E = []
    with multiprocessing.Pool(int(os.environ.get('J', os.cpu_count() or 1))) as pool:
        for nom, c, err in pool.imap(medir, [(d, f'{W}/{re.sub(r"[^0-9A-Za-z_-]", "_", os.path.basename(d))}') for d in ds]):
            if c is None: T['fuera'] += 1; continue
            T.update(c); E += err; print(nom[:50].ljust(50), dict(c))
    if len(sys.argv) > 4: json.dump(E, open(sys.argv[4], 'w'))
    print('errores más frecuentes:', collections.Counter(e[1] for e in E).most_common(20)); n = max(1, T['notas'])
    print('TOTAL pdf', dict(T), 'perdidas %.2f%% sobrantes %.2f%% duración mal %.2f%%' % (100 * T['perdidas'] / n, 100 * T['sobrantes'] / n, 100 * T['dur_mal'] / n))
