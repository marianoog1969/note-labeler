"""Pasa a LilyPond las partituras MusicXML de una carpeta, para medirlas con bench_guitarra.py: es el programa con el que están
hechas la Folkoteca y muchas ediciones libres, y reparte barras, plicas y ligaduras a su manera.

Uso: apt install lilypond; python3 xml2ly.py CARPETA N SALIDA     (DESDE=k empieza en otra obra; TAMANO=16 letra más pequeña)
     python3 bench_guitarra.py SALIDA TRABAJO [errores.json]
"""
import glob, os, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor


def convert(p, out):
    dest = '%s/%s.ly' % (out, re.sub(r'[^\w-]+', '_', os.path.splitext(os.path.basename(p))[0]))
    if os.path.exists(dest):
        return
    kind = ['-z'] if p.endswith('.mxl') else []
    try:
        r = subprocess.run(['musicxml2ly', *kind, '--no-page-layout', '-o', '-', p], capture_output=True, timeout=120)
    except subprocess.TimeoutExpired:
        return
    src = r.stdout.decode('utf-8', 'replace')
    if '\\score' not in src:
        print('sin convertir', p, file=sys.stderr)
        return
    size = os.environ.get('TAMANO')
    if size:
        src = src.replace('\\version', '#(set-global-staff-size %s)\n\\version' % size, 1)
    open(dest, 'w', encoding='utf-8').write(src)


if __name__ == '__main__':
    root, n, out = sys.argv[1], int(sys.argv[2]), sys.argv[3]
    os.makedirs(out, exist_ok=True)
    ps = sorted(f for e in ('mxl', 'musicxml', 'xml') for f in glob.glob(root + '/**/*.' + e, recursive=True))
    ps = ps[int(os.environ.get('DESDE', 0))::max(1, len(ps) // n)][:n]
    with ThreadPoolExecutor(os.cpu_count()) as pool:
        list(pool.map(lambda p: convert(p, out), ps))
    print(len(glob.glob(out + '/*.ly')), 'obras')
