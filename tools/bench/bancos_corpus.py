"""Bancos para bench_pos.py hechos con el corpus de music21 (dominio público) y, si se da, con la Folkoteca Galega.

Uso: python3 bancos_corpus.py CARPETA [carpeta_folkoteca]   ->   CARPETA/{dosvoces|duos|antigua|camara|coral|melodias|gaita2}
  dosvoces  corales de Bach en dos pentagramas, con dos voces en cada uno (soprano y contralto, tenor y bajo)
  duos      dos partes de obras antiguas (trecento, Palestrina, Monteverdi) juntas en un solo pentagrama, cada una con su voz
  gaita2    piezas de la Folkoteca a dos gaitas, juntas en un solo pentagrama (CC BY-NC 4.0: sólo en local)
  antigua   trecento y madrigales de Monteverdi tal como están
  camara    Beethoven, Haydn, Mozart, Schumann, Schubert, Händel, Verdi, Chopin...
  coral     corales de Bach a cuatro pentagramas
  melodias  Essen, Nottingham, O'Neill's, Aird's: melodías populares sueltas pasadas de ABC a MusicXML
"""
import copy, glob, multiprocessing, os, shutil, sys, warnings
warnings.filterwarnings('ignore')
import music21
from music21 import clef, converter, layout, metadata, stream

C = os.path.join(os.path.dirname(music21.__file__), 'corpus')
busca = lambda *q: sorted(p for d in q for e in ('xml', 'mxl', 'krn', 'musicxml') for p in glob.glob(f'{C}/{d}/**/*.{e}', recursive=True))
cada = lambda l, n: l[::max(1, len(l) // n)][:n]

def juntar(a, b, bajo=False):
    """Un pentagrama con la parte `a` en la voz de arriba (plicas arriba) y la `b` en la de abajo."""
    out = stream.Part(); ma, mb = list(a.getElementsByClass(stream.Measure)), list(b.getElementsByClass(stream.Measure))
    if not ma or len(ma) != len(mb): raise ValueError('compases distintos')
    for k, (x, y) in enumerate(zip(ma, mb)):
        if abs(x.duration.quarterLength - y.duration.quarterLength) > 1e-6: raise ValueError('compases que no casan')
        m = stream.Measure(number=x.number)
        if k == 0: m.insert(0, clef.BassClef() if bajo else clef.TrebleClef())
        for cl in ('KeySignature', 'TimeSignature'):
            for e in x.getElementsByClass(cl): m.insert(e.offset, copy.deepcopy(e))
        for v, (o, dir) in enumerate(((x, 'up'), (y, 'down'))):
            voz = stream.Voice(id=str(v + 1))
            for e in o.flatten().notesAndRests:
                e = copy.deepcopy(e); e.lyrics = []; e.expressions = []; e.articulations = []
                if e.isNote: e.stemDirection = dir
                voz.insert(e.offset, e)
            m.insert(0, voz)
        out.append(m)
    return out

def hacer(t):
    tipo, p, q = t
    if os.path.exists(q): return 1
    try:
        if tipo == 'copia': shutil.copy(p, q); return 1
        ps = list(converter.parse(p).parts); s = stream.Score()
        if tipo == 'dosvoces': s.insert(0, juntar(ps[0], ps[1])); s.insert(0, juntar(ps[2], ps[3], True)); s.insert(0, layout.StaffGroup(list(s.parts), symbol='brace'))
        else: s.insert(0, juntar(ps[0], ps[1]))
        s.insert(0, metadata.Metadata(title=os.path.basename(p).split('.')[0]))
        s.write('musicxml', q)
        return 1
    except Exception as e: return f'{os.path.basename(p)}: {type(e).__name__} {str(e)[:60]}'

def abc(t):
    p, W, n = t
    try:
        o = converter.parse(p); l = list(o.scores) if hasattr(o, 'scores') and o.scores else [o]
    except Exception as e: return f'{os.path.basename(p)}: {e}'[:80]
    k = 0
    for i, s in enumerate(cada(l, n)):
        q = f'{W}/melodias/{os.path.basename(p)[:-4]}_{i}.musicxml'
        try:
            if not os.path.exists(q): s.write('musicxml', q)
            k += 1
        except Exception: pass
    return k

if __name__ == '__main__':
    W = os.path.abspath(sys.argv[1]); F = sys.argv[2] if len(sys.argv) > 2 else None
    for d in 'dosvoces duos gaita2 antigua camara coral melodias'.split(): os.makedirs(f'{W}/{d}', exist_ok=True)
    T = []
    nom = lambda p, d, e='.musicxml': f'{W}/{d}/' + os.path.basename(os.path.dirname(p))[:12] + '-' + os.path.basename(p).split('.')[0] + e
    bach = [p for p in busca('bach') if os.path.basename(p).startswith('bwv')]
    T += [('dosvoces', p, nom(p, 'dosvoces')) for p in cada(bach, 90)]
    T += [('duos', p, nom(p, 'duos')) for p in cada(busca('trecento'), 40) + cada(busca('palestrina'), 40) + cada(busca('monteverdi'), 20)]
    ext = lambda p: '.' + p.rsplit('.', 1)[1]
    T += [('copia', p, nom(p, 'coral', ext(p))) for p in cada(bach[1:], 40)]
    T += [('copia', p, nom(p, 'antigua', ext(p))) for p in cada(busca('trecento'), 40) + cada(busca('monteverdi'), 20) + cada(busca('palestrina'), 20)]
    T += [('copia', p, nom(p, 'camara', ext(p))) for p in busca(*'beethoven haydn mozart schumann_robert schumann_clara corelli schubert handel verdi chopin weber webern schoenberg cpebach beach lusitano luca ciconia johnson_j_r liliuokalani leadSheet'.split())]
    if F: T += [('gaita2', p, f'{W}/gaita2/' + os.path.basename(p)[:-4] + '.musicxml') for p in sorted(glob.glob(F + '/**/*.mxl', recursive=True))]
    A = [(p, W, 25) for d in ('essenFolksong', 'nottingham-dataset', 'oneills1850', 'airdsAirs') for p in cada(sorted(glob.glob(f'{C}/{d}/*.abc')), 5)]
    with multiprocessing.Pool() as pool:
        R = pool.map(hacer, T, 4); print('piezas', sum(r == 1 for r in R), 'fallan', [r for r in R if r != 1][:12], len([r for r in R if r != 1]))
        print('melodías', pool.map(abc, A, 1))
    for d in sorted(os.listdir(W)): print(d, len(os.listdir(f'{W}/{d}')))
