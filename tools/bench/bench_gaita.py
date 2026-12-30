"""Banco de gaitas.

  escocesa  Melodías del Ryan's Mammoth Collection (1883, dominio público; corpus de music21) pasadas a la escala de la
            gaita escocesa (Sol4..La5, sin armadura) y grabadas con el modo bagpipe de LilyPond, con adornos al azar
            (\\grg, \\dblX, \\thrwd, \\taor...). La solución sale del propio ABC: los adornos no cuentan como notas.
  escocesa_abc  Las mismas melodías y adornos, grabados con abcm2ps (K:HP, adornos entre llaves {gef}): otro grabador,
            con plicas, barras y puntillos de otro tamaño.
  abc       Gaita escocesa en ABC y BWW (Bagpipe Music Writer), grabada con abcm2ps (K:HP). Sin solución completa: se
            miden los compases que cuadran y las notas detectadas frente a las del .bww. Fuentes:
              github.com/eeferg/abc-piob (GPL-3, fichero LICENSE): marcha, jiga y piobaireachd de ejemplo.
              github.com/andyrblank/the-pipers-tunebook, samples/ (CC0 1.0, según su NOTICE y cada tune.json),
              pasadas de .bww a ABC con bww2abc.py. Sus tunes/ no tienen licencia: van al banco privada.
              github.com/eeferg/bww-abc (GPL-3, fichero LICENSE): las melodías de gaita de tests/fixtures/abc.
  bww       Más gaita escocesa en BWW, pasada a ABC con bww2abc.py y grabada con abcm2ps. Se miden los compases que
            cuadran y las notas detectadas frente a las del .bww (los adornos no cuentan). Fuentes:
              github.com/tomvodi/limepipes-plugin-bww (MIT, fichero LICENSE): fragmentos de sus pruebas con cada clase
              de adorno (dobles, grips, birls, taorluaths, strikes, piobaireachd...); sólo los de 8 notas o más.
              github.com/DavidGriffith/bww2tex (GPL-3, fichero COPYING): sus 4 melodías de ejemplo (tunes/).
              github.com/andyrblank/bww-format-spec (CC BY 4.0, fichero LICENSE): sus 3 ejemplos (examples/).
              github.com/tomvodi/limepipes (MIT, fichero LICENSE): sus melodías de prueba (test/).
              github.com/andyrblank/bww-render (MIT, fichero LICENSE): sus melodías tradicionales de prueba.
  barras    Sintético, con solución: melodías al azar en la escala de la gaita con los grupos de barras difíciles de
            las marchas y strathspeys (corchea con puntillo y semicorchea, al revés, semicorchea con puntillo y fusa,
            dos semicorcheas y corchea...), con dobles, grips, birls y taorluaths, grabadas con abcm2ps.
  bombarda  Bombarda bretona (la pareja del biniou en las danzas) de github.com/tleguern/music, bombarde/ (CC0 1.0,
            fichero LICENSE), grabada con LilyPond: sólo las tradicionales. Sin solución: compases que cuadran.
  gallega   Partituras de gaita gallega de github.com/nitomartinez/gaita (GPL-3, cada fichero lo dice en su cabecera),
            grabadas con LilyPond, y muiñeiras y foliadas de github.com/admogar/folk, galiza/ (Unlicense, fichero
            LICENSE; todas tradicionales). Sin solución conocida: se mide qué parte de los compases cuadra.

Uso:
  apt install lilypond; pip install music21
  cd coretest && cargo build --release && cd ..
  python3 bench_gaita.py escocesa N [carpeta_trabajo]
  python3 bench_gaita.py escocesa_abc N [carpeta_trabajo]   # además: apt install abcm2ps ghostscript
  python3 bench_gaita.py gallega [carpeta_trabajo]     # clona el repositorio en carpeta_trabajo/gaita
  python3 bench_gaita.py privada [N] [carpeta_trabajo]  # repos de gaita SIN licencia (.ly, .bww, .abc): sólo pruebas locales
  python3 bench_gaita.py abc [carpeta_trabajo]          # gaita en ABC y BWW con licencia libre, grabada con abcm2ps
  python3 bench_gaita.py barras [N] [carpeta_trabajo]   # sintético: grupos de barras difíciles
  python3 bench_gaita.py bombarda [carpeta_trabajo]     # danzas bretonas para bombarda (CC0)
  python3 bench_gaita.py bww [carpeta_trabajo]          # más BWW con licencia libre (adornos sueltos y melodías)
"""
import subprocess, json, sys, os, glob, difflib, collections, random, shutil, re
S = os.path.dirname(os.path.abspath(__file__))
BIN = S + '/coretest/target/release/coretest'
MODE = sys.argv[1] if len(sys.argv) > 1 else 'escocesa'
TF = {2: 3/2, 3: 2/3, 4: 3/4, 5: 4/5, 6: 4/6, 7: 4/7, 9: 8/9, 34: 4/3, 46: 3/2, 53: 3/5, 56: 6/5, 21: 1/2, 76: 6/7}
REST = {'whole': 16, 'half': 8, 'quarter': 4, 'eighth': 2, 'sixteenth': 1, 'thirtysecond': .5}
def df(d): return 1.75 if d >= 2 else 1.5 if d == 1 else 1
def ndur(n):
    b = (8 if n['stem'] else 32 if n['beams'] else 16) if n['hollow'] else [4, 2, 1, 0.5][min(max(n['beams'], 0), 3)]
    return b * df(n['dots']) * TF.get(n['tuplet'], 1)

