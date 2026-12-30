"""Banco sintético: blancas, blancas con puntillo y redondas sobre líneas adicionales, grabadas con LilyPond.
LilyPond dibuja las adicionales más gruesas que las líneas del pentagrama y parten en dos el hueco de la cabeza
(el Do4 final de muchas piezas de gaita gallega). Melodías al azar de Sol3 a Re6 con solución conocida.

Uso:
  apt install lilypond; cd coretest && cargo build --release && cd ..
  python3 bench_ledger_ly.py [N] [carpeta_trabajo]
"""
import subprocess, json, sys, os, random, difflib, glob, shutil, collections
S = os.path.dirname(os.path.abspath(__file__))
BIN = os.environ.get('BIN', S + '/coretest/target/release/coretest')
N = int(sys.argv[1]) if len(sys.argv) > 1 else 6
W = os.path.abspath(sys.argv[2] if len(sys.argv) > 2 else S + '/bench_synth_ly'); os.makedirs(W, exist_ok=True)
NAMES = 'cdefgab'
def ly_pitch(step):  # paso diatónico desde Mi4 (1.ª línea) -> nombre absoluto de LilyPond
    d = step + 2 + 28  # Do4 = 28 diatónicos desde Do0
    o = d // 7 - 3
    return NAMES[d % 7] + ("'" * o if o > 0 else ',' * -o)
DUR = {'1': 4, '2.': 3, '2': 2, '4': 1, '8': 0.5}
BASE = {4: (16, 0), 3: (8, 1), 2: (8, 0), 1: (4, 0), 0.5: (2, 0)}
T = collections.Counter(); MISS = collections.Counter(); GTS = collections.Counter(); CONF = collections.Counter()
for i in range(N):
    rnd = random.Random(100 + i)
    body, gt = [], []
    for m in range(16):
        left = 4
        while left > 0:
            d = rnd.choice([k for k, v in DUR.items() if v <= left and (v >= 2 or rnd.random() < 0.3)] or ['4'])
            # sobre todo notas atravesadas por una adicional (Do4, La3, La5, Do6) y sus vecinas
            st = rnd.choice([-2, -2, -2, -4, -4, 10, 10, 12, -3, -1, 9, 11, -5, 0, 4, 8])
            body.append(ly_pitch(st) + d); gt.append((st, DUR[d])); left -= DUR[d]
        body.append('|')
    ly = '\\version "2.24.0"\n\\paper { tagline = ##f }\n\\score { { \\time 4/4 %s \\bar "|." } \\layout { } }\n' % ' '.join(body)
    png = f'{W}/blancas_{i}.png'
    if not os.path.exists(png):
        open(f'{W}/blancas_{i}.ly', 'w').write(ly)
        tmp = f'{W}/tmp{i}'; shutil.rmtree(tmp, ignore_errors=True); os.makedirs(tmp)
        subprocess.run(['lilypond', '-dno-point-and-click', '-dresolution=200', '--png', '-dpixmap-format=pnggray', '-o', tmp + '/x', f'{W}/blancas_{i}.ly'], capture_output=True)
        pages = sorted(glob.glob(tmp + '/x*.png'))
        if pages: os.rename(pages[0], png)
        shutil.rmtree(tmp, ignore_errors=True)
    a = json.loads(subprocess.run([BIN, png], capture_output=True, text=True).stdout)
    ns = sorted(a['notes'], key=lambda n: (n['staff'], n['x']))
    det = [(n['step'], ((8 if n['stem'] else 32 if n['beams'] else 16) if n['hollow'] else [4, 2, 1, 0.5][min(max(n['beams'], 0), 3)]) * (1.5 if n['dots'] else 1) / 4) for n in ns]
    g = gt[:len(det) + 5]
    sm = difflib.SequenceMatcher(None, [x[0] for x in det], [x[0] for x in g], autojunk=False)
    for b in sm.get_matching_blocks():
        for k in range(b.size):
            T['pitch'] += 1
            if abs(det[b.a + k][1] - g[b.b + k][1]) < 1e-3: T['dur'] += 1
            else: CONF[(g[b.b + k][1], det[b.a + k][1])] += 1
    for tag, i1, i2, j1, j2 in sm.get_opcodes():
        if tag in ('insert', 'replace'):
            for x in g[j1:j2]: MISS[('falta', x[0], x[1])] += 1
        if tag in ('delete', 'replace'):
            for x in det[i1:i2]: MISS[('sobra', x[0], x[1])] += 1
    T['gt'] += len(g); T['det'] += len(det)
print('TOTAL blancas LilyPond', dict(T), 'recall altura %.1f%% precisión %.1f%% dur ok/altura ok %.1f%%' % (
    100 * T['pitch'] / max(1, T['gt']), 100 * T['pitch'] / max(1, T['det']), 100 * T['dur'] / max(1, T['pitch'])))
print('faltan/sobran (paso, negras):', MISS.most_common(12))
print('duración (correcta -> leída):', CONF.most_common(8))
