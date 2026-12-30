"""Banco con escaneos reales de un libro impreso: Gotlandstoner (August Fredin), digitalizado en
github.com/erikronstrom/gotlandstoner: scan/N.png es la página y abc/song-N.abc, su transcripción corregida a mano.
Sin licencia escrita: la carpeta se queda en local. La solución no trae posiciones: se alinean las dos secuencias.

Uso: python3 bench_escaneos.py CARPETA [salida.json]      (V=1 enseña los fallos de cada página)
"""
import collections, glob, json, os, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from music21 import chord, converter, note
S = os.path.dirname(os.path.abspath(__file__))
BIN = S + '/coretest/target/release/coretest'
R = sys.argv[1]
REST = {'whole': 4, 'half': 2, 'quarter': 1, 'eighth': .5, 'sixteenth': .25, 'thirtysecond': .125}
TF = {2: 3/2, 3: 2/3, 4: 3/4, 5: 4/5, 6: 4/6, 7: 4/7, 9: 8/9, 34: 4/3, 46: 3/2, 53: 3/5, 56: 6/5, 21: 1/2, 76: 6/7}


def dots(d):
    return 1.75 if d >= 2 else 1.5 if d == 1 else 1


def value(n):
    b = (2 if n['stem'] else 8 if n['beams'] else 4) if n['hollow'] else [1, .5, .25, .125][min(max(n['beams'], 0), 3)]
    return b * dots(n['dots']) * TF.get(n['tuplet'], 1)


def solution(path):
    """(altura diatónica o 'z', duración) de cada nota o silencio impreso; de un acorde, la más aguda."""
    out = []
    # (music21 se pierde con las líneas de texto y los símbolos definidos con U:)
    lines = [l for l in open(path, encoding='utf-8').read().split('\n') if l[:2] in ('X:', 'M:', 'L:', 'K:') or not l[1:2] == ':']
    at = next(i for i, l in enumerate(lines) if l.startswith('K:'))
    head = [l for l in lines[:at] if l[:2] in ('X:', 'M:', 'L:')] + [lines[at].split('%')[0]]
    sc = converter.parse('\n'.join(head + [re.sub(r'"[^"]*"', '', l) for l in lines[at + 1:]]), format='abc')
    for n in sc.flatten().notesAndRests:
        if n.duration.isGrace:
            continue
        d = round(float(n.duration.quarterLength), 3)
        if isinstance(n, note.Rest):
            out.append(('z', d))
        elif isinstance(n, chord.Chord):
            out.append((max(p.diatonicNoteNum for p in n.pitches) - 31, d))
        else:
            out.append((n.pitch.diatonicNoteNum - 31, d))
    return out


def detected(j):
    items = [(n['staff'], n['x'], n['step'], value(n), n['x'], n['y']) for n in j['notes']]
    items += [(r['staff'], r['x'], 'z', REST[r['kind']] * dots(r['dots']) * TF.get(r['tuplet'], 1), r['x'], r['y']) for r in j['rests']]
    items.sort(key=lambda t: (t[0], t[1]))
    out = []
    for it in items:
        # (acorde: queda la más aguda)
        if out and out[-1][0] == it[0] and it[2] != 'z' and out[-1][2] != 'z' and abs(out[-1][1] - it[1]) < 5:
            if it[2] > out[-1][2]:
                out[-1] = it
            continue
        out.append(it)
    return [(o[2], round(o[3], 3), o[4], o[5]) for o in out]


def align(want, got):
    """Parejas (i, j) de coste mínimo; None donde falta o sobra. Una nota y un silencio nunca se emparejan."""
    n, m = len(want), len(got)
    cost = [[0] * (m + 1) for _ in range(n + 1)]
    for i in range(n + 1):
        for j in range(m + 1):
            if not i or not j:
                cost[i][j] = i + j
                continue
            w, g = want[i - 1], got[j - 1]
            pair = 9 if (w[0] == 'z') != (g[0] == 'z') else 1.5 * (w[0] != g[0]) + .1 * (abs(w[1] - g[1]) > .01)
            cost[i][j] = min(cost[i - 1][j - 1] + pair, cost[i - 1][j] + 1, cost[i][j - 1] + 1)
    out, i, j = [], n, m
    while i or j:
        if i and cost[i][j] == cost[i - 1][j] + 1:
            i -= 1
            out.append((i, None))
        elif j and cost[i][j] == cost[i][j - 1] + 1:
            j -= 1
            out.append((None, j))
        else:
            i, j = i - 1, j - 1
            out.append((i, j))
    return out[::-1]


T = collections.Counter()
KINDS = collections.Counter()
ERR = []
PAGES = sorted(glob.glob(R + '/scan/*.png'))
with ThreadPoolExecutor(os.cpu_count()) as pool:
    READ = dict(zip(PAGES, pool.map(lambda f: subprocess.run([BIN, f], capture_output=True, text=True).stdout, PAGES)))
for f in PAGES:
    name = os.path.basename(f)[:-4]
    try:
        want = solution(f'{R}/abc/song-{name}.abc')
        got = detected(json.loads(READ[f]))
    except Exception as e:
        print(name, 'fuera', repr(e)[:80])
        T['fuera'] += 1
        continue
    c = collections.Counter(obras=1, notas=sum(w[0] != 'z' for w in want), silencios=sum(w[0] == 'z' for w in want))
    shown = []

    LAST = None

    def fail(kind, what, at):
        c[kind] += 1
        KINDS[(kind, what)] += 1
        x, y = (int(at[2]), int(at[3])) if at else (0, 0)
        ERR.append([f, f'{kind} {what}', x, y])
        shown.append(f'{kind} {what} en {x},{y}')

    pairs = align(want, got)
    # donde la transcripción escribe entera una repetición («bis», primera y segunda vez) o lee otra versión, faltan o sobran
    # muchas notas seguidas sin que la página tenga nada mal: esos tramos se apartan. (Un detector que se salte pentagramas
    # enteros también los da: para comparar, mirar que `otra_version` no cambie.)
    skip, k = set(), 0
    while k < len(pairs):
        e = k
        gap = lambda q: q < len(pairs) and None in pairs[q]
        # (alguna nota suelta del tramo puede casar por casualidad)
        while gap(e) or e > k and any(gap(e + q) for q in (1, 2)):
            e += 1
        if sum(gap(q) for q in range(k, e)) >= 8:
            skip.update(range(k, e))
        k = max(e, k + 1)
    c['otra_version'] = len(skip)
    for q, (a, p) in enumerate(pairs):
        if q in skip:
            LAST = got[p] if p is not None else LAST
            continue
        w = want[a] if a is not None else None
        g = got[p] if p is not None else None
        if w is None:
            fail('silencio_falso' if g[0] == 'z' else 'sobra', g[1], g)
        elif g is None:
            # (se señala lo leído justo antes)
            fail('silencio_perdido' if w[0] == 'z' else 'perdida', w[1], LAST)
        elif w[0] != g[0]:
            fail('altura', f'{w[0]}>{g[0]}', g)
        elif abs(w[1] - g[1]) > .01:
            fail('dur_silencio' if w[0] == 'z' else 'dur', f'{w[1]}>{g[1]}', g)
        LAST = g or LAST
    T.update(c)
    print(name, dict(c))
    if os.environ.get('V'):
        print('   ' + '\n   '.join(shown[:40]))
print('más frecuentes:', KINDS.most_common(15))
print('TOTAL escaneos', dict(T))
if len(sys.argv) > 2:
    json.dump(ERR, open(sys.argv[2], 'w'))