def detect(png):
    return json.loads(subprocess.run([BIN, png], capture_output=True, text=True).stdout)

def bars(a):
    """(compases que cuadran, compases): suma = la más repetida; el 1.º y el último de cada línea pueden ser incompletos."""
    items = collections.defaultdict(list)
    for n in a['notes']: items[n['staff']].append((n['x'], ndur(n)))
    for r in a['rests']: items[r['staff']].append((r['x'], REST[r['kind']] * df(r['dots']) * TF.get(r['tuplet'], 1)))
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
    return sum(1 for (si, b), v in ms.items() if v == mode or (v < mode and b in (fb[si], lb[si]))), len(ms)

def render_ly(ly, out, cwd):
    """1.ª página del .ly a PNG gris de 200 ppp."""
    tmp = out[:-4] + '_tmp'; shutil.rmtree(tmp, ignore_errors=True); os.makedirs(tmp)
    subprocess.run(['lilypond', '-dno-point-and-click', '-dresolution=200', '--png', '-dpixmap-format=pnggray',
                    '-o', tmp + '/x', ly], cwd=cwd, capture_output=True, timeout=300)
    pages = sorted(glob.glob(tmp + '/*.png'))  # algunos .ly fijan su propio nombre de salida (\bookOutputName)
    if pages: os.rename(pages[0], out)
    shutil.rmtree(tmp, ignore_errors=True)
    return os.path.exists(out)

# ---------------------------------------------------------------- gaita gallega (partituras reales, GPL-3)
if MODE == 'gallega':
    W = os.path.abspath(sys.argv[2] if len(sys.argv) > 2 else S + '/bench_gaita'); os.makedirs(W, exist_ok=True)
    R = W + '/gaita'
    if not os.path.exists(R):
        subprocess.run(['git', 'clone', '-q', '--depth', '1', 'https://github.com/nitomartinez/gaita', R])
    # Las fuentes son de LilyPond 2.8/2.16: \\relative sin nota de partida era relative c' y en 2.24 es relative f,
    # así que sin convert-ly todo sale una octava (o más) por debajo, con muchas líneas adicionales que la gaita no tiene.
    C = W + '/gaita_conv'
    if not os.path.exists(C):
        shutil.copytree(R + '/src', C)
        for ly in glob.glob(C + '/*.ly'): subprocess.run(['convert-ly', '-e', ly], capture_output=True)
    T = collections.Counter()
    for ly in sorted(glob.glob(C + '/*.ly')):
        head = open(ly, encoding='utf-8', errors='replace').read()
        if 'GNU General Public License' not in head[:2500] or '\\score' not in head: continue
        name = os.path.basename(ly)[:-3]; png = f'{W}/gallega_{name}.png'
        if not os.path.exists(png) and not render_ly(os.path.basename(ly), png, os.path.dirname(ly)):
            print('ERR', name); continue
        a = detect(png); ok, n = bars(a)
        T['bars'] += n; T['ok'] += ok; T['notes'] += len(a['notes'])
        print(name[:40].ljust(40), 'notas', len(a['notes']), 'compases %d/%d' % (ok, n))
    R2 = W + '/admogar'
    if not os.path.exists(R2):
        subprocess.run(['git', 'clone', '-q', '--depth', '1', 'https://github.com/admogar/folk', R2])
    T2 = collections.Counter()
    for ly in sorted(glob.glob(R2 + '/galiza/*/*.ly')):
        name = os.path.basename(ly)[:-3]; png = f'{W}/gallega_admogar_{name}.png'
        if not os.path.exists(png) and not render_ly(os.path.basename(ly), png, os.path.dirname(ly)):
            print('ERR', name); continue
        a = detect(png); ok, n = bars(a)
        T2['bars'] += n; T2['ok'] += ok; T2['notes'] += len(a['notes'])
        print(name[:40].ljust(40), 'notas', len(a['notes']), 'compases %d/%d' % (ok, n))
    print('   admogar', dict(T2), '%.1f%%' % (100 * T2['ok'] / max(1, T2['bars'])))
    T.update(T2)
    print('TOTAL gallega', dict(T), 'compases que cuadran %.1f%%' % (100 * T['ok'] / max(1, T['bars'])))
    sys.exit()

