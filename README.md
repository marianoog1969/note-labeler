# Note Labeler

Abre una partitura en PDF o en foto (JPG, PNG), detecta las notas y escribe su nombre (Do, Re, Mi…) debajo de cada una.
Tauri 2 + Rust + React/TypeScript. El PDF original no se modifica: se guarda una copia nueva.
Al arrancar muestra 3 segundos una pantalla de inicio con el lema «Tus partituras, nota a nota».

Además de rotular, lee el ritmo para reproducir la partitura y exportarla a MIDI, MusicXML, WAV y MP3:
figuras hasta la fusa, puntillos, silencios, tresillos y otros grupos, indicaciones de compás (también «C» y «¢»
y cambios a mitad de línea), repeticiones y casillas, y dos voces en un mismo pentagrama.

Manual de usuario: `public/manual.html` (español) y `public/manual.en.html` (inglés); también dentro de la aplicación, botón **Manual** o tecla F1. Se generan con `python3 tools/build_manual.py` a partir de `tools/manual/`.

## Compilar

```
npm install
npm run tauri build -- --no-bundle
```

El ejecutable queda en `src-tauri/target/release/`. Para desarrollo: `npm run tauri dev`.

## Uso

1. **Abrir** un PDF o una foto JPG o PNG (botón, arrastrándolo a la ventana o desde «Recientes»). Se analiza la página automáticamente.
2. En el panel izquierdo revisa la **armadura** y la **clave** (por defecto se leen solas en cada pentagrama, también armaduras con varios sostenidos; p. ej. «3 ♭ · Mi♭ M / Do m»), la notación
   (Do Re Mi o C D E), y el tamaño y color del texto. Los ajustes se recuerdan.
3. Revisa: los ♭ ♮ ♯ escritos delante de las notas se detectan solos y se marcan con un círculo naranja.
   Con **↑ ↓** saltas de una alteración a otra. Si alguna falla: clic en la nota (o en su nombre) y `B` bemol,
   `N` becuadro, `S` sostenido, `A` automático, `Supr` eliminar. «+» añade una nota que no se haya detectado.
4. **Exportar PDF** guarda una copia con los nombres (todas las páginas).

`Ctrl+Z` / `Ctrl+Y` deshacen y rehacen. `Ctrl + rueda` hace zoom. `?` muestra todos los atajos.
`F` abre el **atril**: la partitura a pantalla completa, que pasa de página sola al reproducir. Las correcciones se guardan solas y vuelven al abrir la misma partitura.
Una alteración puesta a mano se arrastra hasta la siguiente barra de compás a las notas de la misma altura
(como en una partitura). Las notas sin marcar usan la armadura.

## Música gallega

El botón **Música gallega** busca entre las 1.502 partituras de la [Folkoteca Galega](https://folkotecagalega.gal). 50 van
incluidas; las demás se descargan de su web al abrirlas y quedan en `Documentos/Note Labeler/Folkoteca Galega`.

Las partituras no son de este proyecto: tienen [licencia CC BY-NC 4.0](https://folkotecagalega.gal/licenza), que obliga a
citar la procedencia con enlace y no permite venderlas ni meterlas en un producto de pago. Por eso la aplicación tiene que seguir
siendo gratuita mientras las incluya. El catálogo se actualiza con `python3 tools/folkoteca_catalogo.py`.

## Cómo funciona

- `src-tauri/src/detect.rs`: localiza los pentagramas (5 líneas equidistantes), aísla las cabezas de nota con una
  apertura morfológica elíptica, exige plica para descartar restos de barras, y convierte la altura en nota. También
  detecta las barras de compás, las indicaciones de compás, los signos ♭ ♮ ♯ (por el número y la posición de sus plicas),
  las figuras (barras y corchetes hasta la fusa), los tresillos y las dos voces de un pentagrama. Acordes en columna: se apilan.
- `tools/bench/`: bancos de prueba con solución conocida (verovio, LilyPond, abcm2ps, Mutopia, gaitas, tresillos,
  líneas adicionales, compases, dos voces) para medir cada cambio del detector.
- `src-tauri/src/export.rs` (lopdf): añade un flujo de contenido al final de cada página con Helvetica-Bold; las
  alteraciones se dibujan como trazos vectoriales.
- `src-tauri/src/folkoteca.rs` y `src/Folkoteca.tsx`: buscador de música gallega, partituras incluidas y descargas.
- `src-tauri/src/source.rs`: convierte las fotos en un PDF de una página; `src-tauri/src/autosave.rs` y `src/autosave.ts`: autoguardado.
- `src/names.ts`: armadura, clave, arrastre de alteraciones y etiquetas.

## Versiones

PATCH para errores, MINOR para mejoras y MAJOR cada 10 MINOR. Ver `CHANGELOG.md`.

## Idioma

La interfaz está en inglés y en español (botón EN/ES de la cabecera; por defecto, el idioma del sistema). Los textos están en `src/i18n.ts`.

## Límites

- La **clave** (Sol / Fa en 4.ª) y la **armadura** se detectan solas en cada pentagrama; puedes forzarlas en el panel izquierdo. Las claves de Do y los cambios a mitad de pentagrama no se reconocen. Los ajustes se recuerdan entre sesiones.
- Las alteraciones se leen de la imagen: becuadros y sostenidos están comprobados con una partitura real
  (17 de 17, sin falsos positivos); los bemoles accidentales, no se han podido probar todavía.
- Las notas huecas (blancas y redondas) se detectan con menos fiabilidad que las negras; añade las que falten con «+ Añadir nota».
- La lectura del ritmo no es perfecta: los compases que no suman se marcan en ámbar para revisarlos.
- Los escaneos y las fotos muy borrosos no se leen bien. Una página tumbada se gira con el botón de la barra flotante. Las fotos HEIC hay que guardarlas antes como JPG.
- Pensado para PDF vectoriales exportados desde un editor (Finale, MuseScore, Sibelius…).
