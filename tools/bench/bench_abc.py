"""Banco de melodías en ABC con solución: se graban con abcm2ps y la solución (altura y duración de cada nota) sale del
propio ABC, así que cada error se ve nota a nota. Los adornos entre llaves no cuentan como notas.

  gaita      Gaita escocesa (K:HP): marchas, strathspeys, reels, jigas y hornpipes con todos sus adornos.
  folk       Melodías populares de medio mundo: judías, balcánicas, irlandesas, de Quebec, de baile...
  tuneworks  github.com/jw35/tunebook-abc (GPL-2 o posterior, LICENCE.txt).
  clc        github.com/kchalipa/tunebook (MIT, fichero LICENSE): violín americano.
  gaita_libre  github.com/snopoke/pipe-music (GPL-3), nidhhoggr/ghb-player (MIT) y eeferg/pipes2ps (GPL-3).
  bailes     github.com/Gubbledenut/ABC_TuneBooks (CC0, LICENSE.txt): bailes ingleses del siglo XVIII (Johnson, Rutherford,
             Skillern, Preston...), con apoyaturas, fusas y repeticiones.
  gotland    SIN licencia, sólo pruebas locales: erikronstrom/gotlandstoner, melodías de violín de la isla de Gotland.
  suecas     SIN licencia clara (la MIT del repositorio es del programa), sólo pruebas locales: ztime/polska, carpeta folkwiki,
             1 de cada 4 melodías suecas (polskas, schottis, valses). Su carpeta sessions/ es de TheSession: no se usa.
  armenia    SIN licencia, sólo pruebas locales: topchyan/ArmTunes, danzas y canciones armenias.
  banda      SIN licencia, sólo pruebas locales: SVPB/svpb-music, marchas y danzas de una banda de gaitas escocesa.
  sackpipa   github.com/nidhhoggr/sackpipa-player (MIT, fichero LICENSE; las melodías las transcribió gente de folkwiki, así que
             no se copian aquí): unas 1.600 melodías para la gaita sueca, con adornos, notas partidas y muchos grupos especiales.
  privada    SIN licencia, sólo pruebas locales: clementgallet/chanter (gaita escocesa), keryell/musique (danzas bretonas),
             ian-hayden/abc-music-files (Australia) y jleeothon/tunebook.

gaita y folk salen de github.com/syntithenai/abc2book, carpeta abcresources: melodías recogidas de la web, cuyos autores no
dan licencia (la MIT del repositorio es del programa). Por eso, como el banco `privada` de bench_gaita.py, se
descargan a la carpeta de trabajo sólo para medir el detector y nunca se copian aquí: en abc2book_gaita.txt y
abc2book_folk.txt sólo está la lista de ficheros. Las carpetas thesession/ y folktunefinder/ de ese repositorio NO se usan
(TheSession prohíbe usar sus datos con IA) y se descarta cualquier melodía, de cualquier fuente, que cite TheSession o
lleve un aviso de derechos o de permiso.

Uso:
  apt install abcm2ps ghostscript; cd coretest && cargo build --release && cd ..
  python3 bench_abc.py {gaita|folk|tuneworks|clc|gaita_libre|bailes|gotland|suecas|armenia|banda|sackpipa|privada} [carpeta_trabajo]
  V=1 enseña los errores de cada melodía. tresillo_* cuenta las notas de grupos especiales (tresillos y demás) perdidas y falsas.
  silencio* cuenta los silencios: los que hay, los perdidos, los falsos y los leídos con otra figura (sin mirar los de redonda,
  que también se usan para callar un compás entero). Se casan aparte, sobre la sucesión de notas y silencios.
"""
import collections, difflib, glob, json, multiprocessing, os, re, subprocess, sys
from fractions import Fraction as F
S = os.path.dirname(os.path.abspath(__file__))
BIN = S + '/coretest/target/release/coretest'
FUENTES = {  # banco: [(repositorio, patrón o lista de ficheros)]
    'gaita': [('syntithenai/abc2book', 'abc2book_gaita.txt')],
    'folk': [('syntithenai/abc2book', 'abc2book_folk.txt')],
    'tuneworks': [('jw35/tunebook-abc', 'abc*/*.abc')],
    'clc': [('kchalipa/tunebook', 'abcfiles/*/*.abc')],
    'gaita_libre': [('snopoke/pipe-music', '**/*.abc'), ('nidhhoggr/ghb-player', 'src/abc/*.abc'),
                    ('eeferg/pipes2ps', '**/*.abc')],
    'bailes': [('Gubbledenut/ABC_TuneBooks', '*.abc')],
    'gotland': [('erikronstrom/gotlandstoner', 'abc/**/*.abc')],
    'suecas': [('ztime/polska', 'data/original_data/folkwiki/*[0-3].abc')],
    'armenia': [('topchyan/ArmTunes', 'Songs/**/*.abc')],
    'banda': [('SVPB/svpb-music', '**/*.abc')],
    'sackpipa': [('nidhhoggr/sackpipa-player', 'src/abc/*.abc')],
    'privada': [('clementgallet/chanter', 'tunes/**/*.abc'), ('keryell/musique', '**/*.abc'),
                ('ian-hayden/abc-music-files', '**/*.abc'), ('jleeothon/tunebook', '*.abc')],
}
VETADAS = re.compile(r'the ?session|copyright|\(c\)|©|permission|all rights', re.I)
# duraciones que se escriben con una sola figura (negra = 1), hasta la fusa y con hasta dos puntillos
FIGURAS = {F(b) * p for b in (4, 2, 1, F(1, 2), F(1, 4), F(1, 8)) for p in (1, F(3, 2), F(7, 4))}
TF = {2: 3/2, 4: 3/4, 3: F(2, 3), 5: F(4, 5), 6: F(4, 6), 7: F(4, 7), 9: F(8, 9), 34: F(4, 3), 46: F(3, 2), 53: F(3, 5), 56: F(6, 5), 21: F(1, 2), 76: F(6, 7)}

