#!/bin/sh
# Descarga bancos de partituras con licencia libre (clon parcial desde GitHub) en la carpeta indicada.
# Después: CORPUS=dir:CARPETA/lieder python3 bench.py 30 38   (la 1.ª parte de cada obra, compases 1-16)
#   lieder     OpenScore Lieder (CC0), MusicXML comprimido: la voz, con letra dentro y fuera del pentagrama
#   cuartetos  OpenScore String Quartets (CC0): violín 1
#   joplin     Craig Sapp, Scott Joplin en Humdrum (CC BY-NC-SA 4.0): mano derecha, acordes y síncopas
#   mozart     Craig Sapp, sonatas para piano de Mozart en Humdrum (CC BY-NC-SA 4.0): mano derecha
#   violin     lorddev/fiddle-tunes (GPL-3): 50 melodías tradicionales irlandesas en MusicXML
#   gallego    hromerovelo/folkroot (BSD-2): 300 melodías gallegas en MusicXML, para bench_pos.py
# Descartados: DCML (sólo .mscx, haría falta MuseScore), beethoven-piano-sonatas y chopin-preludes (sin licencia),
# TheSession (su licencia prohíbe usarlo con IA).
set -e
D=${1:-bancos}; mkdir -p "$D"; cd "$D"
get() {  # nombre repo patrón
  [ -d "$1" ] && return
  git clone -q --depth 1 --filter=blob:none --sparse "https://github.com/$2" "$1"
  git -C "$1" sparse-checkout set --no-cone "$3" '/LICENSE*' '/README*'
}
get lieder OpenScore/Lieder '*.mxl'
get cuartetos OpenScore/StringQuartets '*.mxl'
get joplin craigsapp/joplin '*.krn'
get mozart craigsapp/mozart-piano-sonatas '*.krn'
get violin lorddev/fiddle-tunes '*.musicxml'
get gallego hromerovelo/folkroot 'folkroot/data/origin/musicxml_gal_dataset/*.musicxml'
for d in lieder cuartetos joplin mozart violin gallego; do echo "$d: $(find $d -name '*.mxl' -o -name '*.krn' -o -name '*.musicxml' | wc -l) obras"; done
