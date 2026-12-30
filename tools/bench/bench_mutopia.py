"""Banco con particellas reales del Mutopia Project (dominio público / Creative Commons), grabadas con LilyPond.
No hay solución conocida: se mide qué parte de los compases cuadra (suma = la más repetida; el primero y el último
de cada línea pueden ser incompletos). Una página por obra (la primera).

Uso:
  apt install lilypond; git clone --depth 1 --filter=blob:none --sparse https://github.com/MutopiaProject/MutopiaProject mp
  python3 bench_mutopia.py mp [carpeta_trabajo]
"""
import subprocess, json, glob, collections, sys, os
S = os.path.dirname(os.path.abspath(__file__))
MP = os.path.abspath(sys.argv[1]); W = os.path.abspath(sys.argv[2] if len(sys.argv) > 2 else S + '/bench_mutopia')
os.makedirs(W, exist_ok=True)
BIN = S + '/coretest/target/release/coretest'
parts = [l.strip() for l in open(S + '/mutopia_parts.txt') if l.strip()]
subprocess.run(['git', '-C', MP, 'sparse-checkout', 'set', '--no-cone'] + sorted({'/' + os.path.dirname(p) + '/' for p in parts}), capture_output=True)
BASE = {'whole': 16, 'half': 8, 'quarter': 4, 'eighth': 2, 'sixteenth': 1, 'thirtysecond': .5}
TF = {2: 3/2, 3: 2/3, 4: 3/4, 5: 4/5, 6: 4/6, 7: 4/7, 9: 8/9, 34: 4/3, 46: 3/2, 53: 3/5, 56: 6/5, 21: 1/2, 76: 6/7}
def df(d): return 1.75 if d >= 2 else 1.5 if d == 1 else 1
def nd(n):
    b = (8 if n['stem'] else 32 if n['beams'] else 16) if n['hollow'] else [4, 2, 1, 0.5][min(max(n['beams'], 0), 3)]
    return b * df(n['dots']) * TF.get(n['tuplet'], 1)
T = collections.Counter()
for f in parts:
    name = f.replace('/', '_')[:-3]; png = f'{W}/{name}.png'
    if not os.path.exists(png):
        subprocess.run(['lilypond', '-dno-point-and-click', '-dresolution=200', '--png', '-dpixmap-format=pnggray', '-o', f'{W}/{name}', os.path.basename(f)], cwd=os.path.join(MP, os.path.dirname(f)), capture_output=True, timeout=300)
        pages = sorted(glob.glob(f'{W}/{name}-page*.png'))
        if pages: os.rename(pages[0], png)
        for x in glob.glob(f'{W}/{name}-page*.png') + glob.glob(f'{W}/{name}.midi'): os.remove(x)
    if not os.path.exists(png): print('ERR', f); continue
    a = json.loads(subprocess.run([BIN, png], capture_output=True, text=True).stdout)
    items = collections.defaultdict(list)
    for n in a['notes']: items[n['staff']].append((n['x'], nd(n)))
    for r in a['rests']: items[r['staff']].append((r['x'], BASE[r['kind']] * df(r['dots']) * TF.get(r['tuplet'], 1)))
    ms = {}
    for si, it in items.items():
        st = a['staves'][si]; bl = []
        for x in sorted(st['barlines']):
            if not bl or x - bl[-1] > 1.2 * st['sp']: bl.append(x)
        it.sort(); last = -1e9
        for x, d in it:
            if x - last < 0.6 * st['sp']: continue
            last = x; k = (si, sum(b < x for b in bl)); ms[k] = ms.get(k, 0) + d
    ms = {k: round(v, 3) for k, v in ms.items()}
    mode = collections.Counter(ms.values()).most_common(1)[0][0] if ms else 0
    fb, lb = {}, {}
    for (si, b) in ms: fb[si] = min(fb.get(si, 1e9), b); lb[si] = max(lb.get(si, -1), b)
    ok = sum(1 for (si, b), v in ms.items() if v == mode or (v < mode and b in (fb[si], lb[si])))
    T['bars'] += len(ms); T['ok'] += ok; T['notes'] += len(a['notes'])
    print(name[-50:].ljust(50), 'notas', len(a['notes']), 'compases %d/%d' % (ok, len(ms)))
print('TOTAL', dict(T), 'compases que cuadran %.1f%%' % (100 * T['ok'] / max(1, T['bars'])))