# ------------------------------------------- gaita escocesa real, repositorios SIN licencia (sólo pruebas locales)
# Estos repositorios no declaran licencia: el autor de Note Labeler pidió usarlos igualmente, sólo para medir el
# detector. Se clonan en la carpeta de trabajo y nunca se copian al repositorio ni se distribuyen.
PRIVADAS = [  # (nombre, repositorio, extensión, filtro de rutas)
    ('kastdeur', 'kastdeur/pipeband-music', 'ly', lambda p: os.path.basename(p) == 'pipes.ly'),
    ('svenax', 'svenax/bagpipemusic', 'ly', lambda p: '/!' not in p and not os.path.basename(p).startswith('_')),
    ('jsmcwilliam', 'jsmcwilliam/BagpipeMusic_L', 'ly', lambda p: '/Collections/' not in p),
    ('maelquerre', 'maelquerre/bagpipe-music', 'ly', lambda p: '/src/' in p),
    ('ljnicol', 'ljnicol/bagpipe-music', 'ly', lambda p: '_all' not in p),
    ('jdiodato', 'jdiodato/bagpipe-music', 'ly', lambda p: True),
    ('samcwiley', 'samcwiley/music', 'ly', lambda p: '/bagpipes/' in p and con_partitura(p)),
    ('bwbees0', 'bwbees0/BagPipeTunes', 'ly', lambda p: '/include/' not in p and con_partitura(p)),
    ('macmaster', 'graham-macmaster/pipe-music', 'ly', lambda p: os.path.basename(p) != 'common.ly'),
    ('hallam', 'alexhallam/bagpipe_tunes', 'ly', lambda p: os.path.basename(os.path.dirname(p)) != 'priv_hallam'),
    ('blackswamp', 'kc8ufv/BlackSwampTunes', 'bww', lambda p: True),
    ('jsmcwilliam_b', 'jsmcwilliam/Bagpipemusic_B', 'bww', lambda p: True),
    ('svpb', 'SVPB/svpb-music', 'abc', lambda p: True),
]
def sin_rutas_absolutas(ly, R, prof=0):
    """Algunos repositorios (samcwiley, bwbees0) incluyen ficheros con la ruta absoluta del ordenador de su autor
    (\\include "/home/ben/.../include/BWB_Bagpipe.ly"; las páginas apaisadas pasan a verticales). Se busca en el repositorio el fichero que comparte más carpetas
    finales con esa ruta y se graba desde una copia _nl_abs_ que lo incluye por su ruta real (también dentro de los
    ficheros incluidos). Si no hay ninguna ruta absoluta, devuelve el mismo fichero."""
    src = open(ly, encoding='utf-8', errors='replace').read()
    def real(m):
        partes = m.group(1).strip('/').split('/')
        cands = [c for c in glob.glob(f'{R}/**/{glob.escape(partes[-1])}', recursive=True)
                 if not os.path.basename(c).startswith('_nl_')]
        if not cands: return ''
        def comun(c):
            q = os.path.relpath(c, R).split('/'); k = 0
            while k < min(len(q), len(partes)) and q[-1 - k] == partes[-1 - k]: k += 1
            return (k, -len(q))
        c = max(cands, key=comun)
        if prof < 3: c = sin_rutas_absolutas(c, R, prof + 1)
        t = open(c, encoding='utf-8', errors='replace').read()
        if "'landscape" in t:  # la página apaisada sale girada y el detector no ve pentagramas: copia vertical
            c2 = os.path.join(os.path.dirname(c), '_nl_vert_' + os.path.basename(c))
            open(c2, 'w').write(t.replace("'landscape", '')); c = c2
        return '\\include "%s"' % c
    nuevo = re.sub(r'\\include\s*"(/[^"]+)"', real, src)
    if nuevo != src: nuevo = nuevo.replace("'landscape", '')  # también en el propio fichero
    if nuevo == src: return ly
    w = os.path.join(os.path.dirname(ly), '_nl_abs_' + os.path.basename(ly)); open(w, 'w').write(nuevo)
    return w

def con_partitura(p):
    """Los *_voices.ly sólo definen la música que incluye otro fichero: sin \\score ni \\book no se graba nada."""
    return re.search(r'\\(score|book)\b', open(p, encoding='utf-8', errors='replace').read()) is not None

def sin_apaisado(abc):
    """SVPB pone %%landscape 1: la página sale girada y el detector no ve pentagramas. Copia _nl_ sin esa línea."""
    src = open(abc, encoding='utf-8', errors='replace').read()
    if '%%landscape' not in src: return abc
    w = os.path.join(os.path.dirname(abc), '_nl_' + os.path.basename(abc))
    open(w, 'w').write(''.join(l for l in src.splitlines(True) if not l.startswith('%%landscape')))
    return w

