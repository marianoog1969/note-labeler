#!/usr/bin/env python3
"""Genera el catálogo de «Música gallega» a partir de la web de la Folkoteca Galega (https://folkotecagalega.gal).

  src/folkoteca.json                 ficha de cada partitura (título, tipo, autor, lugar...), sin las partituras
  src-tauri/resources/folkoteca.zip  PDF de las de INCLUIDAS, tal como los publica la web, para usarlas sin internet

Las partituras son de la Folkoteca Galega, con licencia CC BY-NC 4.0 (https://folkotecagalega.gal/licenza): hay que citar la
procedencia con enlace y no se pueden vender ni meter en productos de pago. Cada PDF lleva ya esa cita al pie.

Uso: python3 tools/folkoteca_catalogo.py [--solo-catalogo]     (un par de minutos; pocas peticiones a la vez)
"""
import collections, json, os, re, sys, time, unicodedata, urllib.request, zipfile
from concurrent.futures import ThreadPoolExecutor

WEB = 'https://folkotecagalega.gal'
RAIZ = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JSON = os.path.join(RAIZ, 'src', 'folkoteca.json')
ZIP = os.path.join(RAIZ, 'src-tauri', 'resources', 'folkoteca.zip')
LOTE = 100

TIPOS = {
    'alalas': 'Alalás', 'alboradas': 'Alboradas', 'cantares': 'Cantares', 'danzas': 'Danzas', 'exercicios': 'Exercicios',
    'fandangos': 'Fandangos', 'foliadas': 'Foliadas', 'foxtrot': 'Foxtrot', 'golpes': 'Golpes', 'jotas': 'Jotas',
    'marchas': 'Marchas', 'mazurcas': 'Mazurcas', 'misc': 'Outras', 'muineiras': 'Muiñeiras', 'pandeiradas': 'Pandeiradas',
    'panxolinas': 'Panxoliñas', 'pasacorredoiras': 'Pasacorredoiras', 'pasodobles': 'Pasodobles', 'polca': 'Polcas',
    'preludios': 'Preludios', 'relixiosas': 'Relixiosas', 'romances': 'Romances', 'rumbas': 'Rumbas', 'valses': 'Valses',
}

