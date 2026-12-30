"""Banco de guitarra española y otra música escrita en LilyPond (Mutopia: Sor, Tárrega, Aguado, Giuliani...), con la
solución nota a nota: el propio LilyPond apunta en su SVG dónde pone cada cabeza, su altura en el pentagrama y lo que dura.

Uso: apt install lilypond; pip install cairosvg
     python3 bench_guitarra.py PIEZAS TRABAJO [salida.json] [N]     (PIEZAS: carpeta con .ly; V=1 enseña los fallos)
También sirve para música popular con nitomartinez/gaita, JamesBarwell/lilypond-folk-tunes y michalporeba/Ludogranie (GitHub):
los .ly que se compilan solos, todos en una carpeta (231 obras, 30.715 notas). No se suben: sólo se usan para medir.
PIEZAS tiene que ser un clon de Mutopia distinto del de bench_mutopia.py, que quita del suyo todo lo que no usa.
"""
import collections, glob, hashlib, json, os, re, struct, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
S = os.path.dirname(os.path.abspath(__file__))
BIN = S + '/coretest/target/release/coretest'
DPI = 200
TF = {2: 3/2, 3: 2/3, 4: 3/4, 5: 4/5, 6: 4/6, 7: 4/7, 9: 8/9, 34: 4/3, 46: 3/2, 53: 3/5, 56: 6/5, 21: 1/2, 76: 6/7}
HEAD = r'''
#(define (bench-mark kind)
  (lambda (grob)
    (let* ((ev (event-cause grob))
           (dur (and ev (ly:event-property ev 'duration)))
           (len (if (ly:duration? dur) (ly:moment-main (ly:duration-length dur)) 0))
           (grace (not (= 0 (ly:moment-grace (grob::when grob)))))
           (pos (ly:grob-property grob 'staff-position 0)))
      `((data-kind . ,(if grace "grace" kind))
        (data-len . ,(number->string (* 4.0 len)))
        (data-pos . ,(number->string pos))))))
\layout { \context { \Score
  \override NoteHead.output-attributes = #(bench-mark "note")
  \override Rest.output-attributes = #(bench-mark "rest") } }
'''


def name_of(p):
    parts = p.split('/ftp/')[-1].rsplit('.', 1)[0].split('/')
    return re.sub(r'[^\w-]+', '_', '_'.join(dict.fromkeys(parts)))[-80:] + '_' + hashlib.md5(p.encode()).hexdigest()[:4]


def render(p, work):
    """Graba la obra (una vez) y devuelve sus páginas: (png, solución)."""
    out = f'{work}/{name_of(p)}'
    if not os.path.exists(out + '.ok'):
        tmp = f'{work}/tmp_{name_of(p)}'
        os.makedirs(tmp, exist_ok=True)
        try:
            src = subprocess.run(['convert-ly', '-c', p], capture_output=True, timeout=60).stdout.decode('utf-8', 'replace')
            src = src or open(p, encoding='utf-8', errors='replace').read()
            # (la marca va detrás de \version y de las inclusiones, que pueden cambiar el tamaño por defecto)
            open(tmp + '/x.ly', 'w').write(src.replace('\\version', HEAD + '\n\\version', 1) if '\\version' in src else HEAD + src)
            subprocess.run(['lilypond', '-s', '-dbackend=svg', '-dno-point-and-click', '-I', os.path.dirname(p), '-o', tmp + '/x', tmp + '/x.ly'], capture_output=True, timeout=100)
            import cairosvg
            for k, svg in enumerate(sorted(glob.glob(tmp + '/x*.svg'), key=lambda s: (len(s), s))[:4]):
                pos = positions(open(svg, encoding='utf-8').read())
                if not pos:
                    continue
                cairosvg.svg2png(url=svg, write_to=f'{out}-{k + 1}.png', dpi=DPI, background_color='white')
                json.dump(pos, open(f'{out}-{k + 1}.json', 'w'))
        except Exception as e:
            print('sin grabar', p, repr(e)[:100], file=sys.stderr)
        subprocess.run(['rm', '-rf', tmp])
        open(out + '.ok', 'w').close()
    return sorted(glob.glob(glob.escape(out) + '-*.png'))