def con_includes(ly, R):
    """Muchos .ly de estos repos no incluyen bagpipe.ly (lo pone el libro o un fichero común): sin él LilyPond no
    conoce \\grg, \\taor... ni los nombres de nota de gaita y la página sale mal. Si falta, se graba desde un
    envoltorio que incluye bagpipe.ly, los adornos extra del repositorio si los tiene, y luego el fichero."""
    src = open(ly, encoding='utf-8', errors='replace').read()
    activo = re.sub(r'%\{.*?%\}', '', src, flags=re.S)
    activo = re.sub(r'%[^\n]*', '', activo)
    if 'bagpipe' in ''.join(re.findall(r'\\include\s*"([^"]*)"', activo)): return os.path.basename(ly)
    inc = ['bagpipe.ly'] + [f for f in (R + '/bagpipe_extra.ly', R + '/Includes/bagpipe_extra.ily') if os.path.exists(f)]
    w = os.path.join(os.path.dirname(ly), '_nl_' + os.path.basename(ly))
    with open(w, 'w') as f:
        f.write(''.join(f'\\include "{i}"\n' for i in inc) + f'\\include "{os.path.basename(ly)}"\n')
    return os.path.basename(w)

def render_abc_file(abc, out, fmt=None):
    """1.ª página de un .abc a PNG gris de 200 ppp con abcm2ps + Ghostscript (en la carpeta del .abc, por sus includes)."""
    ps = out[:-4] + '.ps'
    subprocess.run(['abcm2ps', '-q'] + (['-F', fmt] if fmt else []) + ['-O', ps, os.path.basename(abc)],
                   cwd=os.path.dirname(abc), capture_output=True)
    subprocess.run(['gs', '-q', '-dBATCH', '-dNOPAUSE', '-sDEVICE=pnggray', '-r200', '-sPAPERSIZE=a4', '-dFirstPage=1',
                    '-dLastPage=1', '-sOutputFile=' + out, ps], capture_output=True)
    return os.path.exists(out)

def tunebook_bww(W, sub):
    """[(nombre, .abc, notas del .bww)] de the-pipers-tunebook/<sub>, pasadas a ABC."""
    sys.path.insert(0, S); from bww2abc import bww2abc
    R = W + '/pipers-tunebook'
    if not os.path.exists(R):
        subprocess.run(['git', 'clone', '-q', '--depth', '1', 'https://github.com/andyrblank/the-pipers-tunebook', R])
    out = []
    for b in sorted(glob.glob(f'{R}/{sub}/*/*.bww')):
        name = os.path.basename(b)[:-4]
        abc, n = bww2abc(open(b, encoding='utf-8', errors='replace').read(), name)
        f = f'{W}/tb_{sub}_{name}.abc'; open(f, 'w').write(abc)
        out.append(('tunebook_' + name, f, n))
    return out

def medir(T, name, png, n_ref=None):
    a = detect(png); ok, n = bars(a)
    T['bars'] += n; T['ok'] += ok; T['notes'] += len(a['notes']); T['obras'] += 1
    if n_ref: T['ref'] += n_ref; T['notes_ref'] += len(a['notes'])
    print(name[:50].ljust(50), 'notas', len(a['notes']), '' if n_ref is None else '(bww %d)' % n_ref, 'compases %d/%d' % (ok, n))

if MODE == 'bombarda':
    W = os.path.abspath(sys.argv[2] if len(sys.argv) > 2 else S + '/bench_gaita'); os.makedirs(W, exist_ok=True)
    R = W + '/tleguern'
    if not os.path.exists(R):
        subprocess.run(['git', 'clone', '-q', '--depth', '1', 'https://github.com/tleguern/music', R])
    T = collections.Counter()
    for ly in sorted(glob.glob(R + '/bombarde/*.ly')):
        src = open(ly, encoding='utf-8', errors='replace').read()
        # sólo música tradicional: el CC0 del transcriptor no cubre los temas de grupos y videojuegos que también hay
        if not re.search(r'composer\s*=\s*"Tradition', src) or '\\score' not in src: continue
        name = 'bombarda_' + os.path.basename(ly)[:-3]; png = f'{W}/{name}.png'
        if not os.path.exists(png) and not render_ly(os.path.basename(ly), png, os.path.dirname(ly)): print('ERR', name); continue
        medir(T, name, png)
    print('TOTAL bombarda', dict(T), 'compases que cuadran %.1f%%' % (100 * T['ok'] / max(1, T['bars'])))
    sys.exit()