# Piezas tradicionales, sin autor ni arreglista en la ficha, y el himno de Pascual Veiga (1842-1906). Medidas con
# bench_pdf.py: el detector lee bien 6.345 de sus 6.347 notas (faltan dos en el himno).
INCLUIDAS = """
alalas/alala-das-marinas/alala-das-marinas-partitura
alalas/alala-de-carballo/alala-de-carballo-partitura
alalas/alala-de-ourense/alala-de-ourense-partitura
alboradas/alborada-anterga-de-ourense/alborada-anterga-de-ourense-partitura
alboradas/alborada-anterga-de-ourense/alborada-de-rosalia-partitura
alboradas/alborada-da-ulla/alborada-da-ulla-partitura
alboradas/alborada-de-santiago/alborada-de-santiago-partitura
cantares/canto-de-berce/canto-de-berce-partitura
cantares/si-vas-o-san-benitino/si-vas-o-san-benitino-partitura
danzas/danza-de-darbo/danza-de-darbo-partitura
danzas/danza-de-ribadavia/danza-de-ribadavia-partitura
danzas/danza-do-lino/danza-do-lino-partitura
fandangos/fandango-de-pontevedra-1/fandango-de-pontevedra-partitura
foliadas/foliada-da-ulla/foliada-da-ulla-partitura
foliadas/foliada-de-elvina/foliada-de-elvina-partitura
foliadas/foliada-de-pontevedra/foliada-de-pontevedra-partitura
foliadas/foliada-de-san-benito-de-lerez/foliada-de-san-benito-de-lerez-partitura
foliadas/foliada-de-tenorio/foliada-de-tenorio-partitura
foliadas/foliada-do-mino/foliada-do-mino-partitura
golpes/golpe-de-san-isidro-de-montes/golpe-de-san-isidro-de-montes-partitura
jotas/jota-da-fonsagrada/jota-da-fonsagrada-partitura
jotas/jota-de-malpica/jota-de-malpica-partitura
jotas/jota-de-pontevedra-1/jota-de-pontevedra-partitura
marchas/himno-galego/himno-galego-partitura
marchas/marcha-do-entrelazado-de-allariz/marcha-do-entrelazado-de-allariz-partitura
marchas/marcha-procesional-de-corpus/marcha-procesional-de-corpus-partitura
mazurcas/mazurca-de-bustelo/mazurca-de-bustelo-partitura
muineiras/carballesas/carballesa-do-carballino/carballesa-do-carballino-partitura
muineiras/muineira-da-fonsagrada-2/muineira-da-fonsagrada-partitura
muineiras/muineira-de-cangas/muineira-de-cangas-partitura
muineiras/muineira-de-lugo/muineira-de-lugo-partitura
muineiras/muineira-de-melide/muineira-de-melide-partitura
muineiras/muineira-do-morrazo/muineira-do-morrazo-partitura
muineiras/muineira-dos-sete-estalos/muineira-dos-sete-estalos-partitura
muineiras/muineira-vella/muineira-vella-partitura
muineiras/redondas/redonda-de-bande/redonda-de-bande-partitura
panxolinas/aguinaldo-de-melide/aguinaldo-de-melide-partitura
panxolinas/as-madamas/as-madamas-partitura
pasacorredoiras/pasacorredoiras-de-ponteareas/pasacorredoiras-de-ponteareas-partitura
pasacorredoiras/pasacorredoiras-do-condado/pasacorredoiras-do-condado-partitura
pasodobles/a-saia-da-carolina/a-saia-da-carolina-partitura
pasodobles/pasodoble-das-marinas/pasodoble-das-marinas-partitura
pasodobles/pasodoble-requinteado/pasodoble-requinteado-partitura
polca/polca-de-riotorto/polca-de-riotorto-partitura
romances/maria-a-cancelina/maria-a-cancelina-partitura
rumbas/rumba-da-carcacia/rumba-da-carcacia-partitura
valses/catro-vellos-marineiros/catro-vellos-marineiros-partitura
valses/valse-da-fonsagrada/valse-da-fonsagrada-partitura
valses/valse-de-taramundi/valse-de-taramundi-partitura
valses/veno-da-virxe-da-barca/veno-da-virxe-da-barca-partitura
""".split()


def baja(url, json_=False):
    cab = {'User-Agent': 'note-labeler-catalogo'}
    if json_: cab['Accept'] = 'application/json'
    for espera in (3, 10, 0):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=cab), timeout=100) as r: d = r.read()
            return json.loads(d) if json_ else d
        except OSError:
            if not espera: raise
            time.sleep(espera)


def lista(tipo):
    """Todas las fichas completas de un tipo de contenido de la web."""
    q = f'{WEB}/++api++/@search?portal_type=folkotecagalega.content.{tipo}&sort_on=path&fullobjects=1&b_size={LOTE}&b_start='
    primera = baja(q + '0', True)
    with ThreadPoolExecutor(3) as ex:
        resto = list(ex.map(lambda i: baja(q + str(i), True)['items'], range(LOTE, primera['items_total'], LOTE)))
    fichas = primera['items'] + [x for l in resto for x in l]
    assert len(fichas) == primera['items_total'], f"{tipo}: {len(fichas)} de {primera['items_total']}"
    return fichas


def limpia(t):
    return re.sub(r'\s+', ' ', unicodedata.normalize('NFC', t or '')).strip(' .')


def personas(l):
    return ', '.join(limpia(x['title']) for x in l or [])


def nombre_fichero(t):
    """Título válido como nombre de fichero en Windows, macOS y Linux (lo vuelve a comprobar folkoteca.rs)."""
    return re.sub(r'\s+', ' ', re.sub(r'[<>:"/\\|?*¿¡!\x00-\x1f]', '', t)).strip(' .')