def limpiar(txt):
    """Una melodía suelta, sin órdenes de formato ni los «!» sueltos de fin de línea del ABC antiguo."""
    ls = [l.rstrip() for l in txt.replace('\r', '').split('\n')]
    ls = [re.sub(r'\s*!$', '', l) if l.count('!') % 2 else l for l in ls if l and not l.startswith('%')]
    return '\n'.join(ls) + '\n'

def solucion(abc):
    """[(paso desde Mi4, duración en negras, en un grupo especial)] de una melodía de una voz (el paso de un silencio es None), o None si tiene algo que aquí no se mide
    (acordes, varias voces, otra clave, figuras que no caben en una nota)."""
    L = M = None; cuerpo = []; k = False
    for l in abc.split('\n'):
        m = re.match(r'([A-Za-z+]):(.*)', l)
        if m and m.group(1) not in 'wW':
            c, v = m.group(1), m.group(2).split('%')[0].strip()
            if c == 'V' or (c == 'K' and re.search(r'clef|bass|alto|tenor|middle|octave|transpose|staff', v, re.I)): return None
            if c == 'M' and not k: M = v
            if c == 'L': cuerpo.append('[L:%s]' % v) if k else None; L = L if k else v
            if c == 'M' and k: cuerpo.append('[M:%s]' % v)
            if c == 'K': k = True
        elif k and not m: cuerpo.append(l.split('%')[0].rstrip('\\'))
    if not k: return None
    compas = lambda v: F(1) if v in ('C', 'C|') else F(*map(int, re.match(r'(\d+)/(\d+)', v).groups())) if re.match(r'\d+/\d+', v or '') else F(1)
    unidad = lambda v: F(*map(int, re.match(r'(\d+)/(\d+)', v).groups())) * 4 if re.match(r'\d+/\d+', v or '') else F(4)
    u = unidad(L) if L else F(1, 4) if compas(M) < F(3, 4) else F(1, 2)
    comp = bool(re.match(r'(6|9|12)/', M or ''))
    t = ' '.join(cuerpo)
    t = re.sub(r'"[^"]*"|\{[^}]*\}|![^!\s]*!|\+[^+\s]*\+', '', t)
    if '&' in t or '{' in t or '"' in t: return None
    out = []; tup = [F(1), 0]; roto = F(1); i = 0
    PIEZA = re.compile(r"\[([A-Za-z]):([^\]]*)\]|\((\d)(?::(\d?))?(?::(\d?))?|([_^=]*)([A-Ga-gzx])([,']*)(\d*)(/*)(\d*)|(>+|<+)|(\[)(?![\d|])")
    for m in PIEZA.finditer(t):
        if m.group(13): return None  # acorde
        if m.group(1):
            if m.group(1) == 'L': u = unidad(m.group(2))
            if m.group(1) == 'M': comp = bool(re.match(r'(6|9|12)/', m.group(2)))
            if m.group(1) in 'VK' and re.search(r'clef|^V', m.group(1) + m.group(2)): return None
        elif m.group(3):
            p = int(m.group(3)); q = int(m.group(4)) if m.group(4) else {2: 3, 3: 2, 4: 3, 6: 2, 8: 3}.get(p, 3 if comp else 2)
            tup = [F(q, p), int(m.group(5)) if m.group(5) else p]
        elif m.group(7):
            d = u * int(m.group(9) or 1)
            if m.group(10): d /= int(m.group(11)) if m.group(11) else 2 ** len(m.group(10))
            d *= roto; roto = F(1); f = F(1)
            if tup[1]: f = tup[0]; tup[1] -= 1
            paso = None
            if m.group(7) == 'x': continue  # silencio invisible
            if m.group(7) != 'z':
                n = m.group(7); paso = 'CDEFGAB'.index(n.upper()) - 2 + (7 if n.islower() else 0) + 7 * (m.group(8).count("'") - m.group(8).count(','))
            out.append([paso, d, f])
        elif m.group(12) and out:
            n = len(m.group(12)); corta = F(1, 2 ** n); larga = 2 - corta
            a, roto = (larga, corta) if m.group(12)[0] == '>' else (corta, larga)
            out[-1][1] *= a
    if any(p is not None and d not in FIGURAS for p, d, _ in out): return None
    return [(p, float(d * f), f != 1) for p, d, f in out]