if MODE == 'barras':
    N = int(sys.argv[2]) if len(sys.argv) > 2 else 20
    W = os.path.abspath(sys.argv[3] if len(sys.argv) > 3 else S + '/bench_gaita'); os.makedirs(W, exist_ok=True)
    ESCALA = 'GABcdefga'  # Sol4..La5; Sol4 = paso 2 desde Mi4 (1.ª línea)
    # grupos de una negra: (duraciones en corcheas); los de semicorchea y fusa llevan trozos de barra sueltos
    GRUPOS = [(1, 1), (1.5, .5), (.5, 1.5), (1, .5, .5), (.5, .5, 1), (.5, 1, .5), (.5, .5, .5, .5), (.75, .25, 1),
              (1, .75, .25), (.75, .25, .75, .25), (.25, .75, 1), (.75, .25, .25, .75), (2,)]
    AD = {2: '2', 1.5: '3/2', 1: '', .75: '3/4', .5: '/2', .25: '/4'}
    ADORNOS = ['', '', '', '{g}', '{d}', '{e}', '{gcd}', '{gef}', '{GdG}', '{AGAG}', '{GdGe}']
    T = collections.Counter(); CONF = collections.Counter()
    for i in range(N):
        rnd = random.Random(100 + i); g, cuerpo, k = [], [], rnd.randrange(9)
        for m in range(24):
            for _ in range(2):  # 2/4
                for d in rnd.choice(GRUPOS):
                    k = min(8, max(0, k + rnd.randint(-3, 3)))
                    cuerpo.append(rnd.choice(ADORNOS) + ESCALA[k] + AD[d]); g.append((k + 2, d / 2))
                cuerpo.append(' ')
            cuerpo.append('|\n' if m % 4 == 3 else '| ')
        f = f'{W}/barras_{i}.abc'; png = f'{W}/barras_{i}.png'
        if not os.path.exists(png):
            open(f, 'w').write('X:1\nT:Barras %d\nM:2/4\nL:1/8\nK:HP\n%s' % (i, ''.join(cuerpo)))
            if not render_abc_file(f, png): print('ERR', f); continue
        a = detect(png); ok, nb = bars(a)
        det = [(n['step'], ndur(n) / 4) for n in sorted(a['notes'], key=lambda n: (n['staff'], n['x']))]
        sm = difflib.SequenceMatcher(None, [x[0] for x in det], [x[0] for x in g], autojunk=False); pm = dm = 0
        for b in sm.get_matching_blocks():
            for j in range(b.size):
                pm += 1; d, v = det[b.a + j][1], g[b.b + j][1]
                if abs(d - v) < 1e-3: dm += 1
                else: CONF[(v, round(d, 3))] += 1
        for c, v in (('gt', len(g)), ('det', len(det)), ('pitch', pm), ('dur', dm), ('bars', nb), ('ok', ok)): T[c] += v
        print('barras', i, 'gt', len(g), 'det', len(det), 'altura', pm, 'dur', dm, 'compases %d/%d' % (ok, nb))
    print('TOTAL barras', dict(T), 'altura ok/det %.1f%%' % (100 * T['pitch'] / max(1, T['det'])),
          'altura+dur ok/gt %.1f%%' % (100 * T['dur'] / max(1, T['gt'])), 'compases %.1f%%' % (100 * T['ok'] / max(1, T['bars'])))
    print('duración (correcta -> leída), las más frecuentes:', CONF.most_common(10))
    sys.exit()

if MODE == 'abc':
    W = os.path.abspath(sys.argv[2] if len(sys.argv) > 2 else S + '/bench_gaita'); os.makedirs(W, exist_ok=True)
    T = collections.Counter()
    R = W + '/abc-piob'
    if not os.path.exists(R):
        subprocess.run(['git', 'clone', '-q', '--depth', '1', 'https://github.com/eeferg/abc-piob', R])
    # abcm2ps 8.14 falla («Unexpected EOF in header definition») con piobaireachd.abh (adornos PostScript hechos para
    # abcm2ps 6.6): en la copia de trabajo se quita el include; sólo se pierden las marcas de taorluath/crunluath bajo
    # las notas. También se pasa a fin de línea Unix con salto final.
    for f in glob.glob(R + '/tunes/**/*.abc', recursive=True):
        txt = open(f, encoding='utf-8', errors='replace').read().replace('\r\n', '\n')
        txt = ''.join(l for l in txt.splitlines(True) if not l.startswith('I:abc-include'))
        open(f, 'w').write(txt if txt.endswith('\n') else txt + '\n')
    for f in sorted(glob.glob(R + '/tunes/**/*.abc', recursive=True)):
        name = 'piob_' + os.path.basename(f)[:-4]; png = f'{W}/abc_{name}.png'
        if not os.path.exists(png) and not render_abc_file(f, png, R + '/format/format.fmt'): print('ERR', name); continue
        medir(T, name, png)
    for name, f, n in tunebook_bww(W, 'samples'):
        png = f'{W}/abc_{name}.png'
        if not os.path.exists(png) and not render_abc_file(f, png): print('ERR', name); continue
        medir(T, name, png, n)
    # github.com/eeferg/bww-abc (GPL-3, fichero LICENSE): melodías reales de gaita de sus pruebas (marchas, reels,
    # strathspeys con puntillos «B>A», ligaduras y grupos de adornos). Se miden aparte y también suman al total.
    R2 = W + '/bww-abc'
    if not os.path.exists(R2):
        subprocess.run(['git', 'clone', '-q', '--depth', '1', 'https://github.com/eeferg/bww-abc', R2])
    T2 = collections.Counter()
    for f in sorted(glob.glob(R2 + '/tests/fixtures/abc/*.abc')):
        name = 'bwwabc_' + os.path.basename(f)[:-4]; png = f'{W}/abc_{name}.png'
        if not os.path.exists(png) and not render_abc_file(f, png): print('ERR', name); continue
        medir(T2, name, png)
    print('   bww-abc', dict(T2), '%.1f%%' % (100 * T2['ok'] / max(1, T2['bars'])))
    T.update(T2)
    print('TOTAL abc', dict(T), 'compases que cuadran %.1f%%' % (100 * T['ok'] / max(1, T['bars'])),
          'notas detectadas/bww %d/%d' % (T['notes_ref'], T['ref']))
    sys.exit()