def catalogo(partituras, piezas):
    piezas = {p['@id']: p for p in piezas}
    filas = []
    for x in sorted(partituras, key=lambda x: (x['created'], x['@id'])):
        if not x.get('pdf'): continue
        id_ = x['@id'].split('/pezas/', 1)[1]
        pieza = piezas.get(x['@id'].rsplit('/', 1)[0], {})
        titulo = limpia(re.sub(r'\s+-\s+Partitura\s*$', '', x['title']))
        otros = [limpia(pieza.get('title'))] + [limpia(n) for l in pieza.get('nomesalternativos') or [] for n in l.split('|')]
        fila = {
            'id': id_, 'title': titulo, 'type': TIPOS[id_.split('/')[0]],
            'author': personas(pieza.get('autor')), 'arranger': personas(x.get('arreglista')),
            'source': personas(x.get('informante')) or personas(x.get('interprete')),
            'place': limpia(x.get('lugar') or pieza.get('lugarcomposicion')),
            'book': limpia((x.get('libro') or {}).get('title')),
            'alt': ' · '.join(dict.fromkeys(o for o in otros if o and o.lower() != titulo.lower())),
            'kb': round(x['pdf']['size'] / 1024),
        }
        if id_ in INCLUIDAS: fila['offline'] = 1
        filas.append({k: v for k, v in fila.items() if v})
    # Hay 34 «Alalá» o 9 «Muiñeira de Poio»: se numeran para distinguirlas en la lista y en el disco.
    grupos = collections.defaultdict(list)
    for f in filas: grupos[f['type'], nombre_fichero(f['title']).lower()].append(f)
    usados = set()
    for g in grupos.values():
        for n, f in enumerate(g, 1):
            if len(g) > 1: f['title'] += f' ({n})'
            f['file'] = nombre_fichero(f['title']) + '.pdf'
            clave = (f['type'], f['file'].lower())
            assert clave not in usados, clave
            usados.add(clave)
    return sorted(filas, key=lambda f: (orden(f['title']), f['type'], f['id']))


def orden(t):
    """Orden alfabético sin tildes y con los números en su sitio (2 antes que 10)."""
    s = unicodedata.normalize('NFD', t.lower())
    s = ''.join(c for c in s if c.isalnum() or c == ' ').strip()
    return [(0, int(p), '') if p.isdigit() else (1, 0, p) for p in re.split(r'(\d+)', s) if p]


def escribe_zip():
    def pdf(id_):
        d = baja(f'{WEB}/pezas/{id_}/@@download/pdf')
        assert d[:4] == b'%PDF', id_
        return id_, d
    with ThreadPoolExecutor(3) as ex: pdfs = sorted(ex.map(pdf, INCLUIDAS))
    os.makedirs(os.path.dirname(ZIP), exist_ok=True)
    with zipfile.ZipFile(ZIP, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        def mete(nombre, datos):
            i = zipfile.ZipInfo(nombre, (2026, 1, 1, 0, 0, 0)); i.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(i, datos)
        mete('LICENSE.txt', 'Partituras de la Folkoteca Galega (https://folkotecagalega.gal), sin cambios.\n'
             'Licencia Creative Commons Reconocimiento-NoComercial 4.0 Internacional (CC BY-NC 4.0):\n'
             'https://creativecommons.org/licenses/by-nc/4.0/ · https://folkotecagalega.gal/licenza\n')
        for id_, d in pdfs: mete(id_ + '.pdf', d)
    print(f'{ZIP}: {len(pdfs)} partituras, {os.path.getsize(ZIP) / 1e6:.1f} MB')


if __name__ == '__main__':
    filas = catalogo(lista('partitura'), lista('peza'))
    faltan = set(INCLUIDAS) - {f['id'] for f in filas}
    assert not faltan, f'ya no están en la web: {faltan}'
    with open(JSON, 'w', encoding='utf-8') as s:
        s.write('[\n' + ',\n'.join(json.dumps(f, ensure_ascii=False, separators=(',', ':')) for f in filas) + '\n]\n')
    print(f'{JSON}: {len(filas)} partituras')
    if '--solo-catalogo' not in sys.argv: escribe_zip()