def ndur(n):
    b = (8 if n['stem'] else 32 if n['beams'] else 16) if n['hollow'] else [4, 2, 1, 0.5][min(max(n['beams'], 0), 3)]
    return b * (1.75 if n['dots'] >= 2 else 1.5 if n['dots'] == 1 else 1) * float(TF.get(n['tuplet'], 1)) / 4

def grabar(abc, base):
    """PNG gris de 200 ppp; None si no sale o si ocupa más de una página (no se sabría dónde se corta la solución)."""
    png = base + '.png'
    if os.path.exists(png): return png
    open(base + '.abc', 'w').write(abc)
    subprocess.run(['abcm2ps', '-q', '-O', base + '.ps', base + '.abc'], capture_output=True)
    if not os.path.exists(base + '.ps') or len(re.findall(r'^%%Page:', open(base + '.ps', errors='replace').read(), re.M)) != 1: return None
    subprocess.run(['gs', '-q', '-dSAFER', '-dBATCH', '-dNOPAUSE', '-sDEVICE=pnggray', '-r200', '-sPAPERSIZE=a4', '-sOutputFile=' + png,
                    base + '.ps'], capture_output=True)
    os.remove(base + '.ps')
    return png if os.path.exists(png) else None

def medir(tarea):
    nombre, abc, base = tarea
    todo = solucion(abc); g = [x for x in todo or [] if x[0] is not None]
    if len(g) < 8: return nombre, None
    png = grabar(abc, base)
    if not png: return nombre, None
    a = json.loads(subprocess.run([BIN, png], capture_output=True, text=True).stdout)
    det = [(n['step'], ndur(n), n['tuplet'] > 0) for n in sorted(a['notes'], key=lambda n: (n['staff'], n['x']))]
    c = collections.Counter(obras=1, gt=len(g), det=len(det)); conf = collections.Counter()
    sm = difflib.SequenceMatcher(None, [x[0] for x in det], [x[0] for x in g], autojunk=False)
    for b in sm.get_matching_blocks():
        for j in range(b.size):
            (_, v, tv), (_, d, td) = g[b.b + j], det[b.a + j]; c['altura'] += 1
            c['tresillo'] += tv; c['tresillo_perdido'] += tv and not td; c['tresillo_falso'] += td and not tv
            if abs(v - d) < 1e-3: c['dur'] += 1
            else: conf[(round(v, 3), round(d, 3))] += 1
    c['perdidas'] = c['gt'] - c['altura']; c['sobrantes'] = c['det'] - c['altura']
    c.update(silencios(todo, a))
    return nombre, (c, conf)

