"""Banco con partituras reales: melodías de violín del Ryan's Mammoth Collection (1883, dominio público; corpus de music21)
con repeticiones, casillas, tresillos y alteraciones, grabadas con dos programas distintos de verovio:
abcm2ps y LilyPond. La solución sale del propio ABC (music21).

Uso:
  apt install abcm2ps lilypond ghostscript; pip install music21
  python3 bench_real.py N [abcm2ps|lilypond] [carpeta_trabajo]
"""
import subprocess, json, sys, os, difflib, collections, glob, shutil
from music21 import corpus, converter, chord, stream
S = os.path.dirname(os.path.abspath(__file__))
N = int(sys.argv[1]) if len(sys.argv) > 1 else 20
ENG = sys.argv[2] if len(sys.argv) > 2 else 'abcm2ps'
W = sys.argv[3] if len(sys.argv) > 3 else S + '/bench_real'
os.makedirs(W, exist_ok=True)
BIN = S + '/coretest/target/release/coretest'
ps = sorted(str(p) for p in corpus.corpora.CoreCorpus().getPaths() if 'ryansMammoth' in str(p))
def rich(p):
    t = open(p, encoding='latin-1').read()
    return '(3' in t and (':|' in t) and ('[1' in t or '|1' in t)
ps = [p for p in ps if rich(p)]
ps = ps[::max(1, len(ps) // N)][:N]
REST = {'whole': 16, 'half': 8, 'quarter': 4, 'eighth': 2, 'sixteenth': 1, 'thirtysecond': .5}
TF = {2: 3/2, 3: 2/3, 4: 3/4, 5: 4/5, 6: 4/6, 7: 4/7, 9: 8/9, 34: 4/3, 46: 3/2, 53: 3/5, 56: 6/5, 21: 1/2, 76: 6/7}
def df(d): return 1.75 if d >= 2 else 1.5 if d == 1 else 1
def ndur(n):
    b = (8 if n['stem'] else 32 if n['beams'] else 16) if n['hollow'] else [4, 2, 1, 0.5][min(max(n["beams"], 0), 3)]
    return b * df(n['dots']) * TF.get(n['tuplet'], 1)
def render(p, name):
    """PNG de la 1.ª página a 200 ppp, en gris."""
    out = f'{W}/{name}.{ENG}.png'
    if os.path.exists(out): return out
    tmp = f'{W}/tmp_{name}'; shutil.rmtree(tmp, ignore_errors=True); os.makedirs(tmp)
    if ENG == 'abcm2ps':
        subprocess.run(['abcm2ps', '-q', '-O', f'{tmp}/x.ps', p], capture_output=True)
        subprocess.run(['gs', '-q', '-dBATCH', '-dNOPAUSE', '-sDEVICE=pnggray', '-r200', '-sPAPERSIZE=a4', '-dFirstPage=1', '-dLastPage=1', f'-sOutputFile={out}', f'{tmp}/x.ps'], capture_output=True)
    else:
        sc = converter.parse(p)
        if isinstance(sc, stream.Opus): sc = sc.scores[0]
        sc.write('musicxml', fp=f'{tmp}/x.musicxml')
        subprocess.run(['musicxml2ly', '-o', f'{tmp}/x.ly', f'{tmp}/x.musicxml'], capture_output=True)
        subprocess.run(['lilypond', '-dresolution=200', '--png', '-o', f'{tmp}/x', f'{tmp}/x.ly'], capture_output=True, cwd=tmp)
        pngs = sorted(glob.glob(f'{tmp}/x*.png'))
        if pngs:
            subprocess.run(['gs', '-q', '-dBATCH', '-dNOPAUSE', '-sDEVICE=pnggray', '-r200', '-sPAPERSIZE=a4', '-dFirstPage=1', '-dLastPage=1', f'-sOutputFile={out}', f'{tmp}/x.pdf'], capture_output=True) if os.path.exists(f'{tmp}/x.pdf') else shutil.copy(pngs[0], out)
    shutil.rmtree(tmp, ignore_errors=True)
    return out if os.path.exists(out) else None
def gt_tokens(p):
    sc = converter.parse(p)
    if isinstance(sc, stream.Opus): sc = sc.scores[0]
    out = []
    for n in sc.parts[0].flatten().notes if sc.parts else sc.flatten().notes:
        if isinstance(n, chord.Chord) or n.duration.isGrace: continue
        out.append((n.pitch.diatonicNoteNum - 31, float(n.duration.quarterLength)))
    return out
T = collections.Counter()
CONF = collections.Counter(); MISS = collections.Counter()
for p in ps:
    name = os.path.basename(p)[:-4]
    try:
        png = render(p, name)
        if not png: print('ERR render', name); continue
        a = json.loads(subprocess.run([BIN, png], capture_output=True, text=True).stdout)
        nd = sorted(a['notes'], key=lambda n: (n['staff'], n['x']))
        det = [(n['step'], ndur(n) / 4) for n in nd]
        g = gt_tokens(p)[:len(det) + 5]
        sm = difflib.SequenceMatcher(None, [x[0] for x in det], [x[0] for x in g], autojunk=False)
        pm = sum(b.size for b in sm.get_matching_blocks())
        # duración correcta en las notas emparejadas por altura
        dm = 0
        for b in sm.get_matching_blocks():
            for k in range(b.size):
                if abs(det[b.a + k][1] - g[b.b + k][1]) < 1e-3: dm += 1
                else: CONF[(round(g[b.b + k][1], 3), round(det[b.a + k][1], 3))] += 1
        for tag, i1, i2, j1, j2 in sm.get_opcodes():
            if tag in ('delete', 'replace'):
                for x in det[i1:i2]: MISS[('extra', x[0])] += 1
            if tag in ('insert', 'replace'):
                for x in g[j1:j2]: MISS[('miss', x[0])] += 1
        # compases que cuadran (suma = la más repetida)
        sums = collections.Counter()
        items = collections.defaultdict(list)
        for n in a['notes']: items[n['staff']].append((n['x'], ndur(n)))
        for r in a['rests']: items[r['staff']].append((r['x'], REST[r['kind']] * df(r['dots']) * TF.get(r['tuplet'], 1)))
        msum = {}
        for si, it in items.items():
            bl = sorted(a['staves'][si]['barlines']); sp = a['staves'][si]['sp']; it.sort(); last = -1e9
            for x, d in it:
                if x - last < 0.6 * sp: continue
                last = x; k = (si, sum(1 for b in bl if b < x)); msum[k] = msum.get(k, 0) + d
        msum = {k: round(v, 3) for k, v in msum.items()}
        mode = collections.Counter(msum.values()).most_common(1)[0][0] if msum else 0
        ok = sum(1 for v in msum.values() if v == mode)
        T['gt'] += len(g) - 5 if len(g) > len(det) else len(g); T['det'] += len(det); T['pitch'] += pm; T['dur'] += dm; T['bars'] += len(msum); T['bars_ok'] += ok
        T['rep'] += sum(len(s['repeats']) for s in a['staves']); T['volta'] += sum(len(s['voltas']) for s in a['staves'])
        print(name[:28].ljust(28), 'gt', len(g), 'det', len(det), 'pitch %.0f%%' % (100 * pm / max(1, len(det))), 'dur %.0f%%' % (100 * dm / max(1, pm)), 'bars %d/%d' % (ok, len(msum)), 'rep', sum(len(s['repeats']) for s in a['staves']), 'volta', sum(len(s['voltas']) for s in a['staves']))
    except Exception as e:
        print('ERR', name, repr(e)[:120])
print('TOTAL', ENG, dict(T), 'pitch ok/det %.1f%%' % (100 * T['pitch'] / max(1, T['det'])), 'dur ok/pitch ok %.1f%%' % (100 * T['dur'] / max(1, T['pitch'])), 'bars %.1f%%' % (100 * T['bars_ok'] / max(1, T['bars'])))
print('duración (correcta -> leída), las más frecuentes:', CONF.most_common(12))
print('notas perdidas/sobrantes por altura (0 = 1.ª línea):', MISS.most_common(14))
