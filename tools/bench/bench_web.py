"""Partituras grabadas por las bibliotecas de las webs: abcjs (ABC) y OpenSheetMusicDisplay (MusicXML). Es lo que sale al
guardar en PDF una página de internet. La solución es exacta: la propia página dice dónde ha puesto cada cabeza.

Uso:
  npm i abcjs opensheetmusicdisplay playwright (en una carpeta, que va en MODULOS=.../node_modules)
  python3 bench_web.py {abcjs|osmd} CARPETA N [carpeta_trabajo] [errores.json]    (CARPETA con los .abc que deja bench_abc.py, o con MusicXML; DESDE=5 como en bench_pos.py)
"""
import collections, glob, json, multiprocessing, os, subprocess, sys, tempfile
import bench_pos as B
from bench_abc import VETADAS
import bench_musescore as M
B.PAG = (B.PAG[0], 4015)  # las páginas web son más altas que un A4

def grabar(ts):
    with tempfile.TemporaryDirectory() as W:
        L = []
        for i, (p, base) in enumerate(ts):
            if os.path.exists(base + '.json'): continue
            if p.endswith('.abc'): L.append([p, base, None]); continue
            try: g = M.pintar(p, '%s/%d.musicxml' % (W, i))
            except Exception as e: print(p, e, file=sys.stderr); g = None
            if g: L.append(['%s/%d.musicxml' % (W, i), base, g])
        if L:
            json.dump(L, open(W + '/l.json', 'w'))
            subprocess.run(['node', B.S + '/bench_web.js', W + '/l.json'])
    # fuera lo que se sale por el borde derecho (una melodía escrita entera en una línea) o de una obra larguísima
    for p, base in ts:
        if os.path.exists(base + '.png'):
            g = json.load(open(base + '.json')); q = [n for n in g if n[2] < 3999 and n[1] < B.PAG[0] - 20]
            if len(q) < len(g): json.dump(q, open(base + '.json', 'w'))

if __name__ == '__main__':
    T_, R = sys.argv[1:3]; N = int(sys.argv[3]); W = os.path.abspath(sys.argv[4] if len(sys.argv) > 4 else B.S + '/bench_web'); os.makedirs(W, exist_ok=True)
    ps = sorted(f for e in (('abc',) if T_ == 'abcjs' else ('mxl', 'musicxml', 'xml')) for f in glob.glob(R + '/**/*.' + e, recursive=True))
    if T_ == 'abcjs':  # sólo las melodías ya escogidas por bench_abc.py, nunca los repositorios enteros que guarda en subcarpetas (ver allí TheSession)
        ps = [p for p in sorted(glob.glob(R + '/*.abc')) if not VETADAS.search(open(p, encoding='latin-1').read() + p)]
    ps = ps[int(os.environ.get('DESDE', 0))::max(1, len(ps) // N)][:N]; nom = os.path.basename(R.rstrip('/'))
    ts = [(p, '%s/%s_%s' % (W, nom, os.path.splitext(os.path.basename(p))[0])) for p in ps]; J = int(os.environ.get('J', os.cpu_count() or 1))
    T = collections.Counter(); E = []
    with multiprocessing.Pool(J) as pool:
        pool.map(grabar, [ts[i:i + 12] for i in range(0, len(ts), 12)], 1)
        for p, c, err in pool.imap(B.medir, ts):
            if c is None: T['fuera'] += 1; continue
            T.update(c); E += err
            print(os.path.basename(p)[:40].ljust(40), dict(c))
    if len(sys.argv) > 5: json.dump(E, open(sys.argv[5], 'w'))
    print('errores más frecuentes:', collections.Counter(e[1] for e in E).most_common(20))
    n = max(1, T['notas'])
    print('TOTAL', nom, dict(T), 'perdidas %.2f%% sobrantes %.2f%% duración mal %.2f%% alteración mal %.2f%%' % (100 * T['perdidas'] / n, 100 * T['sobrantes'] / n, 100 * T['dur_mal'] / n, 100 * T['alt_mal'] / n))