BWW_LIBRES = [  # (prefijo, repositorio, patrón de los .bww, licencia)
    ('lime', 'tomvodi/limepipes-plugin-bww', '**/*.bww', 'MIT'),
    ('bww2tex', 'DavidGriffith/bww2tex', 'tunes/*.bww', 'GPL-3'),
    ('spec', 'andyrblank/bww-format-spec', 'examples/*.bww', 'CC BY 4.0'),
    ('limepipes', 'tomvodi/limepipes', 'test/*.bww', 'MIT'),
    ('render', 'andyrblank/bww-render', 'tests/BwwRender.Tests/Fixtures/bww/*.bww', 'MIT'),
]
if MODE == 'bww':
    sys.path.insert(0, S); from bww2abc import bww2abc
    W = os.path.abspath(sys.argv[2] if len(sys.argv) > 2 else S + '/bench_gaita'); os.makedirs(W, exist_ok=True)
    T = collections.Counter(); TR = collections.defaultdict(collections.Counter)
    for nm, repo, pat, _lic in BWW_LIBRES:
        R = f'{W}/bww_{nm}'
        if not os.path.exists(R):
            subprocess.run(['git', 'clone', '-q', '--depth', '1', f'https://github.com/{repo}', R])
        vistos = set()
        for b in sorted(glob.glob(f'{R}/{pat}', recursive=True)):
            txt = open(b, encoding='utf-8', errors='replace').read()
            if txt in vistos: continue  # las pruebas repiten ficheros en varias carpetas
            vistos.add(txt)
            name = nm + '_' + os.path.relpath(b, R)[:-4].replace('/', '_')
            try:
                abc, n = bww2abc(txt, name)
            except Exception as e:
                print('ERR bww2abc', name, e); continue
            if n < 8: continue  # fragmentos de prueba sin apenas notas
            f = f'{W}/bww_{name}.abc'; open(f, 'w').write(abc)
            png = f'{W}/bww_{name}.png'
            if not os.path.exists(png) and not render_abc_file(f, png): print('ERR', name); continue
            a = detect(png); ok, nb = bars(a)
            for C in (T, TR[nm]):
                C['bars'] += nb; C['ok'] += ok; C['notes'] += len(a['notes']); C['ref'] += n; C['obras'] += 1
                C['dif'] += abs(len(a['notes']) - n)
            print(name[:50].ljust(50), 'notas', len(a['notes']), '(bww %d)' % n, 'compases %d/%d' % (ok, nb))
    for nm, C in TR.items():
        print('  ', nm.ljust(8), dict(C), '%.1f%%' % (100 * C['ok'] / max(1, C['bars'])))
    print('TOTAL bww', dict(T), 'compases que cuadran %.1f%%' % (100 * T['ok'] / max(1, T['bars'])),
          'notas detectadas/bww %d/%d (diferencia absoluta %d)' % (T['notes'], T['ref'], T['dif']))
    sys.exit()

