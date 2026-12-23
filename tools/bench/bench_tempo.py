"""Banco sintético: indicaciones de tempo («♩ = 85», «♩. = 100», «♪ = 160»...) y de compás (6/8, 9/8, 12/8, 2/4...) al
principio y a mitad de línea, que no deben leerse como notas. Melodías al azar en la escala de la gaita y algo más agudas
(hasta Do6, para comprobar que no se pierden notas altas junto al tempo), grabadas con LilyPond y abcm2ps.

Uso:
  apt install lilypond abcm2ps ghostscript
  python3 bench_tempo.py [N por grabador] [carpeta_trabajo]
"""
import subprocess, json, sys, os, random, difflib, collections
S = os.path.dirname(os.path.abspath(__file__))
BIN = S + '/coretest/target/release/coretest'
N = int(sys.argv[1]) if len(sys.argv) > 1 else 12
W = os.path.abspath(sys.argv[2] if len(sys.argv) > 2 else S + '/bench_tempo'); os.makedirs(W, exist_ok=True)
ABC = [*'GABcdefgab', "c'"]  # Sol4..Do6
LY = ["g'", "a'", "b'", "c''", "d''", "e''", "f''", "g''", "a''", "b''", "c'''"]
METERS = [(6, 8), (9, 8), (12, 8), (2, 4), (3, 4), (4, 4), (3, 8), (5, 8)]
UNITS = {'4': '1/4', '4.': '3/8', '8': '1/8', '2': '1/2'}

def piece(rnd):
    """[(compás nuevo o None, tempo nuevo o None, [(altura, corcheas)])]"""
    out, m = [], rnd.choice(METERS); k = rnd.randrange(11)
    for b in range(24):
        new = b == 0 or rnd.random() < 0.2
        if new and b: m = rnd.choice(METERS)
        tempo = (rnd.choice(list(UNITS)), rnd.randrange(50, 180)) if b == 0 or rnd.random() < 0.2 else None
        left, notes = m[0] * 8 // m[1], []
        while left:
            d = rnd.choice([x for x in (1, 1, 2, 3) if x <= left]); left -= d
            k = min(10, max(0, k + rnd.randint(-3, 3))); notes.append((k, d))
        out.append((m if new else None, tempo, notes))
    return out

def abc(p):
    s = ''
    for i, (m, t, ns) in enumerate(p):
        if i and m: s += '[M:%d/%d]' % m
        if i and t: s += '[Q:%s=%d]' % (UNITS[t[0]], t[1])
        s += ''.join(ABC[k] + ('' if d == 1 else str(d)) for k, d in ns) + (' |\n' if i % 4 == 3 else ' | ')
    return 'X:1\nM:%d/%d\nL:1/8\nQ:%s=%d\nK:C\n' % (*p[0][0], UNITS[p[0][1][0]], p[0][1][1]) + s

def ly(p):
    s = '\\version "2.24.0"\n\\paper { tagline = ##f }\n\\score { { \\numericTimeSignature '
    for m, t, ns in p:
        if m: s += '\\time %d/%d ' % m
        if t: s += '\\tempo %s = %d ' % t
        s += ' '.join(LY[k] + {1: '8', 2: '4', 3: '4.'}[d] for k, d in ns) + ' |\n'
    return s + '} \\layout { } }\n'

def gs(src, png):
    subprocess.run(['gs', '-q', '-dBATCH', '-dNOPAUSE', '-sDEVICE=pnggray', '-r200', '-sPAPERSIZE=a4', '-dFirstPage=1',
                    '-dLastPage=1', '-sOutputFile=' + png, src], capture_output=True)

def render(eng, p, png):
    base = png[:-4]
    if eng == 'lilypond':
        open(base + '.ly', 'w').write(ly(p))
        subprocess.run(['lilypond', '-dno-point-and-click', '-o', base, base + '.ly'], capture_output=True)
        gs(base + '.pdf', png)
    else:
        open(base + '.abc', 'w').write(abc(p))
        subprocess.run(['abcm2ps', '-q', '-O', base + '.ps', base + '.abc'], capture_output=True)
        gs(base + '.ps', png)

for eng in ('lilypond', 'abcm2ps'):
    T = collections.Counter()
    for i in range(N):
        p = piece(random.Random(500 + i)); png = f'{W}/tempo_{eng}_{i}.png'
        if not os.path.exists(png): render(eng, p, png)
        if not os.path.exists(png): print('ERR', png); continue
        a = json.loads(subprocess.run([BIN, png], capture_output=True, text=True).stdout)
        det = [n['step'] for n in sorted(a['notes'], key=lambda n: (n['staff'], n['x']))]
        g = [k + 2 for _, _, ns in p for k, _ in ns]
        sm = difflib.SequenceMatcher(None, det, g, autojunk=False); ok = sum(b.size for b in sm.get_matching_blocks())
        T['gt'] += len(g); T['det'] += len(det); T['ok'] += ok; T['falsas'] += len(det) - ok; T['perdidas'] += len(g) - ok
        T['redondas_blancas'] += sum(n['hollow'] for n in a['notes'])  # la solución no tiene ninguna
    print('TOTAL tempo', eng, dict(T), 'encontradas %.1f%% precisión %.1f%%' % (100 * T['ok'] / max(1, T['gt']), 100 * T['ok'] / max(1, T['det'])))