def silencios(g, a):
    """Silencios que hay, perdidos, falsos y con otra figura."""
    BASE = {'whole': 4, 'half': 2, 'quarter': 1, 'eighth': 0.5, 'sixteenth': 0.25, 'thirtysecond': 0.125}
    rdur = lambda r: BASE[r['kind']] * (1.75 if r['dots'] >= 2 else 1.5 if r['dots'] == 1 else 1) * float(TF.get(r['tuplet'], 1))
    d = [(n['staff'], n['x'], n['step'], 0) for n in a['notes']] + [(r['staff'], r['x'], None, rdur(r)) for r in a['rests']]
    d.sort(key=lambda e: e[:2])
    c = collections.Counter(silencio=sum(p is None for p, _, _ in g), silencio_falso=len(a['rests']))
    c['silencio_perdido'] = c['silencio']
    for b in difflib.SequenceMatcher(None, [e[2] for e in d], [p for p, _, _ in g], autojunk=False).get_matching_blocks():
        for j in range(b.size):
            if g[b.b + j][0] is None:
                c['silencio_perdido'] -= 1; c['silencio_falso'] -= 1
                c['silencio_dur_mal'] += d[b.a + j][3] != 4 and abs(d[b.a + j][3] - g[b.b + j][1]) > 1e-3
    return c

def melodias(banco, W):
    for repo, sel in FUENTES[banco]:
        R = f'{W}/{repo.replace("/", "__")}'; url = f'https://github.com/{repo}'
        if sel.endswith('.txt'):
            fs = [l.strip() for l in open(f'{S}/{sel}') if l.strip()]
            R += '_' + banco
            if not os.path.exists(R):  # clon parcial: sólo se bajan los ficheros de la lista
                subprocess.run(['git', 'clone', '-q', '--depth', '1', '--filter=blob:none', '--sparse', url, R], check=True)
                subprocess.run(['git', '-C', R, 'sparse-checkout', 'set', '--no-cone', '--stdin'],
                               input=''.join('/%s\n' % f for f in fs), text=True, check=True)
            fs = [f'{R}/{f}' for f in fs]
        else:
            if not os.path.exists(R): subprocess.run(['git', 'clone', '-q', '--depth', '1', url, R], check=True)
            fs = sorted(glob.glob(f'{R}/{sel}', recursive=True))
        vistas = set()
        for f in fs:
            if not os.path.isfile(f): continue
            txt = open(f, encoding='utf-8', errors='replace').read()
            for i, t in enumerate(re.split(r'(?m)^(?=X:)', txt)):
                if not t.startswith('X:') or VETADAS.search(t): continue
                t = limpiar(re.split(r'\n\s*\n', t.replace('\r', ''))[0]); cuerpo = t[t.find('\nK:'):]
                if cuerpo in vistas: continue
                vistas.add(cuerpo)
                nm = re.sub(r'\W+', '_', repo.split('/')[1] + '_' + os.path.relpath(f, R)[:-4]) + '_%d' % i
                yield nm, t, f'{W}/{nm}'

if __name__ == '__main__':
    banco = sys.argv[1]; W = os.path.abspath(sys.argv[2] if len(sys.argv) > 2 else S + '/bench_abc/' + banco); os.makedirs(W, exist_ok=True)
    T = collections.Counter(); CONF = collections.Counter()
    with multiprocessing.Pool(int(os.environ.get('J', os.cpu_count() or 1))) as pool:
        for nombre, r in pool.imap(medir, melodias(banco, W)):
            if not r: T['fuera'] += 1; continue
            c, conf = r; T.update(c); CONF.update(conf)
            print(nombre[-45:].ljust(45), 'notas %d/%d' % (c['det'], c['gt']), 'perdidas', c['perdidas'], 'sobrantes', c['sobrantes'],
                  'dur mal', c['altura'] - c['dur'], dict(conf) if os.environ.get('V') else '')
    print('duración (correcta -> leída), las más frecuentes:', CONF.most_common(12))
    print('TOTAL', banco, dict(T), 'altura %.2f%%' % (100 * T['altura'] / max(1, T['gt'])),
          'altura+dur %.2f%%' % (100 * T['dur'] / max(1, T['gt'])), 'sobrantes %.2f%%' % (100 * T['sobrantes'] / max(1, T['det'])))