if MODE == 'privada':
    N = int(sys.argv[2]) if len(sys.argv) > 2 else 12
    W = os.path.abspath(sys.argv[3] if len(sys.argv) > 3 else S + '/bench_gaita'); os.makedirs(W, exist_ok=True)
    T = collections.Counter(); TR = collections.defaultdict(collections.Counter)
    sys.path.insert(0, S); from bww2abc import bww2abc
    def suma(nm, name, png, n_ref=None):
        a = detect(png); ok, nb = bars(a)
        for C in (T, TR[nm]):
            C['bars'] += nb; C['ok'] += ok; C['notes'] += len(a['notes']); C['obras'] += 1
        print(name[:50].ljust(50), 'notas', len(a['notes']), '' if n_ref is None else '(bww %d)' % n_ref, 'compases %d/%d' % (ok, nb))
    for nm, repo, ext, keep in PRIVADAS:
        R = f'{W}/priv_{nm}'
        if not os.path.exists(R):
            subprocess.run(['git', 'clone', '-q', '--depth', '1', f'https://github.com/{repo}', R])
        fs = sorted(p for p in glob.glob(f'{R}/**/*.{ext}', recursive=True) if keep(p) and not os.path.basename(p).startswith('_nl_'))
        if ext == 'bww':  # BlackSwamp repite muchas melodías con otro nombre: fuera las copias exactas
            vistos, unicos = set(), []
            for p in fs:
                t = open(p, 'rb').read()
                if t not in vistos: vistos.add(t); unicos.append(p)
            fs = unicos
        fs = fs[::max(1, len(fs) // N)][:N]  # muestra fija repartida por todo el repositorio
        for f in fs:
            name = nm + '_' + os.path.relpath(f, R)[:-len(ext) - 1].replace('/', '_').replace(' ', '_')
            png = f'{W}/privada_{name}.png'; n_ref = None
            if ext == 'bww':
                try:
                    abc, n_ref = bww2abc(open(f, encoding='utf-8', errors='replace').read(), name)
                except Exception as e:
                    print('ERR bww2abc', name, repr(e)[:80]); TR[nm]['err'] += 1; continue
                f = f'{W}/privada_{name}.abc'; open(f, 'w').write(abc)
            if not os.path.exists(png):
                hecho = (render_ly(con_includes(sin_rutas_absolutas(f, R), R), png, os.path.dirname(f)) if ext == 'ly'
                         else render_abc_file(sin_apaisado(f), png))
                if not hecho: print('ERR', name); TR[nm]['err'] += 1; continue
            suma(nm, name, png, n_ref)
    for name, f, n in tunebook_bww(W, 'tunes'):  # the-pipers-tunebook/tunes: .bww sin licencia
        png = f'{W}/privada_{name}.png'
        if not os.path.exists(png) and not render_abc_file(f, png): print('ERR', name); TR['tunebook']['err'] += 1; continue
        a = detect(png); ok, nb = bars(a)
        for C in (T, TR['tunebook']):
            C['bars'] += nb; C['ok'] += ok; C['notes'] += len(a['notes']); C['obras'] += 1
        print(name[:50].ljust(50), 'notas', len(a['notes']), '(bww %d)' % n, 'compases %d/%d' % (ok, nb))
    for nm, C in TR.items():
        print('  ', nm.ljust(12), dict(C), '%.1f%%' % (100 * C['ok'] / max(1, C['bars'])))
    print('TOTAL privada', dict(T), 'compases que cuadran %.1f%%' % (100 * T['ok'] / max(1, T['bars'])))
    sys.exit()

# ---------------------------------------------------------------- gaita escocesa (sintética con solución)
from music21 import corpus, converter, stream, note, chord
N = int(sys.argv[2]) if len(sys.argv) > 2 else 20
W = os.path.abspath(sys.argv[3] if len(sys.argv) > 3 else S + '/bench_gaita'); os.makedirs(W, exist_ok=True)
PIPE = ['G', 'a', 'b', 'c', 'd', 'e', 'f', 'g', 'A']  # Sol4..La5; Sol4 = diatónico 33; Mi4 = 31 es la 1.ª línea
LDUR = {4: '1', 3: '2.', 2: '2', 1.5: '4.', 1: '4', 0.75: '8.', 0.5: '8', 0.25: '16', 0.125: '32'}
# adornos en LilyPond (bagpipe.ly) y en ABC (K:HP), por nombre
GR_ABC = {'\\grg': '{g}', '\\gre': '{e}', '\\grd': '{d}', '\\grA': '{a}', '\\thrwd': '{Gdc}', '\\taor': '{GdGe}',
          '\\dbla': '{gAd}', '\\dblb': '{gBd}', '\\dblc': '{gcd}', '\\dbld': '{gde}', '\\dble': '{gef}', '\\dblf': '{gfg}'}
PIPE_ABC = ['G', 'A', 'B', 'c', 'd', 'e', 'f', 'g', 'a']
ADUR = {4: '8', 3: '6', 2: '4', 1.5: '3', 1: '2', 0.75: '3/2', 0.5: '', 0.25: '/2', 0.125: '/4'}  # L:1/8
def graces(p, rnd):
    """Adornos válidos antes de la nota p (índice en PIPE)."""
    g = []
    if p < 7: g.append('\\grg')
    if p < 5: g.append('\\gre')
    if p < 4: g.append('\\grd')
    if p == 7: g.append('\\grA')
    if 1 <= p <= 6: g.append('\\dbl' + PIPE[p])
    if p == 4: g.append('\\thrwd')
    if p == 5: g.append('\\taor')
    return rnd.choice(g) if g else ''
def tune(p, rnd):
    """(texto .ly, solución [(paso desde Mi4, negras)]) o None si la melodía no cabe en la gaita."""
    sc = converter.parse(p)
    if isinstance(sc, stream.Opus): sc = sc.scores[0]
    part = sc.parts[0] if sc.parts else sc
    ms = list(part.getElementsByClass(stream.Measure))[:24]
    ns = [n for m in ms for n in m.notesAndRests]
    if not ns or any(isinstance(n, chord.Chord) or n.duration.tuplets or n.duration.isGrace for n in ns): return None
    steps = [n.pitch.diatonicNoteNum for n in ns if isinstance(n, note.Note)]
    if not steps or max(steps) - min(steps) > 8: return None
    sh = 33 - min(steps) + rnd.randint(0, 8 - (max(steps) - min(steps)))  # 33 = Sol4
    ts = ms[0].timeSignature or part.recurse().getElementsByClass('TimeSignature').first()
    if ts is None: return None
    full = ts.barDuration.quarterLength
    body, gt, abc = [], [], []
    first = sum(float(n.duration.quarterLength) for n in ms[0].notesAndRests)
    if 0 < first < full:
        if first not in LDUR: return None
        body.append('\\partial ' + LDUR[first])
    for m in ms:
        for n in m.notesAndRests:
            ql = float(n.duration.quarterLength)
            if ql not in LDUR: return None
            if isinstance(n, note.Rest): body.append('r' + LDUR[ql]); abc.append('z' + ADUR[ql]); continue
            k = n.pitch.diatonicNoteNum + sh - 33
            gr = graces(k, rnd) if rnd.random() < 0.45 else ''
            body.append((gr + ' ' if gr else '') + PIPE[k] + LDUR[ql])
            abc.append(GR_ABC.get(gr, '') + PIPE_ABC[k] + ADUR[ql])
            gt.append((n.pitch.diatonicNoteNum + sh - 31, ql))
        body.append('|'); abc.append('|')
    ly = ('\\version "2.24.0"\n\\include "bagpipe.ly"\n\\paper { tagline = ##f }\n'
          '\\score { { \\hideKeySignature \\time %s %s } \\layout { } }\n' % (ts.ratioString, ' '.join(body)))
    if ENGRAVER == 'abc':
        return 'X:1\nT:%s\nM:%s\nL:1/8\nK:HP\n%s\n' % (os.path.basename(p)[:-4], ts.ratioString, ' '.join(abc)), gt
    return ly, gt

ENGRAVER = 'abc' if MODE == 'escocesa_abc' else 'ly'
def render_abc(abc, out):
    """1.ª página del .abc a PNG gris de 200 ppp con abcm2ps + Ghostscript."""
    subprocess.run(['abcm2ps', '-q', '-O', out[:-4] + '.ps', abc], capture_output=True)
    subprocess.run(['gs', '-q', '-dBATCH', '-dNOPAUSE', '-sDEVICE=pnggray', '-r200', '-sPAPERSIZE=a4', '-dFirstPage=1',
                    '-dLastPage=1', '-sOutputFile=' + out, out[:-4] + '.ps'], capture_output=True)
    return os.path.exists(out)

rnd = random.Random(7)
ps = sorted(str(p) for p in corpus.corpora.CoreCorpus().getPaths() if 'ryansMammoth' in str(p))
rnd.shuffle(ps)
T = collections.Counter(); CONF = collections.Counter(); MISS = collections.Counter(); done = 0
for p in ps:
    if done >= N: break
    name = os.path.basename(p)[:-4]
    try:
        r = tune(p, random.Random(name))
        if not r: continue
        ly, g = r
        png = f'{W}/{MODE}_{name}.png'
        if not os.path.exists(png):
            if ENGRAVER == 'abc':
                open(f'{W}/{MODE}_{name}.abc', 'w').write(ly)
                if not render_abc(f'{W}/{MODE}_{name}.abc', png): print('ERR render', name); continue
            else:
                open(f'{W}/escocesa_{name}.ly', 'w').write(ly)
                if not render_ly(f'escocesa_{name}.ly', png, W): print('ERR render', name); continue
        done += 1
        a = detect(png)
        det = [(n['step'], ndur(n) / 4) for n in sorted(a['notes'], key=lambda n: (n['staff'], n['x']))]
        g = g[:len(det) + 5]
        sm = difflib.SequenceMatcher(None, [x[0] for x in det], [x[0] for x in g], autojunk=False)
        pm = sum(b.size for b in sm.get_matching_blocks()); dm = 0
        for b in sm.get_matching_blocks():
            for k in range(b.size):
                if abs(det[b.a + k][1] - g[b.b + k][1]) < 1e-3: dm += 1
                else: CONF[(g[b.b + k][1], round(det[b.a + k][1], 3))] += 1
        for tag, i1, i2, j1, j2 in sm.get_opcodes():
            if tag in ('delete', 'replace'):
                for x in det[i1:i2]: MISS[('sobra', x[0])] += 1
            if tag in ('insert', 'replace'):
                for x in g[j1:j2]: MISS[('falta', x[0])] += 1
        ok, nb = bars(a)
        T['gt'] += min(len(g), len(det)); T['det'] += len(det); T['pitch'] += pm; T['dur'] += dm; T['bars'] += nb; T['bars_ok'] += ok
        print(name[:28].ljust(28), 'gt', len(g), 'det', len(det), 'altura %.0f%%' % (100 * pm / max(1, len(det))),
              'dur %.0f%%' % (100 * dm / max(1, pm)), 'compases %d/%d' % (ok, nb))
    except Exception as e:
        print('ERR', name, repr(e)[:120])
print('TOTAL', MODE, dict(T), 'altura ok/det %.1f%%' % (100 * T['pitch'] / max(1, T['det'])),
      'dur ok/altura ok %.1f%%' % (100 * T['dur'] / max(1, T['pitch'])), 'compases %.1f%%' % (100 * T['bars_ok'] / max(1, T['bars'])))
print('duración (correcta -> leída), las más frecuentes:', CONF.most_common(10))
print('notas que faltan/sobran por paso (0 = 1.ª línea):', MISS.most_common(12))