def positions(svg):
    """[clase, x, y, altura, duración] de cada cabeza y silencio, en píxeles."""
    box = re.search(r'width="([\d.]+)mm".*?viewBox="([-\d. ]+)"', svg, re.S)
    if not box:
        return []
    unit = float(box[1]) / 25.4 * DPI / float(box[2].split()[2])
    out = []
    for g in re.finditer(r'<g data-kind="(\w+)" data-len="([\d.]+)" data-pos="([-\d.]+)">(.*?)</g>', svg, re.S):
        at = re.search(r'translate\(([-\d.]+), ?([-\d.]+)\)', g[4])
        if at:
            out.append([g[1], float(at[1]) * unit, float(at[2]) * unit, round(float(g[3])) + 4, float(g[2])])
    return out


def value(n):
    b = (2 if n['stem'] else 8 if n['beams'] else 4) if n['hollow'] else [1, .5, .25, .125, .0625][min(max(n['beams'], 0), 4)]
    return b * (1.75 if n['dots'] >= 2 else 1.5 if n['dots'] else 1) * TF.get(n['tuplet'], 1)


def measure(png):
    c, bad = collections.Counter(), []
    try:
        j = json.loads(subprocess.run([BIN, png], capture_output=True, text=True, timeout=200).stdout)
    except Exception:
        return collections.Counter(fuera=1), []
    pos = json.load(open(png[:-4] + '.json'))
    if not j['staves']:
        c['sin_pentagramas'] += 1
        return c, []
    if max(p[1] for p in pos) > struct.unpack('>I', open(png, 'rb').read(20)[16:])[0]:  # (un sistema más ancho que la hoja)
        return collections.Counter(fuera=1), []
    sp = sorted(s['sp'] for s in j['staves'])[len(j['staves']) // 2]
    left = list(j['notes'])
    # (la referencia de una cabeza está en su borde izquierdo)
    heads = []
    for kind, x, y, step, length in pos:
        if kind == 'rest':
            continue
        # dos voces al unísono comparten cabeza: vale lo que dura cualquiera de las dos
        same = next((o for o in heads if o[0] == kind and abs(o[1] - x) < 2 and abs(o[2] - y) < 2), None)
        if same:
            same[3].add(length)
        else:
            heads.append((kind, x, y, {length}))
    for kind, x, y, lengths in heads:
        near = [n for n in left if abs(n['x'] - x - .6 * sp) < .9 * sp and abs(n['y'] - y) < .3 * sp]
        if kind == 'grace':
            left = [n for n in left if n not in near]
            continue
        c['notas'] += 1
        name = '|'.join(f'{v:.3g}' for v in sorted(lengths))
        if not near:
            c['perdidas'] += 1
            bad.append([png, f'perdida {name}', x, y])
            continue
        # al unísono, la de la misma duración
        off = lambda n: min(abs(value(n) - v) for v in lengths) > .02
        n = min(near, key=lambda n: (off(n), abs(n['x'] - x - .6 * sp)))
        left.remove(n)
        if off(n) and min(lengths) >= 1 and n['beams'] and not n['dots']:
            # una cabeza con dos plicas: la solución apunta el bajo y se ha leído el arpegio (se cuenta aparte)
            c['otra_voz'] += 1
        elif off(n):
            c['dur_mal'] += 1
            bad.append([png, f'{name}>{value(n):.3g}', x, y])
    c['sobrantes'] += len(left)
    bad += [[png, f'sobra {value(n):.3g}', n['x'], n['y']] for n in left]
    return c, bad


if __name__ == '__main__':
    src, work = sys.argv[1:3]
    os.makedirs(work, exist_ok=True)
    limit = int(sys.argv[4]) if len(sys.argv) > 4 else 10**6
    works = [p for p in sorted(glob.glob(src + '/**/*.ly', recursive=True)) if '\\score' in open(p, errors='replace').read()]
    works = works[::max(1, len(works) // limit)][:limit]
    total, errors = collections.Counter(), []
    with ThreadPoolExecutor(os.cpu_count()) as pool:
        pages = [p for own in pool.map(lambda p: render(p, work), works) for p in own]
        for png, (c, bad) in zip(pages, pool.map(measure, pages)):
            total.update(c)
            total['paginas'] += 1
            errors += bad
            if os.environ.get('V') and bad:
                print(os.path.basename(png), dict(c))
    print('más frecuentes:', collections.Counter(b[1] for b in errors).most_common(14))
    print('TOTAL guitarra', dict(total), len(works), 'obras')
    if len(sys.argv) > 3:
        json.dump(errors, open(sys.argv[3], 'w'))
