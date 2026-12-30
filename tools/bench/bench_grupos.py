"""Grupos con número de las marchas procesionales gallegas, con melodías inventadas y solución exacta. En 6/8, tres semicorcheas
con «3» y una corchea, o cuatro o cinco semicorcheas con su cifra, llenan una parte de negra con puntillo: 3 en el tiempo de 4,
4 en el de 6 y 5 en el de 6. De control, pasodobles en 2/4 con los tresillos de siempre, que no deben cambiar.

Uso:
  apt install lilypond abcm2ps ghostscript; cd coretest && cargo build --release && cd ..
  python3 bench_grupos.py [N] [carpeta_trabajo] [binario]
"""
import collections, difflib, json, os, random, subprocess, sys
from bench_pos import dur as ndur
S = os.path.dirname(os.path.abspath(__file__))
N = int(sys.argv[1]) if len(sys.argv) > 1 else 12
W = os.path.abspath(sys.argv[2] if len(sys.argv) > 2 else S + '/bench_grupos'); os.makedirs(W, exist_ok=True)
BIN = sys.argv[3] if len(sys.argv) > 3 else S + '/coretest/target/release/coretest'
NOTAS = 'c d e f g a b'.split()
# partes del compás: (cifra, en el tiempo de, cuántas la llevan, figuras en semicorcheas)
MARCHA = [(3, 4, 3, (1, 1, 1, 2)), (4, 6, 4, (1,) * 4), (5, 6, 5, (1,) * 5), (0, 0, 0, (4, 2)), (0, 0, 0, (2, 2, 2)), (0, 0, 0, (2, 1, 1, 1, 1)), (0, 0, 0, (6,))]
PASODOBLE = [(3, 2, 3, (1, 1, 1, 2)), (3, 2, 3, (2, 2, 2)), (0, 0, 0, (4,)), (0, 0, 0, (2, 2)), (0, 0, 0, (2, 1, 1)), (0, 0, 0, (1,) * 4), (0, 0, 0, (3, 1))]
LY = {1: '16', 2: '8', 3: '8.', 4: '4', 6: '4.'}

def pieza(k, marcha):
    """(partes, adornos) y la solución [(grado, negras)]: 24 compases, y en la mitad de las partes una figura corriente."""
    r = random.Random(1000 * marcha + k); partes = []; sol = []; g = 5
    for _ in range(48):
        t = r.choice((MARCHA if marcha else PASODOBLE)[3:] if r.random() < .5 else (MARCHA if marcha else PASODOBLE)); ns = []
        for i, d in enumerate(t[3]):
            g = min(11, max(0, g + r.choice((-2, -1, -1, 1, 1, 2)))); ns.append(g)
            sol.append((g, d / 4 * (t[1] / t[0] if i < t[2] else 1)))
        partes.append((t, ns, r.random() < .15))
    return partes, sol

def lily(partes, marcha):
    n = lambda g: NOTAS[g % 7] + "'" * (1 + g // 7); out = []
    for i, ((a, b, k, ds), ns, ad) in enumerate(partes):
        q = [n(g) + LY[d] for g, d in zip(ns, ds)]
        if len(q) > 1: q[0] += '['; q[-1] += ']'
        if ds == (4, 2): q = [n(ns[0]) + '4', n(ns[1]) + '8']
        out.append(('\\acciaccatura %s8 ' % n(ns[0] + 1) if ad else '') + ('\\tuplet %d/%d { %s } %s' % (a, b, ' '.join(q[:k]), ' '.join(q[k:])) if a else ' '.join(q)) + (' |\n' if i % 2 else ' '))
    return '\\version "2.24.0"\n#(set-default-paper-size "a4")\n\\header { tagline = ##f title = "%s" }\n{ \\time %s %s \\bar "|." }\n' % ('Marcha' if marcha else 'Pasodoble', '6/8' if marcha else '2/4', ''.join(out))

def abc(partes, marcha):
    n = lambda g: (NOTAS[g % 7].upper() if g < 7 else NOTAS[g % 7]); out = []
    for i, ((a, b, k, ds), ns, ad) in enumerate(partes):
        q = ''.join(n(g) + ('' if d == 1 else str(d)) for g, d in zip(ns, ds))
        out.append(('{%s}' % n(ns[0] + 1) if ad else '') + ('(%d:%d:%d' % (a, b, k) if a else '') + (' '.join((n(ns[0]) + '4', n(ns[1]) + '2')) if ds == (4, 2) else q) + ((' |' + ('\n' if i % 8 == 7 else ' ')) if i % 2 else ' '))
    return 'X:1\nT:%s\nM:%s\nL:1/16\nK:C\n%s' % ('Marcha' if marcha else 'Pasodoble', '6/8' if marcha else '2/4', ''.join(out))

if __name__ == '__main__':
    for motor in ('lilypond', 'abcm2ps'):
        for marcha in (1, 0):
            T = collections.Counter()
            for k in range(N):
                partes, sol = pieza(k, marcha); base = '%s/%s_%d_%02d' % (W, motor, marcha, k)
                if not os.path.exists(base + '.png'):
                    if motor == 'lilypond':
                        open(base + '.ly', 'w').write(lily(partes, marcha))
                        subprocess.run(['lilypond', '-s', '-dresolution=200', '--png', '-o', base, base + '.ly'], capture_output=True)
                    else:
                        open(base + '.abc', 'w').write(abc(partes, marcha))
                        subprocess.run(['abcm2ps', '-q', '-O', base + '.ps', base + '.abc'], capture_output=True)
                        subprocess.run(['gs', '-q', '-dBATCH', '-dNOPAUSE', '-sDEVICE=pnggray', '-r200', '-dTextAlphaBits=4', '-dGraphicsAlphaBits=4', '-sPAPERSIZE=a4', '-dLastPage=1', '-sOutputFile=' + base + '.png', base + '.ps'], capture_output=True)
                a = json.loads(subprocess.run([BIN, base + '.png'], capture_output=True, text=True).stdout)
                det = [(n['step'], ndur(n)) for n in sorted(a['notes'], key=lambda n: (n['staff'], n['x']))]
                T['notas'] += len(sol); T['leidas'] += len(det); T['de_grupo'] += sum(abs(q * 4 - round(q * 4)) > 1e-3 for _, q in sol); ig = 0
                fs = [n[0] for n in det]; m = difflib.SequenceMatcher(None, fs, [n[0] - 2 for n in sol], autojunk=False)
                for i, j, l in m.get_matching_blocks():
                    ig += l; T['dur_mal'] += sum(abs(det[i + q][1] - sol[j + q][1]) > 2e-3 for q in range(l))
                T['perdidas'] += len(sol) - ig
            print('TOTAL', motor, 'marchas 6/8' if marcha else 'pasodobles 2/4', dict(T), 'duración mal %.1f%%' % (100 * T['dur_mal'] / T['notas']))
