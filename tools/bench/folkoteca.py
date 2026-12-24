"""Descarga una muestra de la Folkoteca Galega (folkotecagalega.gal, CC BY-NC 4.0, https://folkotecagalega.gal/licenza) para
bench_pdf.py: el PDF publicado de cada pieza de gaita gallega y su MusicXML. Sólo para medir en local: no se redistribuye.

Uso: python3 folkoteca.py CARPETA [PASO=4] [INICIO=0]     (una de cada PASO partituras; una petición cada vez, con pausa)
     python3 bench_pdf.py CARPETA N [carpeta_trabajo] [errores.json]
"""
import gzip, os, re, sys, time, urllib.request, zipfile
WEB = 'https://folkotecagalega.gal'

def baja(u):
    for espera in (2, 8, 0):
        try:
            with urllib.request.urlopen(u, timeout=40) as r: return r.read()
        except OSError:
            if not espera: raise
            time.sleep(espera)

if __name__ == '__main__':
    R = sys.argv[1]; paso = int(sys.argv[2]) if len(sys.argv) > 2 else 4; ini = int(sys.argv[3]) if len(sys.argv) > 3 else 0
    m = baja(WEB + '/sitemap1.xml.gz'); m = gzip.decompress(m) if m[:2] == b'\x1f\x8b' else m
    us = sorted(set(re.findall(r'<loc>([^<]*/pezas/[^/<]+/[^/<]+/[^/<]*partitura[^/<]*)</loc>', m.decode())))
    for u in us[ini::paso]:
        nom = '_'.join(u.split('/')[4:]); d = f'{R}/{nom}'
        if os.path.exists(f'{d}/{nom}.pdf'): continue
        try: x = baja(u + '/@@download/xml'); p = baja(u + '/@@display-file/pdf')
        except OSError as e: print(nom, e); continue
        if p[:4] != b'%PDF' or b'<score-partwise' not in x[:4000]: print(nom, 'sin PDF o sin MusicXML'); continue
        os.makedirs(d, exist_ok=True)
        with zipfile.ZipFile(f'{d}/{nom}.mxl', 'w', zipfile.ZIP_DEFLATED) as z: z.writestr('partitura.xml', x)
        open(f'{d}/{nom}.pdf', 'wb').write(p); time.sleep(.3)
