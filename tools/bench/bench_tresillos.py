"""Tresillos en partituras reales: melodías del Ryan's Mammoth Collection (dominio público, corpus de music21) que
tienen «(3», grabadas con abcm2ps (cifra «3» en cursiva, con o sin corchete). Mide cuántas notas de tresillo de la
solución salen marcadas como tresillo (perdidas) y cuántas marcadas no lo son (falsas: digitaciones, matices...).

Uso:
  apt install abcm2ps ghostscript; pip install music21
  cd coretest && cargo build --release && cd ..
  python3 bench_tresillos.py [N] [carpeta_trabajo]
"""
import subprocess, json, sys, os, difflib, shutil
from music21 import converter, corpus, stream, chord
S = os.path.dirname(os.path.abspath(__file__))
BIN = S + '/coretest/target/release/coretest'
N = int(sys.argv[1]) if len(sys.argv) > 1 else 40
W = os.path.abspath(sys.argv[2] if len(sys.argv) > 2 else S + '/bench_tresillos'); os.makedirs(W, exist_ok=True)
ps = sorted(str(p) for p in corpus.corpora.CoreCorpus().getPaths() if 'ryansMammoth' in str(p))
ps = [p for p in ps if '(3' in open(p, encoding='latin-1').read()]
ps = ps[::max(1, len(ps) // N)][:N]
T = dict(gt=0, det=0, perdidas=0, falsas=0)
for p in ps:
    name = os.path.basename(p)[:-4]; png = f'{W}/{name}.png'
    if not os.path.exists(png):
        tmp = f'{W}/tmp'; shutil.rmtree(tmp, ignore_errors=True); os.makedirs(tmp)
        subprocess.run(['abcm2ps', '-q', '-O', f'{tmp}/x.ps', p], capture_output=True)
        subprocess.run(['gs', '-q', '-dBATCH', '-dNOPAUSE', '-sDEVICE=pnggray', '-r200', '-sPAPERSIZE=a4', '-dFirstPage=1',
                        '-dLastPage=1', f'-sOutputFile={png}', f'{tmp}/x.ps'], capture_output=True)
        shutil.rmtree(tmp, ignore_errors=True)
    if not os.path.exists(png): print('ERR render', name); continue
    sc = converter.parse(p)
    if isinstance(sc, stream.Opus): sc = sc.scores[0]
    g = [(n.pitch.diatonicNoteNum - 31, bool(n.duration.tuplets)) for n in sc.flatten().notes
         if not isinstance(n, chord.Chord) and not n.duration.isGrace]
    a = json.loads(subprocess.run([BIN, png], capture_output=True, text=True).stdout)
    det = [(n['step'], n['tuplet'] > 0) for n in sorted(a['notes'], key=lambda n: (n['staff'], n['x']))]
    sm = difflib.SequenceMatcher(None, [x[0] for x in det], [x[0] for x in g], autojunk=False)
    lost = fake = 0
    for b in sm.get_matching_blocks():
        for k in range(b.size):
            d, t = det[b.a + k][1], g[b.b + k][1]
            T['gt'] += t; T['det'] += d; lost += t and not d; fake += d and not t
    T['perdidas'] += lost; T['falsas'] += fake
    print(name[:34].ljust(34), 'perdidas', lost, 'falsas', fake)
print('TOTAL', T, 'acierto %.1f%%' % (100 * (T['gt'] - T['perdidas']) / max(1, T['gt'])),
      'falsas %.1f%%' % (100 * T['falsas'] / max(1, T['det'])))
