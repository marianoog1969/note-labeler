"""Gaita escocesa en ABC (K:HP, con sus adornos entre llaves) a MusicXML, para grabarla con MuseScore y con verovio: los
bancos de ABC sólo la ven grabada con abcm2ps, y la mayoría de las partituras de gaita que circulan salen de MuseScore.
Plicas de las notas hacia abajo y de los adornos hacia arriba, barras según los espacios del ABC, como en los libros de gaita.

Uso:
  python3 gaita2xml.py LISTA_O_CARPETA SALIDA [N]     (una lista de ficheros .abc, o una carpeta con ellos)
  FUENTE=Emmentaler python3 bench_musescore.py SALIDA N TRABAJO errores.json     (también Bravura, MuseJazz y Gonville)
  FUENTE=Leipzig python3 bench_pos.py SALIDA N TRABAJO errores.json
"""
import glob, os, re, sys
from fractions import Fraction as F
TIPO = {F(4): 'whole', F(2): 'half', F(1): 'quarter', F(1, 2): 'eighth', F(1, 4): '16th', F(1, 8): '32nd', F(1, 16): '64th'}
PIEZA = re.compile(r"""\[([A-Za-z]):([^\]]*)\]|\((\d)(?::(\d?))?(?::(\d?))?|\{([^}]*)\}|([_^=]*)([A-Ga-gz])([,']*)(\d*)(/*)(\d*)(-?)|(>+|<+)|(\s+)|(:*\|+[\]:|]*:*|::)""")
DIV = 10080

def figura(d):
    for p, k in ((0, F(1)), (1, F(3, 2)), (2, F(7, 4))):
        if d / k in TIPO: return TIPO[d / k], p

def altura(l, oct): return l.upper(), 4 + l.islower() + oct.count("'") - oct.count(',')

def convertir(txt):
    """MusicXML de la primera melodía del texto, o None si tiene acordes, voces o figuras que no caben en una nota."""
    t = re.split(r'(?m)^(?=X:)', txt.replace('\r', '')); t = next((q for q in t if q.startswith('X:')), None)
    if not t: return None
    t = re.split(r'\n\s*\n', t)[0]; M, L, cuerpo, k = 'C', None, [], None
    for l in t.split('\n'):
        l = re.sub(r'\s*!$', '', l.split('%')[0].rstrip().rstrip('\\')); m = re.match(r'([A-Za-z+]):(.*)', l)
        if not m: cuerpo.append(l) if k else None; continue
        c, v = m[1], m[2].strip()
        if c == 'V' or (k and c in 'KM'): return None
        if c == 'M': M = v
        if c == 'L': L = v
        if c == 'K': k = v
    if not k or not k.upper().startswith('HP'): return None
    num, den = {'C': (4, 4), 'C|': (2, 2)}.get(M) or tuple(map(int, (re.match(r'(\d+)/(\d+)$', M) or re.match('(4)/(4)', '4/4')).groups()))
    u = F(*map(int, L.split('/'))) * 4 if L and re.match(r'\d+/\d+$', L) else F(1, 4) if F(num, den) < F(3, 4) else F(1, 2)
    s = re.sub(r'"[^"]*"|![^!\s]*!|\+[^+\s]*\+|\[(?=\|)|\[\d|[~.]', '', ' '.join(cuerpo))
    if re.search(r'\[(?![A-Za-z]:)|&', s): return None
    bars, bar, grupo, tup, roto, adorno = [], [], 0, [F(1), 0, 0, 0], F(1), []
    for m in PIEZA.finditer(s):
        if m[1]:
            if m[1] in 'KMV': return None
            if m[1] == 'L': u = F(*map(int, m[2].split('/'))) * 4
        elif m[3]:
            p = int(m[3]); q = int(m[4]) if m[4] else {2: 3, 3: 2, 4: 3, 6: 2, 8: 3}.get(p, 3 if num in (6, 9, 12) else 2)
            tup = [F(q, p), int(m[5]) if m[5] else p, p, q]; tup.append(tup[1])
        elif m[6] is not None: adorno = re.findall(r"([A-Ga-g])([,']*)", m[6])
        elif m[8]:
            d = u * int(m[10] or 1)
            if m[11]: d /= int(m[12]) if m[12] else 2 ** len(m[11])
            d *= roto; roto = F(1); g = None
            if tup[1]: g = (tup[2], tup[3], tup[1] == tup[4], tup[1] == 1); tup[1] -= 1
            bar.append({'l': m[8], 'o': m[9], 'd': d, 't': g, 'a': adorno, 'g': grupo, 'lig': bool(m[13])}); adorno = []
        elif m[14] and bar:
            n = len(m[14]); c = F(1, 2 ** n); a, roto = (2 - c, c) if m[14][0] == '>' else (c, 2 - c); bar[-1]['d'] *= a
        elif m[15]: grupo += 1
        elif m[16]:
            grupo += 1
            if bar: bars.append(bar); bar = []
    if bar: bars.append(bar)
    if sum(map(len, bars)) < 8 or any(not figura(n['d']) for b in bars for n in b): return None
    o = ['<?xml version="1.0" encoding="UTF-8"?><score-partwise version="3.1"><part-list><score-part id="P1"><part-name></part-name></score-part></part-list><part id="P1">']
    lig = False
    for i, b in enumerate(bars):
        o.append('<measure number="%d">' % (i + 1))
        if not i: o.append('<attributes><divisions>%d</divisions><key><fifths>0</fifths></key><time><beats>%d</beats><beat-type>%d</beat-type></time><clef><sign>G</sign><line>2</line></clef></attributes>' % (DIV, num, den))
        barras = [0 if n['l'] == 'z' else {'eighth': 1, '16th': 2, '32nd': 3, '64th': 4}.get(figura(n['d'])[0], 0) for n in b]
        for j, n in enumerate(b):
            for q, (l, oc) in enumerate(n['a']):
                e, ot = altura(l, oc); nb = len(n['a'])
                o.append('<note><grace/><pitch><step>%s</step><octave>%d</octave></pitch><voice>1</voice><type>32nd</type><stem>up</stem>%s</note>' % (
                    e, ot, ''.join('<beam number="%d">%s</beam>' % (z, 'begin' if q == 0 else 'end' if q == nb - 1 else 'continue') for z in (1, 2, 3)) if nb > 1 else ''))
            t, p = figura(n['d']); real = n['d'] * (F(n['t'][1], n['t'][0]) if n['t'] else 1); nota = n['l'] != 'z'
            o.append('<note>' + ('<pitch><step>%s</step><octave>%d</octave></pitch>' % altura(n['l'], n['o']) if nota else '<rest/>') + '<duration>%d</duration>' % (real * DIV))
            o.append(('<tie type="stop"/>' if lig else '') + ('<tie type="start"/>' if n['lig'] else '') + '<voice>1</voice><type>%s</type>' % t + '<dot/>' * p)
            if n['t']: o.append('<time-modification><actual-notes>%d</actual-notes><normal-notes>%d</normal-notes></time-modification>' % n['t'][:2])
            if nota: o.append('<stem>down</stem>')
            va = lambda i, z: 0 <= i < len(b) and b[i]['g'] == n['g'] and barras[i] >= z
            for z in range(1, barras[j] + 1):
                if not (va(j - 1, 1) or va(j + 1, 1)): break
                x, y = va(j - 1, z), va(j + 1, z)
                o.append('<beam number="%d">%s</beam>' % (z, 'continue' if x and y else 'end' if x else 'begin' if y else 'backward hook' if va(j - 1, 1) else 'forward hook'))
            nt = ('<tied type="stop"/>' if lig else '') + ('<tied type="start"/>' if n['lig'] else '')
            if n['t'] and (n['t'][2] or n['t'][3]): nt += '<tuplet type="%s"/>' % ('start' if n['t'][2] else 'stop')
            o.append(('<notations>%s</notations>' % nt if nt else '') + '</note>'); lig = n['lig']
        o.append('</measure>')
    return ''.join(o) + '</part></score-partwise>'

if __name__ == '__main__':
    e, W = sys.argv[1:3]; N = int(sys.argv[3]) if len(sys.argv) > 3 else 10 ** 6; os.makedirs(W, exist_ok=True); n = 0
    fs = sorted(glob.glob(e + '/**/*.abc', recursive=True)) if os.path.isdir(e) else [l.strip() for l in open(e)]
    for f in fs:
        x = convertir(open(f, encoding='utf-8', errors='replace').read())
        if x and n < N: n += 1; open('%s/%s.musicxml' % (W, os.path.splitext(os.path.basename(f))[0]), 'w').write(x)
    print(n, 'melodías de', len(fs))
