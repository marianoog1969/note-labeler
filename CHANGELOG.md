# Changelog

Versionado: **PATCH** (0.0.x) para corrección de errores, **MINOR** (0.x.0) para mejoras
y **MAJOR** (x.0.0) cada 10 MINOR. Ejemplo: 0.9.2 → 0.10.0 se escribe como 1.0.0.

## Sin publicar
- Escaneos de ediciones antiguas y fotos de verdad: la clave y la armadura se reconocen por su dibujo. Antes fallaba más o menos una clave de cada cinco, y con ella el nombre de todas las notas de la línea.
- Los escaneos en blanco y negro que ya estaban derechos se trataban como páginas limpias; ahora se leen como escaneos. Y el papel gris con un margen blanco alrededor se aclara, en vez de llenarse de blancas falsas.
- Notas lejos del pentagrama en ediciones antiguas: se cuentan las líneas adicionales que se ven, porque el grabador no las ponía siempre a la misma distancia. Acordes de cabezas altas, que se leían con una nota de más o de menos.
- Semicorcheas cuya plica no llega a la barra de fuera, y barras muy gruesas que se contaban dobles.
- Libros antiguos escaneados: las semicorcheas cuya plica pasa de la barra de fuera hasta la línea siguiente ya no se leen como corcheas (la barra de dentro se tomaba por una ligadura).
- Piano: la palabra «Ped.» y su asterisco, encima de las plicas, ya no cambian la figura de las notas.
- Tresillos sin su «3» en páginas con pocos compases, y en acordes con dos cabezas pegadas.
- Las fotos con mucho fondo se leen en la mitad de tiempo, y las páginas grandes reparten el trabajo entre los núcleos del procesador.
- Fotos y escaneos: cuatro modelos pequeños, aprendidos de escaneos de dominio público y que van dentro del programa, repasan lo que leen las reglas: las barras y corchetes de cada nota, las cabezas de cada acorde, los puntillos y los silencios. Se pierden y sobran muchas menos notas, y aparecen los silencios que faltaban, también los de la segunda voz. En las páginas limpias no intervienen.
- Corcheas y semicorcheas sueltas de corchete fino, que en las fotos salían como negras.
- Banco nuevo `bench_fotos.py`: fotos hechas con el móvil y escaneos de verdad, con su solución (sheet-music-photos y OLiMPiC).

## 3.6.0
- Fotos de partituras: ya no se pierden las blancas que tienen una línea en medio (sobre todo el do grave de la gaita, con su línea adicional, en que acaban muchas piezas) ni las redondas, cuando el desenfoque engorda los trazos y parte el hueco en dos mitades pequeñas.
- Banco nuevo `gaita2xml.py`: melodías de gaita escocesa con sus adornos, de ABC a MusicXML, para grabarlas con MuseScore (también como escaneo o foto).
- Marchas procesionales gallegas en 6/8: tres semicorcheas con «3» y una corchea, o cuatro o cinco semicorcheas con su cifra, llenan una parte de negra con puntillo. Hasta ahora se acortaban como un tresillo corriente. Hay dos grupos nuevos, también para elegirlos a mano, en la reproducción y en el MusicXML: 3:4 y 4:6.
- La cifra de un grupo se lee también cuando queda alta sobre la barra, cuando un adorno delante la descentra y cuando tiene un texto cerca; y una entrada en 6/8 antes de un pasodoble en 2/4 ya no se llena de tresillos.
- Banco nuevo `bench_grupos.py`: marchas y pasodobles inventados con esos grupos, dibujados con LilyPond y abcm2ps.
- Nuevo: **semifusas** (cuatro barras o corchetes): se leen en la partitura, se eligen a mano, suenan y van al MusicXML.
- Repeticiones falsas: los dos puntillos de un acorde, un becuadro o un silencio junto a una barra de compás sencilla se tomaban por los dos puntos de una repetición, y al reproducir se repetía sin deber.
- Claves de do en 1.ª, 2.ª y 5.ª línea y de fa en 3.ª, como en la música antigua, y claves de do o de fa a mitad de línea que dejaban una blanca falsa dentro.
- Piano: tresillos que ya no llevan escrito el «3» o que pasan de una mano a otra bajo la misma barra (Claro de luna de Beethoven), cuatrillos con el «4» sin corchete, grupos de 5 a dos voces y de 15 notas, acordes de las dos manos con una sola plica, y barras de la otra mano que pasan cerca y se contaban como propias.
- Digitación de piano: el «3» de un dedo ya no hace un tresillo.
- Notas a más de seis espacios del pentagrama, con muchas líneas adicionales.
- Dos gaitas en un pentagrama: el «3» impreso entre dos líneas se da a la que le corresponde, por lo que dura el compás. El «3» de un grupo agudo de la línea de abajo ya no hace tresillos arriba, y el puntillo que comparten dos voces a distancia de tercera cuenta para las dos.
- Puntillos en acordes junto a la barra de compás, doble puntillo, y puntillos de silencio que eran el picado de la nota siguiente.
- Ligaduras que cruzan las barras o bajan junto a la plica y se contaban como otra barra o como un corchete; la «s» de «sf» leída como un 3.
- La misma página se lee siempre igual: en alguna con el «3» tapado por una ligadura, un tresillo aparecía unas veces sí y otras no.
- Gaitas a dúo: las blancas de las dos voces a distancia de tercera ya no se pierden en las tipografías de trazo gordo ni aparece una blanca falsa entre ellas, y el puntillo pegado al arranque de una ligadura o compartido por las dos voces cuenta.
- PDF reales: trémolos de tres barras que salían como corcheas, semicorcheas que salían como fusas, puntillos de negra junto a una ligadura, el «3» de un título («Mazurka 3») que hacía un tresillo, y blancas falsas en el 4 del compás escrito a mano, en las letras de ensayo y entre un corchete y un silencio.
- Gaitas a dúo: se leen las cabezas que caen encima de la barra de la otra voz, y la barra tapada por una cabeza se cuenta bien.
- Acordes muy abiertos (octavas bajo el pentagrama, arpegios con un solo corchete): las líneas adicionales y las demás cabezas ya no se cuentan como barras. Puntillo de una blanca o de un acorde tapado por el arranque de su ligadura.
- La plica de una blanca que cruza todo el pentagrama ya no se toma por una barra de compás.
- Tresillos sobrentendidos: no se inventan cuando la otra voz lleva a la vez las mismas figuras sin serlo, y se aplican a las dos voces cuando las dos los llevan.
- Dos voces y acordes: alteraciones pegadas a una barra de compás o escondidas detrás de la cabeza de la otra voz, puntillos tapados por esa cabeza o por un cruce de ligaduras, y bemoles falsos que eran el corchete de la nota de al lado.
- Blancas entre dos ligaduras y blancas en tercera de la letra de estilo manuscrito, que se perdían; y su bemol, que salía como becuadro.
- Cambio de compás a mitad de la pieza, con su clave detrás o con la nota pegada: ya no salen notas falsas dentro de la clave o de las cifras, ni una alteración falsa en la nota que sigue.
- Rumbas y muiñeiras: las parejas de semicorcheas con las barras muy inclinadas ya no se leen como corcheas. Alalás y cantos: las cifras «3» y «6» finas en cursiva, y el «3» pegado a la letra de la canción, hacen su grupo.
- Letra manuscrita: sostenidos y becuadros altos que tocan una ligadura, una barra o la nota de al lado, corcheas de acordes que salían como semicorcheas, y notas falsas dentro de un sostenido, junto a un silencio o en un compás de 4/4.
- Doble puntillo con los dos puntos pegados, cuadradas que parecían un sostenido, y blanca falsa en la panza de un bemol pegado a su nota.
- Dos voces casi pegadas en la misma columna: la nota de una ya no toma la plica de la otra, y las corcheas dejan de leerse como negras.
- Dosillos con el «2» algo lejos de una barra inclinada, redobles de tres rayas en corcheas con barra, y la vocal unida con un arquito en la letra de la canción («ta‿a»), que se leía como un 6 o un 3.
- Letra manuscrita: el corchete de una corchea sobre una línea contado dos veces, el bemol que toca una barra contado como otra barra, y el doble puntillo.
- Parejas cortas de semicorchea y corchea con puntillo, como las de las muiñeiras, con la barra muy inclinada: la corchea ya no se lee como negra.
- Ligaduras largas de fraseo: ya no se toman por un corchete cuando cruzan la punta de una plica, ni por una segunda barra cuando pasan junto a la primera, y no tapan el «3» de un tresillo ni un cambio de compás.
- Dos voces: la blanca que cae junto a la barra de la otra voz ya no se pierde, y la corchea cuya barra toca la otra cabeza ya no se lee como semicorchea.
- El «3» de un tresillo tapado en parte por una ligadura, y los trémolos entre dos notas dibujados dentro del pentagrama.
- Puntillos medio tapados por el arranque de una ligadura, en la voz de abajo o en ligaduras cortas, y los dos puntillos de una blanca pegados a la suya.
- Dos voces en la misma nota, una al lado de la otra, con los dos puntillos en columna: los dos cuentan. En un acorde, la nota con el puntillo tapado por su ligadura también lo toma.
- Letra manuscrita: los acordes de corchea ya no se leen como semicorcheas, y las fusas sueltas se leen con sus tres corchetes.
- Dos ligaduras que se cruzan ya no se toman por el «3» de un tresillo.
- Nuevo: **trémolo entre dos notas** (dos blancas o dos negras unidas por barras sueltas, como en los cuartetos de cuerda). Cada nota cuenta la mitad de lo que está escrito; se lee en la partitura y también se pone a mano.
- Nuevo: **cuadradas** (el doble de una redonda, con uno o dos palos a cada lado), como en la música antigua y los corales: se leen solas o en acorde, se eligen a mano, suenan y van al MusicXML.
- Piano: tresillos con la barra entre las dos manos y el «3» escrito en cualquiera de los dos pentagramas, y «3» en cursiva pegado al centro de su barra aunque tenga una palabra al lado.
- Sostenidos, bemoles y becuadros entre paréntesis junto a una ligadura o a una plica: ya no se pierden, ni el bemol sale como becuadro, ni aparece una blanca falsa dentro del signo.
- Grupos de una sola nota: un «3» o un «4» con el corchete muy corto, o un «3» justo sobre una negra con puntillo (pasodoble «Arxentino»). Cuatrillos con corchete de figuras distintas (dos corcheas y una negra).
- Letra manuscrita: las blancas de los acordes apretados ya no se pierden, y se leen los sostenidos, bemoles y becuadros que se tocan entre sí o con una barra.
- Dosillos de una corchea y dos semicorcheas, tresillos de corchea y negra con el «3» sin corchete, y seisillos con el corchete inclinado.
- Notas sueltas con rayas de redoble en la plica: las rayas ya no se cuentan como corchetes.
- Dos voces en las mismas cabezas: los quintillos se leen (pasodoble «Déixame subir») y el silencio impreso una vez para cada voz cuenta una sola.
- Acordes con dos notas pegadas: la que queda al otro lado de la plica ya no pierde su corchete. Puntillos en columna algo separados de sus notas.
- Mordentes tachados: ya no salen como un bemol de la nota siguiente.
- Dos voces: el puntillo que comparten dos notas a distancia de tercera también vale si la siguiente es una sola cabeza, se lee el que tapa a medias una barra o una ligadura, y ya no se pierden las cabezas impresas encima de la barra de la otra voz.
- Sostenidos, bemoles y becuadros entre paréntesis que las líneas del pentagrama parten o pegan entre sí, sobre todo en letra manuscrita, y varios signos en columna delante de un acorde.
- El «3» de un tresillo cruzado por una ligadura muy inclinada, o por una que además toca su corchete, y los tresillos de semicorcheas unidos por la barra a una corchea.
- Trémolos entre dos blancas con una sola raya, con las rayas lejos de las plicas o tapadas por una ligadura: cada nota contaba el doble.
- Signos falsos: el becuadro de una nota de adorno o un silencio de semicorchea manuscrito leídos como un sostenido, y el bemol cruzado por una ligadura leído como una blanca. La clave de sol manuscrita en mitad de una línea ya no deja dos notas falsas.
- Sostenidos tocados por una ligadura que se leían como una blanca, fusas sueltas que salían como semicorcheas, y el silencio de negra pegado a la última corchea de un grupo, que se contaba como otra barra.
- Letra manuscrita: parejas muy inclinadas de semicorchea y corchea con puntillo, doble puntillo con los dos puntos fundidos, y un silencio de semicorchea que salía como el bemol de la nota siguiente.
- Un cambio de armadura que sólo quita la anterior, con tres becuadros o más, se reconoce aunque el último quede pegado a la nota o a su ligadura.
- En una segunda a dos voces, el bemol va a la nota que está a la altura de su panza, y un becuadro ya no se pone también a la nota de la otra voz.
- El cruce del corchete de una corchea con el arranque de su ligadura ya no se lee como un puntillo.
- Se quitan blancas falsas en el hueco entre dos barras, entre un sostenido y la nota hueca que lleva, y junto al signo de arpegio.
- Se leen las redondas y las cuadradas que toca una ligadura u otra cabeza, y las cuadradas de dobles palos con la plica de otra voz al lado.
- En letra manuscrita (MuseJazz) ya no se pierden algunas blancas y redondas entre dos líneas.
- A dos voces, la plica de una negra que roza la cabeza de una blanca ya no la convierte en semicorchea.
- La plica de una negra que cruza líneas adicionales u otras cabezas del acorde o de la otra voz ya no se lee con una barra que no tiene.
- El corchete ancho de una corchea manuscrita (MuseJazz) ya no cuenta por dos.
- Ya no aparece un becuadro falso en el hueco entre dos sostenidos de un acorde.
- Los trémolos cortos entre dos blancas o dos negras, y los que tienen una raya tapada por una línea del pentagrama, se leen con su duración.
- Ya no se pierden las blancas con rayas de trémolo en la plica ni las redondas en terceras de la letra Bravura y Emmentaler.
- El blanco entre un silencio de semicorchea y un sostenido ya no se lee como una blanca.
- Los tresillos con corchete se aplican también cuando están lejos del pentagrama, cuando otra voz tapa su silencio y cuando una ligadura corta el «3».
- Una negra con ligadura al empezar la línea ya no se confunde con el compás «C», que borraba las notas de esa columna.
- Las semicorcheas cuyo segundo corchete toca una línea del pentagrama ya no se leen como corcheas.
- En letra manuscrita (MuseJazz) se leen los sostenidos y becuadros que toca una ligadura, una barra o un paréntesis.
- Un silencio de negra seguido de una blanca ya no se lee como un sostenido.
- Las letras de la canción ya no se toman por el «3» de un tresillo, y un cambio de compás a mitad de pieza ya no crea tresillos.
- En letra manuscrita (MuseJazz), el «4» de un compás ya no se lee como una blanca ni el arco del compás «C» como un becuadro, y se leen los dobles puntillos que se tocan.
- Las semicorcheas con una ligadura pegada a su barra ya no se leen como fusas.
- Fotos de móvil, sobre todo de gaita: las blancas con el hueco pequeño, partido por la línea o en una línea adicional ya no se pierden, y los puntillos manuscritos engordados por la foto se leen. Menos blancas falsas entre una barra de compás y la nota pegada a ella.
- Redobles de dos o tres rayas pegados a la barra de un grupo (toques de castells): las corcheas ya no se leen como fusas. La «D» de un acorde encima del pentagrama ya no se toma por un «3».
- Fotos de móvil de dúos de gaita: la última corchea de un grupo ya no sale como negra cuando la plica se borra antes de llegar a la barra, y las dos voces a distancia de tercera no comparten plica. Con letra manuscrita, las parejas de blancas pegadas (parecen un 8) ya no se pierden.
- Notas falsas en las fotos: la redonda dentro del compás «C» y la blanca en el rincón entre una barra muy inclinada y su plica.
- Fotos de cuartetos y piano: los becuadros con los palos mellados ya no salen como sostenido o bemol, las redondas engordadas por la foto no se pierden y la clave de do de la viola no deja redondas falsas.
- Fotos de partituras con letra manuscrita: los puntillos a los que la foto deja pegado un resto de la línea del pentagrama ya se leen (en gaita gallega, las duraciones mal bajan a la mitad).
- Una ligadura que empieza pegada a la plica y sube más allá de su punta ya no convierte la negra en corchea.
- Fotos de partituras con letra manuscrita: el corchete ancho de la corchea ya no se cuenta como dos, la panza de la clave de sol no deja notas falsas cuando la toca una ligadura, y el hueco entre la plica y el puntillo ya no parece una blanca que tapa el punto.
- Fotos malas de gaita: más puntillos manuscritos leídos; en los dúos, la negra de la voz de arriba ya no sale como corchea cuando la otra voz va pegada debajo, y el corchete de una corchea ya no pone un becuadro en la nota siguiente.
- Fotos con letra manuscrita: los dos corchetes de la semicorchea ya no se cuentan como tres, y la clave de sol no deja notas falsas cuando el sistema lleva corchete.
- `bench_pdf.py` distingue lo que está mal leído de lo que en la solución es otra versión de la pieza u otra manera de escribir la misma nota.
- Bancos nuevos: Scarlatti, Beethoven, Chopin, impresos polacos antiguos, Josquin y otros con verovio; las colecciones de MusicXML, también las gaitas a dúo, dibujadas con LilyPond (`tools/bench/xml2ly.py`); y Mutopia por instrumentos. Las partituras no se copian aquí.
- Duraciones mal: sonatas de Beethoven (17.793 notas) 3.091 → 58; Scarlatti (20.100 notas) 2.504 → 44; Chopin (18.690 notas) 121 → 73; Mozart con LilyPond (4.214 notas) 58 → 5; gaitas a dúo con LilyPond (9.897 notas) 89 → 40; con MuseScore (tres tipos de letra musical, 29.538 notas) 246 → 162, y notas perdidas 42 → 20.
- En 565 PDF reales (162.567 notas) hay 57 errores menos y ninguno nuevo; con el medidor nuevo quedan 122 notas perdidas, 343 de más y 273 duraciones mal. En fotos simuladas de móvil (9.603 notas), duraciones mal 26 → 21.

## 3.5.0
- Nuevo: **atril**. La partitura a pantalla completa (botón de la barra flotante o tecla F), con la nota que suena marcada. Al reproducir pasa sola a la página siguiente y sigue tocando. También se pasa página con las flechas, Re Pág / Av Pág (o un pedal que mande esas teclas) o con un clic.
- Nuevo: **abrir fotos JPG y PNG** directamente, sin convertirlas antes a PDF. Se respeta el giro que guarda el móvil y se exportan a PDF. También en «Exportar varias a PDF».
- Nuevo: **girar páginas** de 90 en 90 grados. Las que ya venían giradas en el PDF, que antes daban error, se abren solas.
- Nuevo: **autoguardado**. Las correcciones y los giros se guardan solos y vuelven al abrir la misma partitura, aunque haya cambiado de nombre o de carpeta. «Descartar correcciones» la deja como recién abierta.

## 3.4.0
- Tresillos con el «3» impreso que no se aplicaba: cuando una ligadura o un regulador cruza o toca la cifra, cuando está pegada a la letra de la canción o a su corchete, cuando el corchete abarca una corchea y una negra de una de las dos voces, y cuando el grupo lleva acordes con notas a distancia de segunda.
- Banco nuevo en `bench_abc.py`: `sackpipa`, melodías para la gaita sueca (repositorio con licencia MIT; las partituras no se copian aquí).
- Cambios de clave a mitad de línea (de sol a fa y al revés, como en la mano izquierda del piano): hasta ahora se quedaba la clave del comienzo y todas las notas que seguían salían con el nombre cambiado. Vale para los nombres, la reproducción y el MusicXML.
- Claves de do en 3.ª (viola) y en 4.ª (tenor, violonchelo agudo, fagot), al comienzo y a mitad de línea, con sus armaduras: antes se leían con la clave del pentagrama de arriba. También se leen armaduras de siete sostenidos en LilyPond.
- En 216 obras de Mozart, Joplin, lieder y cuartetos de cuerda (75.290 notas), nombres mal 4.918 → 11.
- En PDF reales (1.972 páginas), 62 pentagramas en clave de fa que se leían en clave de sol, y 8 notas falsas dentro de la clave de sol.
- Banco nuevo `bench_claves.py`: mide el nombre de cada nota.
- Partituras hechas con MuseScore, el programa de casi todos los PDF que circulan, también con su letra manuscrita de jazz (MuseJazz): sostenidos, bemoles, becuadros, blancas, claves, cifras de compás, corchetes y calderones de esa letra, y las alteraciones entre paréntesis cuando el paréntesis roza el signo. En 42 bancos (235.638 notas), duraciones mal 6.835 → 1.516, notas perdidas 2.726 → 1.321, alteraciones mal 1.273 → 477 y notas falsas 341 → 165; las perdidas que quedan son sobre todo percusión, que no se lee a propósito.
- Partituras de las webs (abcjs y OpenSheetMusicDisplay): barras partidas muy cortas, puntillos junto a una plica o una ligadura, y última línea corta de la página. En 92.250 notas, duraciones mal 736 → 376, alteraciones mal 127 → 0 y notas falsas 146 → 40.
- Bandas de gaitas escocesas: la ligadura de los adornos ya no se cuenta como otra barra o corchete ni se lee como un silencio, y las cifras de digitación dentro del pentagrama no hacen un grupo de cinco. En 93 obras (10.355 notas), silencios falsos 159 → 0, grupos falsos 40 → 0 y duraciones mal 130 → 27.
- Bancos nuevos: `bench_musescore.py`, `bench_web.py` y, en `bench_abc.py`, `banda` (sin licencia, sólo en local).
- Libros antiguos escaneados, impresos con tipos sueltos: se unen las líneas, plicas y barras que salen cortadas entre pieza y pieza antes de leer, y se reconocen las cabezas melladas, las plicas partidas y los puntillos que tocan la suciedad. En 44 páginas escaneadas de verdad (6.677 notas), las notas que se pueden cotejar con la solución pasan de 3.114 a 6.386; entre ellas, notas perdidas 787 → 73 y duraciones mal 491 → 73. Las notas de más suben de 6 a 20, casi todas porque la solución no es igual que lo impreso.
- Guitarra española: digitaciones, números de cuerda en un círculo y letras de cejilla que se tomaban por la cifra de un tresillo; blancas y redondas graves sobre líneas adicionales; bajos que comparten cabeza con la melodía; puntillos de los bajos por debajo del pentagrama; tresillos que sólo se marcan en los primeros compases. En 90 obras de Tárrega, Sor, Aguado, Giuliani, Carcassi y Carulli (29.704 notas), notas perdidas 75 → 18 y duraciones mal 609 → 49. Las cabezas compartidas que se leen con el valor de la otra voz pasan de 23 a 76.
- Dos gaitas en un pentagrama: la segunda voz con plicas muy cortas, encajada bajo la primera; la nota que roza la barra de la otra gaita, y el becuadro pegado a una barra.
- Música popular: grupeto casi pegado a la plica, tresillo con el «3» dentro del pentagrama o pegado a la barra, letras y números de acorde («B♭», «Em6») leídos como notas o como la cifra de un grupo, redondas entre dos líneas, y páginas con varias canciones en las que los tresillos de una pasaban a otra de otro compás. En 231 obras de gaita y música popular (30.715 notas), 119 fallos → 0.
- Tresillos con corchete que abarcan más de tres figuras (negra y cuatro corcheas; dos corcheas y dos negras), como en las polskas suecas: en 709 melodías (71.650 notas), duraciones mal 188 → 33.
- En 565 PDF reales (162.567 notas), notas perdidas 813 → 765 y duraciones mal 635 → 558, sin ninguna nota falsa más.
- Bancos nuevos: `bench_escaneos.py` (páginas escaneadas), `bench_guitarra.py` (guitarra, de Mutopia, y música popular en LilyPond) y, en `bench_abc.py`, `suecas` y `armenia`.

## 3.3.0
- Fotos de móvil (guardadas como PDF): se aplana la hoja curvada, se corrige la perspectiva y se ponen derechas las plicas antes de leer; los nombres de las notas siguen la curva de cada pentagrama. En 38 páginas que imitan una foto (9.603 notas): notas perdidas 2.894 → 12, y en otras 38 peores (giradas, más curvadas y con la mesa alrededor), 16.
- Letra pequeña y fotos: ya no aparece una blanca falsa entre la barra de compás y la nota que la sigue.
- Silencios de fusa, y silencios de semicorchea, negra, blanca y redonda que se perdían o se leían como nota cuando tocaban un corchete, una barra o una nota.
- Grupos de 5 notas en el tiempo de 6 (5:6), en compases como el 6/8. El detector los distingue por lo que dura el compás y también se ponen a mano.
- Dosillos y cuatrillos con corchete, dos cuatrillos bajo una misma barra y seisillos de figuras mezcladas.
- Dos voces en un pentagrama: cabezas pegadas o en la misma columna, cada una con su plica; puntillo de cada voz; blancas y redondas junto a la nota de la otra voz.
- Corchetes rectos de Harmony Assistant, puntillos que tocan una ligadura, blancas pegadas a su sostenido o a una línea adicional, y claves de fa a mitad de línea que se leían como silencios.
- Notas falsas en «D.C.», en el signo de segno y entre un corchete y un silencio.
- Medido contra la solución, de 3.1.0 a esta versión: Folkoteca Galega (355 partituras, 60.459 notas), duraciones mal 138 → 12, sin notas perdidas ni falsas; dúos 161 → 145; lieder 344 → 315 y notas perdidas 19 → 11; Joplin 21 → 17; letra pequeña, notas falsas 29 → 23. En 565 PDF reales, 10 errores menos y ninguno nuevo. En 1.327 bailes (175.136 notas), duraciones mal 127 → unas 70 y notas falsas 27 → 6.
- Banco nuevo `bench_silencios.py` (silencios), y `bench_pos.py` admite una foto de móvil simulada (`FOTO=2`) y una mala (`FOTO=3`).

## 3.2.0
- Nuevo: **25 instrumentos más para reproducir** (43 en total), que se descargan la primera vez que se eligen: chirimía (shanai), flautín, ocarina, flauta de pan, corno inglés, fagot, saxos soprano, tenor y barítono, trompa, tuba, violín folk, viola, contrabajo, orquesta de cuerda, guitarra de cuerdas metálicas, banjo, arpa, bandoneón, armónica, órgano de iglesia, clavecín, marimba, vibráfono y carillón.
- El selector agrupa los instrumentos por familias.
- Corregido: notas agudas que no sonaban porque la muestra venía muda (saxo desde el do sostenido 6; oboe, trombón, coro, voz, flauta dulce y violín en alguna nota muy aguda). Ahora suena la muestra más cercana, transportada.

## 3.1.0
- Detector: cambios de armadura a mitad de línea, detrás de una barra de compás, también cuando sólo hay becuadros que la quitan. Cuentan en los nombres, la reproducción, el MIDI y el MusicXML. En 40 piezas de gaita gallega que cambian de armadura, las 583 notas que van detrás de un cambio tenían mal la armadura y ahora ninguna; en gralla y dulzaina, 529 → 0. En los PDF de la Folkoteca a una voz se leen bien las 16 piezas con cambio.
- La alteración de la primera nota de la línea ya no se confunde con la armadura.
- Grupos de 5 notas en el tiempo de 3 y de 7 en el de 6, en compases como el 6/8. El detector los distingue por lo que dura el compás y también se ponen a mano (botón de grupo: 5:3 y 7:6).
- Detector: blancas de trazo fino que se perdían; blanca falsa al repetirse la clave a mitad de línea, y blanca falsa entre un sostenido y su nota, que además se quedaba sin la alteración.
- Detector: barras fundidas en una sola mancha o apoyadas en una línea del pentagrama, que se contaban de más o de menos; nota pegada a la barra gruesa de una repetición, y barra que sobresale de la punta de la plica.
- Detector: el «3» en cursiva de los tresillos de semicorcheas; puntos de repetición y silencios de corchea leídos como puntillo, y puntillo pegado a una ligadura.
- Duraciones mal: gaita gallega 30 → 9 de 70.610 notas, PDF reales de gralla y dulzaina 829 → 805 de 162.567, lieder 589 → 558, Mozart 177 → 161, cuartetos 35 → 28. Notas falsas: Mozart 58 → 36, Joplin 20 → 8, cuartetos 18 → 6. Alteraciones mal: Mozart 92 → 70, cuartetos 14 → 2.
- Piezas gallegas grabadas con Harmony Assistant (16 obras, 4.232 notas): perdidas 17 → 5, duraciones mal 23 → 5.
- Banco nuevo `bench_keys.py`: armadura con la que se lee cada nota en las obras que la cambian.
- Dos voces en un pentagrama (dos gaitas, corales, dúos): blancas y redondas al unísono o a distancia de tercera, blanca junto a la cabeza negra de la otra voz, puntillo de la voz de abajo, y cabezas o ligaduras de una voz que se contaban como barras de la otra. Duraciones mal: a dos gaitas 2.192 → 75 de 31.750 notas, corales 460 → 52 de 18.466, dúos antiguos 506 → 264 de 16.056. Notas perdidas en los dúos: 492 → 113.
- Escaneos: la página se endereza (hasta unos 4 grados), se aclara y se afila antes de leerla, y los nombres, los avisos y las notas añadidas a mano siguen su inclinación. En 150 páginas que imitan un escaneo, antes 70 no se leían; ahora se leen todas, con un 0,9 % de notas perdidas (0,8 % en las limpias).
- Letra pequeña: las páginas con el pentagrama pequeño se leen al doble de tamaño. Notas perdidas 1.936 → 476 de 67.510 y alteraciones mal 2.153 → 176.
- Silencios: los de la segunda voz, en cualquier altura, y los que siguen a la clave o la armadura. Perdidos 285 → 34 de 1.962; con el dibujo de la fuente Bravura, 767 → 27.
- Detector: alteraciones entre paréntesis; el corchete largo de la nota anterior, que se leía como un bemol; los corchetes de una nota de adorno de gaita, que se leían como un sostenido; claves pequeñas a mitad de línea, que se leían como blancas o redondas; semicorcheas sueltas leídas como fusas.
- PDF reales de gralla y dulzaina: duraciones mal 805 → 760 y notas perdidas 1.006 → 975. Mozart 161 → 81, Joplin 121 → 92, lieder 558 → 499.
- Bancos nuevos: `bancos_corpus.py` prepara 776 piezas (dos gaitas, corales a dos voces, dúos, música antigua, cámara, coral y melodías populares), y `bench_pos.py` admite otra fuente (`FUENTE`), otro tamaño (`ESCALA`) y un escaneo simulado (`FOTO=1`).
- Detector (50 rondas más): blancas y redondas que se perdían en PDF reales, sobre todo las que están sobre una línea o tapadas por una adicional, y notas que se perdían con dos voces.
- Detector: tresillos sin cifra con una nota de puntillo, con un silencio que suena a la vez que la otra voz o en un compás partido por una repetición; dosillos; y el «3» escrito entre los dos pentagramas del piano, que se da a la mano que toca.
- Detector: trémolos de una sola raya, plicas que van de una mano a la otra y ligaduras pegadas a la barra, que se contaban como otra barra.
- Detector: alteraciones que se tocan entre sí o que cruza una ligadura, corcheas junto al corchete de la otra voz y claves en mitad de línea.
- Con estas 50 rondas, duraciones mal: PDF reales de gralla y dulzaina 760 → 639 de 162.567 notas, lieder 499 → 344, Joplin 92 → 21, Mozart 81 → 51, dúos antiguos 264 → 162, corales a dos voces 52 → 2, dos gaitas 75 → 46, música de cámara 118 → 74, melodías 216 → 139. Notas perdidas: PDF reales 975 → 813, dúos antiguos 113 → 27, corales a dos voces 50 → 13. Alteraciones mal: Mozart 61 → 6, Joplin 46 → 9. Compases que cuadran en Mutopia: 83,7 % → 84,5 %. La gaita gallega se queda en 9 duraciones mal de 70.610 notas.
- Detector: notas seguidas tan juntas que sus cabezas se tocan (tres o cuatro semicorcheas por grados conjuntos en una línea apretada, o la misma nota repetida). Se leían como una sola mancha y se perdía el grupo entero; ahora se separa cada cabeza. En 1.327 bailes ingleses del siglo XVIII: notas perdidas 135 → 12 de 175.136. Tresillos encontrados en el banco de abcm2ps: 99,5 % → 100 %.
- Banco nuevo en `bench_abc.py`: `bailes`, los libros de bailes de Gubbledenut/ABC_TuneBooks (CC0). También `gotland`, sin licencia y sólo en local.

## 3.0.0
- Detector: tresillos de piano que se quedaban en corcheas o semicorcheas normales: páginas enteras sin ningún «3» (se sobrentienden porque la otra mano o la voz marca lo que dura el compás), seisillos que empiezan por un silencio, un silencio o una nota suelta seguidos de dos barradas, y arpegios que saltan de una mano a la otra bajo la misma barra.
- Detector: dos voces que nunca coinciden en la vertical (una blanca abajo; arriba, silencio y corcheas) se separan si así cada una llena el compás.
- Detector: la plica larga de una nota con líneas adicionales, que cruza el pentagrama entero, ya no se lee como barra de compás.
- Duraciones mal en 150 lieder: 1.369 → 795 de 41.600 notas; en otros 150 que no se usaron para corregir, 1.046 → 830 de 43.168. Mozart 192 → 177. Compases que cuadran en Mutopia: 83,5 % → 84,2 %. En los bancos de gaita no cambia nada.
- `bench_pos.py`: `DESDE=n` elige otra muestra de obras.

## 2.9.0
- Música gallega: buscador con las 1.502 partituras de la Folkoteca Galega (folkotecagalega.gal, CC BY-NC 4.0), por título, autor, lugar, gaitero o tipo de pieza, sin tener que escribir las tildes. Enseña los primeros compases y abre la partitura con sus notas detectadas. Botón en la pantalla de inicio y en el panel izquierdo, o tecla G.
- 50 de esas partituras van incluidas y se abren sin internet; las demás se descargan la primera vez y quedan en `Documentos/Note Labeler/Folkoteca Galega`.
- `tools/folkoteca_catalogo.py` rehace el catálogo y el paquete de partituras incluidas a partir de la web.

## 2.8.0
- Bancos nuevos: 300 melodías de gaita gallega en MusicXML (`bench_pos.py`, hromerovelo/folkroot, BSD-2) y `bench_pdf.py`, con el PDF que publicó el autor (MuseScore, Sibelius, Encore...) de 557 piezas de gralla y dulzaina y su solución nota a nota (159.392 notas). Estas últimas no tienen licencia: sólo se descargan en local para medir.
- Detector: notas que no existían. Se leían como blancas el «4» de un compás 1/4, el «2» o el «8» de un compás con una cifra partida por una línea del pentagrama o al final de la línea, y el hueco entre la plica y los corchetes o las barras cortas de una nota.
- Detector: la blanca o redonda cruzada por una línea del pentagrama (o adicional) salía a veces un paso más arriba o más abajo, porque sólo se veía medio hueco. Ahora se mide la cabeza entera.
- Detector: blancas de MuseScore leídas como redondas porque la plica queda más afuera del hueco de la cabeza.
- Detector: el arranque de una ligadura que cruza una línea del pentagrama se leía como un puntillo, y también los dos puntos de una repetición cuya barra gruesa no se reconocía.
- Detector: corchetes finos (MuseScore, Sibelius), que dejaban la corchea en negra, y trémolos de dos o tres rayas, que se leían como fusas.
- Duraciones mal: PDF reales 2.252 → 1.406 de 159.392 notas; gaita gallega 615 → 267 de 70.610; Joplin 340 → 208, Mozart 322 → 212, lieder 765 → 675, cuartetos 100 → 69, violín 26 → 3. Notas falsas: lieder 156 → 25, Mozart 106 → 63.
- Detector: blancas que se perdían: en el primer espacio justo después de la clave (parecían las cifras de un compás), pegadas a un bemol, con el hueco partido en dos trozos pequeños por una línea adicional, y aquellas a las que llega una ligadura (frecuente en los aires de gaita).
- Detector: el 2/4 y el 4/4 de algunas fuentes no se reconocían como compás y dejaban una blanca o una redonda falsa.
- Detector: en los PDF de verdad las líneas del pentagrama no siempre quedan a la misma distancia; la que caía a un píxel no se borraba y unía todo lo que cruzaba. Ahora se busca su fila.
- Detector: notas cuya plica no llega a tocar la cabeza (fuentes de Finale), que se perdían.
- Detector: el arranque de una ligadura junto a una nota con líneas adicionales ya no se lee como puntillo.
- Grupos especiales de 2, 4, 5 y 7 notas unidas por una barra: el detector lee su cifra, también el dosillo de dos semicorcheas y corchea. El dosillo (2 en lugar de 3) y el cuatrillo (4 en lugar de 3) también se pueden poner a mano y cuentan en la suma, la reproducción, el MIDI y el MusicXML.
- Detector: los tresillos sin cifra ya no se sobrentienden después de un cambio de compás (al pasar a 6/8, las corcheas salían como tresillos).
- Detector: corcheas en el extremo de una barra muy inclinada, que se leían como negras.
- Con estas ocho mejoras, duraciones mal: gaita gallega 267 → 53 de 70.610 notas, gralla 137 → 86 de 40.233, PDF reales 1.406 → 929, Joplin 208 → 159, cuartetos 69 → 49, violín 3 → 0. Notas perdidas: gaita escocesa 6 → 2 de 19.016, PDF reales 2.834 → 2.372, lieder 138 → 94. Compases que cuadran: `bombarda` 92,5 % → 93,1 %, Mutopia 83,0 % → 83,2 %. Sólo empeora una nota, en una melodía de `clc`.
- Banco nuevo `folkoteca.py`: gaita gallega de la Folkoteca Galega (CC BY-NC 4.0, sólo para medir en local), con el PDF que publica y su solución. Son 1.421 partituras; se mide una de cada cuatro.
- `bench_pdf.py` tiene en cuenta la clave (de fa, de do o con octava). Antes daba por perdidas notas bien leídas: en gralla y dulzaina son 1.090, no 2.372.
- Detector: blancas y redondas sobre una línea (o en la primera adicional) que se perdían cuando la línea parte el hueco en dos y el contorno es fino.
- Detector: primera nota de un pentagrama que se perdía cuando encima empieza una casilla («1.»).
- Detector: letras leídas como redondas («ritardando», «Retrouso») y un 2/4 que dejaba una blanca falsa.
- Grupos de 9 notas (9 en lugar de 8), también a mano; dos grupos de 5 o de 7 bajo la misma barra; un «3» para seis notas iguales; «3», «4» y «5» que cruzan una línea o están cerca de un texto.
- Folkoteca Galega (347 piezas, 62.744 notas): notas perdidas 6 → 1, falsas 3 → 0, duraciones mal 64 → 14. En 86 piezas que no se usaron para corregir: duraciones mal 20 → 7. Notas perdidas: gralla y dulzaina 1.090 → 1.028, cuartetos 59 → 44, Mozart 51 → 40, lieder 94 → 85.
- Detector (gaita gallega de Sibelius): el adorno con la plica tachada se leía como un silencio de semicorchea. En las 45 partituras de la Cumbria Gaita Band había 90 silencios falsos y no queda ninguno.
- Detector: los PDF antiguos de gaita con cabezas pequeñas y barras finas perdían muchas notas y leían corcheas como negras. Si toda la página usa esas cabezas, ahora se admiten.
- Detector: puntillos falsos en una nota cuyo corchete toca el adorno o el becuadro siguiente, y puntillos de 5 píxeles que no se veían.
- Detector: blancas en la primera línea adicional que se perdían cuando esa línea está impresa en gris.
- En los PDF nuevos de gaita gallega (Cumbria, Seivane y Breizh Partitions, sólo en local) cuadran 3.101 de 3.162 compases; antes, 3.054 de 3.159. Gralla y dulzaina: notas perdidas 1.028 → 1.014, duraciones mal 917 → 909.
- Detector (Harmony Assistant, el programa de Meigallo Musical): la barra gruesa de una repetición a dos gaitas se leía como una pila de notas.
- Detector: el corchete de la nota anterior, cuando toca la plica de la siguiente, ya no cuenta como una barra más. Era frecuente con dos voces juntas.
- Detector: puntillos perdidos cuando tocan el corchete de su nota o el arranque de una ligadura, y puntillos falsos junto a un sostenido, un bemol o la bola de un silencio.
- Detector: tresillos y cuatrillos con la cifra algo distinta de las habituales.
- Meigallo Musical (19 piezas de gaita gallega, 5.585 notas, sólo en local): notas falsas 17 → 2, duraciones mal 24 → 6. Duraciones mal en otros bancos: gaita gallega 53 → 34, gralla y dulzaina 909 → 898, Mozart 211 → 191, Joplin 159 → 149, cuartetos 40 → 34.
- Detector: páginas con pentagramas de distinto tamaño (la segunda gaita más pequeña, el solista sobre el piano). Sólo se leían bien los del tamaño más corriente y en los demás se perdían casi todas las notas; ahora se lee la página con cada tamaño.
- Detector (Harmony Assistant): blancas y redondas de contorno muy fino, el «3» de los tresillos (también cuando sólo abarca parte de las notas de la barra) y una barra apoyada en una línea del pentagrama, que hacía semicorcheas de unas corcheas.
- Detector: el zigzag de un trino ya no se lee como blancas, ni la panza de un bemol como una cabeza.
- Detector: clave y armadura con una llave o corchete delante, con la tesitura dibujada, o con los signos pegados entre sí. Cada signo de la armadura se comprueba por su altura y su forma.
- Detector: bemoles y becuadros pegados a otro signo o a la plica de la nota anterior.
- Detector: puntillos que desaparecían cuando por su altura pasaban las líneas adicionales de otro pentagrama.
- Detector: el hueco entre el corchete de una corchea y la barra de compás que toca ya no se lee como una blanca.
- Detector: una letra suelta de la canción ya no se lee como un «6» sobre las notas.
- Partituras de gaita gallega de Eladio M. Bargiela (PDF y MusicXML de Harmony Assistant, sólo en local). En las 15 que ya se podían medir (3.734 notas), notas perdidas 351 → 15, falsas 186 → 4, duraciones mal 111 → 13. La decimosexta, a dos gaitas con pentagramas de distinto tamaño, perdía más de un tercio de sus 498 notas; ahora pierde 2.
- Duraciones mal en otros bancos: PDF reales 898 → 829, gralla 84 → 63, Joplin 149 → 123, lieder 672 → 658, gaita gallega 34 → 30. Alteraciones mal en lieder: 81 → 70.
- Pendiente: un grupo de 7 corcheas que llena un 6/8 se cuenta como 7 en lugar de 4, no en lugar de 6.

## 2.7.0
- Detector: silencios que no se leían: el de negra de abcm2ps cuando su trazo sale casi recto, y los de corchea y semicorchea pegados al corchete de la nota anterior o a la cabeza de la siguiente.
- Detector: ya no se leen como silencio los becuadros y bemoles de un cambio de armadura, el «3» de un tresillo apoyado en una línea del pentagrama ni las cifras de un cambio de compás. Ese «3» además dejaba fuera del tresillo a una de sus notas.
- `bench_abc.py` mide ahora los silencios. En sus 1.044 melodías, perdidos: 56 → 8 de 417; falsos: 27 → 1; con otra figura: 8 → 3. Mutopia: 81,1 % → 82,2 % de compases que cuadran.
- Detector (sobre todo gaita y abcm2ps): barras contadas de más. A la izquierda de la plica contaba como barra el trocito de la nota vecina en las parejas de strathspey (semicorchea y corchea con puntillo), el sostenido o becuadro de la propia nota y la ligadura de un adorno. Ahora la barra tiene que llegar recta y con su grosor hasta la plica.
- Detector (abcm2ps): tres barras juntas que llenaban la plica se leían como una negra en vez de una fusa.
- Notas con la duración mal en las 1.044 melodías de `bench_abc.py`: 178 → 143. Compases que cuadran: `real_abc` 82,4 % → 84,6 %, `real_ly` 86,9 % → 87,7 %, `bww` 78,8 % → 79,6 %. Ningún banco baja.
- Detector: las notas de un acorde salían con duraciones distintas cuando era ancho (octavas de piano). Cada cabeza buscaba la punta de la plica por su cuenta y tomaba otra cabeza por una barra. Ahora las barras se cuentan una vez por plica, desde la cabeza más cercana a la punta.
- Banco nuevo `bench_pos.py`: partituras reales con todas sus partes, acordes y voces, con la posición y la figura exactas de cada nota. Duraciones mal: Joplin 9,1 % → 1,5 %, Mozart 8,4 % → 6,4 %, lieder 11,5 % → 7,0 %, cuartetos 4,0 % → 3,4 %.
- Detector: en los acordes con notas contiguas (una segunda, con una cabeza a cada lado de la plica) se perdían las dos cabezas y las que tocaban. Ahora se parte el bulto por la plica. Cada nota busca su alteración y su puntillo desde los bordes de las dos cabezas.
- `bench_pos.py` cuenta los unísonos como una sola cabeza y mide también las alteraciones impresas. Notas perdidas: Joplin 4,6 % → 0,3 %, lieder 4,3 % → 0,8 %, Mozart 1,4 % → 0,3 %.
- Detector (sobre todo gaita): la plica y los corchetes de una nota de adorno se leían como un bemol o un sostenido de la nota siguiente, que salía con el nombre cambiado. Ahora se descarta el trazo que lleva una cabeza al pie. En las partituras de los bancos desaparecen unas 10.000 alteraciones falsas.
- Detector: en los acordes, cada ♯, ♭ o ♮ se lee entero y se da a la nota de su misma altura, aunque vayan escalonados en varias columnas o se rocen entre ellos. Alteraciones mal leídas en `bench_pos.py`: 1.097 → 245 de 80.796 notas.
- Detector: tresillos sin su «3». En piano, voz y cuarteto la cifra sólo se escribe en los primeros grupos y se sobrentiende en los siguientes, que se leían como corcheas o semicorcheas normales. Ahora un grupo barrado de tres (o seis) figuras, o de dos con un silencio, se lee como tresillo si así cuadra el compás, o si suena a la vez que los tresillos de otro pentagrama. En las melodías de un solo pentagrama sólo se hace después de un tresillo con cifra.
- Detector: un «3» a media distancia de los dos pentagramas del piano se daba al que no era. Ahora es del que tiene más cerca una nota o una barra.
- Duraciones mal en `bench_pos.py`: Mozart 1.561 → 322 de 24.389 notas, lieder 1.267 → 765 de 16.651, cuartetos 283 → 100 de 8.322. Ningún banco baja.

## 2.6.0
- Detector: la figura de la indicación de tempo («♩ = 85», «♩. = 100») se leía como una nota muy aguda y descuadraba el primer compás. Ahora una cabeza fuera del pentagrama junto a un signo «=» a su misma altura no cuenta como nota.
- Detector (LilyPond, gaita y bombarda): en los compases 6/8, 12/8, 10/8, 15/8... el hueco del «8» (y a veces el del «2») se leía como una blanca. Las cifras no se reconocían como indicación de compás porque el «6» y el «8» se tocan, o porque las de arriba son dos y ocupan más ancho.
- Con los dos cambios desaparecen 96 notas falsas y no se pierde ninguna de verdad. Compases que cuadran: `bombarda` 88,7 % → 91,7 %, `privada` 92,7 % → 93,0 %. El resto de bancos no cambia.
- Bancos nuevos: `bench_tempo.py` (sintético, tempos y cambios de compás; con LilyPond, 70 notas falsas → 0) y las melodías de prueba de andyrblank/bww-render (MIT) en `bench_gaita.py bww`.
- Detector: el «3» de tresillo se confundía con otras manchas parecidas: digitaciones «4», casillas «1» y «2», el puntillo pegado a una línea, matices («sf», «fz»), acentos y extremos de ligadura. Las notas de al lado salían como tresillo. Ahora se exige el perfil de un «3» (dos entrantes a la izquierda separados por el brazo del centro), y el extremo de una ligadura ya no se lee como un «5».
- Detector: se reconoce el «3» que se apoya en una línea del pentagrama, que antes perdía el pie al borrar la línea.
- En `bench_tresillos.py`, notas marcadas como tresillo sin serlo: 110 → 2; tresillos perdidos: 34 → 27 notas de 637. Compases que cuadran: abcm2ps 70,2 % → 74,0 %, LilyPond 81,8 % → 83,2 %, `bombarda` 91,7 % → 92,2 %, `abc` 92,5 % → 93,0 %. Ningún banco baja.
- Detector (sobre todo gaita): se perdían pentagramas enteros cuando una barra larga (ocho corcheas de lado a lado) quedaba pegada a una línea o entre dos: desplazaba la línea y las cinco dejaban de parecer equidistantes. Ahora la barra no cuenta como línea.
- Detector: se lee la última línea de una melodía aunque sea muy corta (uno o dos compases, o una coda), que antes se ignoraba por no llegar al 30 % del ancho de la página.
- Notas perdidas en el banco nuevo `gaita`: 435 → 14 de 19.016. En los de siempre: essen 96,8 % → 98,8 % de las notas, bach 99,0 % → 99,9 %, mozart 96,9 % → 97,7 %, y 13 notas más en gaita gallega.
- Bancos nuevos: `bench_abc.py`, con más de 1.000 melodías en ABC y la solución nota a nota (gaita escocesa, danzas bretonas, música popular de medio mundo), y las muiñeiras de admogar/folk (Unlicense) en `bench_gaita.py gallega`. Las fuentes sin licencia sólo se descargan en local para medir.
- Detector: puntillos que no existían. Se leían como puntillo los restos de una línea del pentagrama entre dos plicas o junto a una barra, el picado de la nota siguiente y los dos puntos de una repetición `|:` o `:|`. Ahora se descartan, también detrás de los silencios.
- Detector (sobre todo gaita): se lee el puntillo pegado a una ligadura o al corchete de la nota, y el de la última nota antes de una repetición, que se perdían.
- En las 1.044 melodías de `bench_abc.py`, puntillos falsos: 150 → 21; perdidos: 55 → 7. Altura y duración bien: `gaita` 99,38 % → 99,55 %, `folk` 98,86 % → 99,35 %. Compases que cuadran: abcm2ps 73,8 % → 78,2 %, LilyPond 83,1 % → 84,2 %, Mutopia 79,7 % → 80,7 %. Ningún banco baja.
- Detector (sobre todo gaita): se reconoce el «3» de tresillo pegado a una ligadura, o con el pie tapado por ella o por una línea del pentagrama, y el «3» atravesado por una línea.
- Detector: el corchete del tresillo dice qué notas abarca y a qué pentagrama pertenece. Se leen así los de ritmo desigual (corchea con puntillo, semicorchea y corchea), los de dos figuras (blanca y negra, negra y corchea) y los que quedan más cerca del pentagrama vecino, que antes se perdían o se apuntaban a otras notas.
- Detector: ya no se pierde el tresillo que abre la línea justo detrás de la armadura, ni el que tiene un acorde escrito debajo.
- En `bench_abc.py`, notas de tresillo perdidas: 183 → 52 de 1.670 (en `gaita`, 57 → 0), y falsas: 20 → 17. En `bench_tresillos.py`, perdidas: 27 → 3 de 655, sin falsas nuevas. Altura y duración bien: `gaita` 99,55 % → 99,86 %, `folk` 99,35 % → 99,44 %, `clc` 99,42 % → 99,59 %, violín 98,5 % → 99,0 %; compases que cuadran en Mutopia, 80,7 % → 81,1 %.
- Detector: un «3» suelto y lejos del pentagrama (el número de un movimiento), o la «z» de «fz», ya no marca un tresillo si las notas de debajo no suman tres figuras iguales.
- `bench_abc.py` cuenta ahora las notas de tresillo perdidas y falsas.
- Detector (sobre todo gaita y abcm2ps): desaparecían notas normales cuando un trozo de su barra ocupaba justo las mismas columnas que la cabeza: al descartar el trozo se descartaba también la nota. Ahora se mira también la altura.
- Detector: la punta de una barra apoyada en una línea del pentagrama, y la cabeza de un adorno pegada a la barra que tiene debajo, se leían como una nota de más. Ahora la barra se busca también sin borrar las líneas.
- En las 1.044 melodías de `bench_abc.py`, notas perdidas: 284 → 88 de 97.567; notas que no existen: 125 → 44. Altura y duración bien: `gaita` 99,86 % → 99,92 %, `folk` 99,44 % → 99,72 %, `privada` 99,59 % → 99,85 %, `clc` 99,59 % → 99,86 %, `tuneworks` 99,73 % → 99,92 %. Ningún banco baja.

## 2.5.0
- Detector (gaita y abcm2ps): el trozo de barra de semicorchea pegado a la barra principal («B1/2 e3/2», «e3/4 B/4»), o una barra pegada a una línea del pentagrama, se leía como una nota de más en la punta de la plica. Ahora se descarta el bulto si de él sale una barra, o la plica de la nota vecina, y la plica acaba ahí. Son 255 notas falsas menos entre todos los bancos.
- Detector (gaita y abcm2ps): si una línea del pentagrama quedaba a 1 píxel de dos barras, las semicorcheas se leían como fusas (y las corcheas como semicorcheas). Ahora el grosor de la línea no cuenta.
- Con los dos cambios, compases que cuadran: gaita `bww` 71,6 % → 75,3 %, `abc` 91,6 % → 92,5 %, `privada` 91,7 % → 92,7 %, abcm2ps general 62,4 % → 70,2 %. El resto de bancos, igual o algo mejor.
- Detector: la lectura de tresillos y otros grupos podía cambiar de una ejecución a otra en la misma página; ahora es siempre la misma, y si un «3» y otra cifra se disputan una nota gana el «3».
- Bancos nuevos: `bench_gaita.py bombarda` (danzas bretonas de tleguern/music, CC0), `bench_gaita.py barras` (sintético, grupos de barras de marchas y strathspeys con solución), las melodías de tomvodi/limepipes (MIT) en `bww` y el violín irlandés de lorddev/fiddle-tunes (GPL-3) en `bancos_libres.sh`.

## 2.4.0
- Detector (gaita): en los fragmentos con dobles ({gGd}, {gAd}, {gef}...) hay más adornos que notas, la «cabeza típica» de la página salía del tamaño de un adorno y los adornos se leían como notas. Ahora la típica se mide sólo con las cabezas grandes (las de al menos el 70 % del percentil 90). Banco `bench_gaita.py bww`: 25 notas falsas menos (el fragmento de dobles pasa de 48 notas a las 23 correctas); el resto de bancos no cambia.
- Detector (gaita, abcm2ps): la fusa suelta con plica corta (la de «corchea con puntillo y fusa» de las marchas, p. ej. «B3/4 c1/4») se leía como semicorchea porque el tercer corchete, pegado a la cabeza, quedaba fuera de la ventana de búsqueda. Ahora, si salen dos corchetes, se mira hasta 2,8 espacios desde la punta (sólo a la derecha de la plica y con tres corchetes finos). Banco `bww`: compases que cuadran del 65,5 % al 68,4 % (Balmoral de 20/36 a 29/36); el resto de bancos no cambia.
- Banco `bench_gaita.py privada`: 7 repositorios de gaita más (.ly, .bww, .abc), sólo en local por no tener licencia.

## 2.3.0
- Detector (gaita gallega): las letras de un texto encima del pentagrama (el «a» de «gaita galega» en las partituras de nitomartinez/gaita) se leían como redondas con puntillo muy agudas y descuadraban el compás. Ahora una nota fuera del pentagrama necesita todas las líneas adicionales entre ella y el pentagrama, no sólo la más cercana. Banco `bench_gaita.py gallega`: compases que cuadran del 97,9 % al 100 % (12 notas falsas menos); Mutopia +2 compases; el resto de bancos no cambia.
- Detector (abcm2ps y LilyPond): el silencio de corchea se leía como silencio de negra cuando, al borrar las líneas del pentagrama, se le quedaban pegados trocitos de línea arriba y abajo y su caja pasaba de 2,2 espacios. Ahora el alto se mide sin esos trocitos. Banco `escocesa_abc` (80 piezas): compases 93,8 % → 94,8 % (los 10 compases con este fallo); también aparecen bien en Mutopia (Sousa) y en abcm2ps general.
- Banco nuevo de gaita `bench_gaita.py bww`: fragmentos de prueba con cada clase de adorno de tomvodi/limepipes-plugin-bww (MIT), melodías de DavidGriffith/bww2tex (GPL-3) y ejemplos de andyrblank/bww-format-spec (CC BY 4.0), pasados a ABC con `bww2abc.py`.

## 2.2.0
- Detector (gaita): los grupos de adornos con barra de abcm2ps ({gde}, {GdGe}, {Gdc}...) se leían como notas. Ahora se descartan las cabezas sueltas de menos del 55 % del área típica de la página. Nuevo banco `bench_gaita.py escocesa_abc`: precisión de altura del 78,8 % al 99,8 % y compases que cuadran del 43,2 % al 92,7 %; abcm2ps general pierde 20 notas falsas.
- Detector (abcm2ps): el trozo suelto de barra de semicorchea junto a una plica («A3/2 B1/2») se leía como una nota. Ahora también se descartan las cabezas sueltas bajas (menos del 78 % del área y del 80 % de la altura típicas). Banco abcm2ps general: 96 notas falsas menos (precisión 94,2 % → 97,6 %, compases 53,6 % → 62,7 %).
- Bancos nuevos de gaita: `bench_gaita.py abc` con eeferg/abc-piob (GPL-3) y las muestras CC0 de andyrblank/the-pipers-tunebook, pasadas de .bww a ABC con el nuevo `bww2abc.py`; las melodías sin licencia de ese repositorio entran en el banco privado.
- Detector (gaita): la nota de adorno suelta con corchete (abcm2ps: {e}, {c} en el 4.º o 3.er espacio) medía un poco más del 55 % y se leía como semicorchea. Ahora el umbral es el 60 % del área típica (con anchura menor del 85 %). Y la primera nota de línea en el 4.º espacio con la plica hacia abajo, tras un grupo de adornos, se tomaba por la indicación de compás y se perdía. Banco `escocesa_abc` con 80 piezas: de 6432 notas detectadas (19 falsas y 9 perdidas) a 6413, todas bien; compases 91,6 % → 93,8 %. Banco nuevo de gaita eeferg/bww-abc (GPL-3): 92,3 % → 97,7 % de compases.
- Detector: el puntillo de la nota anterior, junto a la plica hacia abajo de la siguiente, contaba como un corchete (negra con puntillo leída como corchea con puntillo en jigas de gaita). Ahora una barra o corchete tiene que estar unido a la plica. Banco de gaita privado: del 95,9 % al 96,3 % de compases.

## 2.1.1
- Detector (gaita): la alteración pequeña de una nota de adorno (por ejemplo el do♯ de un grupo de adornos) se leía como un silencio de corchea y descuadraba el compás.
- Detector (gaita): la primera nota de una línea sin armadura, con un adorno pegado a la clave, se perdía. En bancos de gaita reales aparecen 11 notas que faltaban.
- Detector (gaita y semicorcheas en general): el hueco en cuña o paralelogramo entre dos barras inclinadas (o entre una barra y una línea) bajo los grupos de semicorcheas se leía como una blanca falsa. En el banco de gaita privado cuadran 4 compases más y desaparecen 5 notas falsas; Mutopia, Essen y Bach pierden alguna nota falsa y ningún banco empeora.
- Banco `bench_gaita.py privada`: los .ly que no incluyen `bagpipe.ly` (lo pone el libro que los recoge) se graban con él; antes salían mal y el banco daba 65,0 % en vez de 95,3 %.

## 2.1.0
- Nuevo: pantalla de inicio de 3 segundos al abrir, con el icono, el nombre, el lema «Tus partituras, nota a nota» y la versión.
- Detector: tresillos de abcm2ps (cifra «3» en cursiva) que no se reconocían, y menos grupos de 4 y 6 falsos. Banco `bench_tresillos.py`: acierto del 76,5 % al 94,2 %.
- Detector: blancas atravesadas por líneas adicionales gruesas (LilyPond), y corchetes y barras de semicorchea con plica corta que se leían como corcheas.
- Manuales (español e inglés) y README al día con lo que detecta ahora el programa.
- Nuevo: **14 instrumentos más para reproducir**, que se descargan de GitHub la primera vez que se eligen y se quedan guardados en el equipo: gaita escocesa (con dos bordones tenores y el bajo), gaita gallega (con ronco), flauta travesera, whistle, flauta dulce, oboe, trompeta, trombón, violín, violonchelo, guitarra, acordeón, coro y voz. Los cuatro de siempre siguen incluidos. En el selector, los que aún no están descargados llevan «↓». Sirven también para el mezclador por voces, la exportación de audio y el MIDI.

## 2.0.0
- Nuevo: **dos voces en un mismo pentagrama**. En un compás con notas de plica arriba y de plica abajo a la vez, cada voz lleva su propio tiempo: suenan a la vez, los avisos ámbar suman cada voz por su lado y en MusicXML salen como voz 1 y voz 2. Una cabeza con plicas hacia arriba y hacia abajo (unísono o intervalo pegado) se reparte entre las dos voces, y la plica de la nota vecina ya no se toma como propia. Prueba sintética (`tools/bench/bench_voices.py`): compases que cuadran del 34 % al 95 %.
- Detector: notas con 4, 5 y 6 líneas adicionales (muy graves o muy agudas) que no se detectaban. Prueba sintética (`bench_ledger.py`): notas encontradas del 90,6 % al 99,6 %, sin notas de más.
- Detector: cambios de compás a «C» (compasillo) y «¢» (partido) a mitad de línea, y cifras de compás pegadas a las líneas que no se reconocían. Prueba sintética (`bench_meter.py`): de 21 a 65 de 69 indicaciones, sin falsos.
- Las partituras de Finale de prueba no cambian (752 de 800 compases bien, mismas notas y figuras; ahora se ven 3 cambios de compás a mitad de línea más). Bancos de verovio, LilyPond, abcm2ps y Mutopia: igual (LilyPond: compases que cuadran del 80,1 % al 80,4 %).

## 1.9.0
- Detector: las barras de corcheas y semicorcheas se cuentan sin las líneas del pentagrama. Cuando una barra caía sobre una línea, una corchea se leía como semicorchea.
- Detector: silencios de negra y de redonda/blanca de otros programas (LilyPond) que no se reconocían. Los bemoles de la armadura no se confunden con silencios.
- Nuevo banco de pruebas con 34 particellas reales del Mutopia Project (`tools/bench/bench_mutopia.py`): compases que cuadran del 68,1 % al 76,7 %. Banco de verovio: altura y duración correctas del 88,7 % al 94,8 %. abcm2ps: duraciones del 84,3 % al 88,7 %. Las partituras de Finale de prueba no cambian.

## 1.8.0
- Detector: las armaduras con varios sostenidos ya no se leen como notas (el cuadrado central del sostenido parecía una blanca y los sostenidos pegados no se reconocían como armadura).
- Detector: la cabecera (clave y armadura) se mide bien aunque haya restos de las líneas antes de la clave o un corchete de casilla por encima.
- Detector: tresillos con un «3» estrecho (sin corchete) y mejor elección de las notas del tresillo (mismas figuras, sin cruzar barras de compás).
- Nuevo: fusas (3 barras): se detecta la 3.ª barra y se pueden elegir como figura (también en MusicXML).
- Nuevo banco de pruebas con partituras reales (`tools/bench/bench_real.py`): 24 melodías de violín del Ryan's Mammoth Collection (1883), grabadas con LilyPond y abcm2ps. Con LilyPond: notas bien leídas de 97,2 % a 99,1 % y duraciones de 96,2 % a 97,2 %. Con abcm2ps: de 92,7 % a 94,6 % y de 81,7 % a 84,3 %. En las partituras de Finale de prueba no empeora nada.

## 1.7.0
- Detector: los dos puntos de una repetición `:|` ya no se toman como puntillo de la nota anterior.
- Detector: reconoce muchas más repeticiones de Finale (puntos pegados a la barra, más pequeños que un puntillo), así que se tocan bien.
- Detector: indicación de compás (también a mitad de línea, p. ej. 2/4 → 6/8): sus cifras ya no se leen como notas. Los avisos ámbar usan la suma de cada zona de compás.
- Detector: la cifra «3» de un tresillo se descartaba por una mancha lejana; y ya no se confunde el final de una ligadura con un «3».
- Detector: el hueco entre dos barras de semicorchea (cerrado por las plicas) ya no se lee como una blanca.
- Corrección: los compases con tresillos podían salir en ámbar por redondeo (5,9999 en vez de 6).
- Partituras de prueba: errores reales de compás de 25 a 15; avisos ámbar que mostraría la app, 8 en total. Banco de pruebas: precisión de 97,5 % a 98,8 % con las mismas notas encontradas.

## 1.6.1
- Corrección del detector: las blancas en un espacio pegadas a las dos líneas del pentagrama a veces no se detectaban (al borrar las líneas se abría su contorno). Ahora se buscan también con las líneas intactas y sólo se aceptan huecos con forma de óvalo, para no confundirlas con huecos entre plicas o dentro de alteraciones. En el banco de pruebas (40 partituras, 3 tamaños) se encuentran ~1,3 % más notas con la misma precisión; en las partituras de prueba aparecen 6 blancas que faltaban y ningún compás empeora.

## 1.6.0
- Nuevo: repeticiones (|: :|) y casillas 1.ª/2.ª: se detectan y se tocan en el orden correcto (también en MIDI y audio).
- Nuevo: selección múltiple (Mayús/Ctrl+clic y rectángulo), «Seleccionar iguales» y propuestas de «Arreglar compás» desde el aviso ámbar.
- Nuevo: silencios editables (duración, puntillo, grupo, borrar y añadir con la tecla R).
- Nuevo: doble puntillo y grupos de 3, 5, 6 y 7 notas (reconocimiento, reproducción, MIDI y MusicXML).
- Nuevo: mezclador por voz (solo, volumen, instrumento propio), metrónomo y cuenta atrás de un compás.
- Nuevo: exportar audio WAV y MP3.
- Nuevo: archivos de proyecto `.nlproj` (guardar y abrir con todas las correcciones) y exportar varios PDF de una vez.
- Nuevo: color y tamaño distintos por voz en el PDF exportado.
- Nuevo: manual y ayuda en inglés (`manual.en.html`), según el idioma de la aplicación.
- Mejora del detector (probado con un banco de 30 partituras generadas con solución conocida, `tools/bench`): cabezas huecas pegadas a una línea, anillo de cabezas finas y cifras de grupo falsas (clave de octava, cabezas huecas).
- Un compás distinto del vecino (cambio de compás de un solo compás) sigue avisándose en ámbar; varios compases seguidos con la misma suma se aceptan.
- Las ligaduras de expresión no se interpretan (no cambian el sonido).

## 1.5.1
- Corrección: al reproducir varias voces, en pantalla solo se marcaban las notas de la voz de abajo. Ahora se marcan las de todas las voces que suenan (el sonido ya era correcto).

## 1.5.0
- Nuevo: el manual de usuario va dentro de la aplicación (botón Manual o tecla F1), siempre de la versión instalada.

## 1.4.1
- Corrección: la aplicación arrancaba en inglés en algunos equipos. Ahora arranca en español (se cambia con el botón EN/ES).

## 1.4.0
- Nuevo: barra del reproductor abajo, con ▶, barra de progreso para saltar, bucle (tecla L), voces, tempo e instrumento.
- Nuevo: avisos en ámbar de los compases que no suman bien, con botones Anterior/Siguiente (teclas , y .).
- Nuevo: el panel izquierdo tiene secciones plegables (Partitura, Texto, Exportar).
- Nuevo: se recuerdan la página y el zoom de cada partitura.
- Mejora: contador en Deshacer/Rehacer, barra de progreso al exportar y aspecto más redondeado.

## 1.3.0
- Mejora: los pentagramas unidos por la barra de compás (varias voces) ahora suenan a la vez, como en Finale, en vez de uno detrás de otro.
- Mejora: nuevo ajuste «Voces que suenan» para oír solo una voz o varias. Vale también para MIDI y MusicXML (una parte por voz).
- Las voces de cada sistema se alinean compás a compás.

## 1.2.1
- Corrección: una plica pegada a una barra de repetición o a un bemol vecino se contaba como semicorchea o fusa.
- Con tus 6 partituras, 661 de 679 compases suman exactamente el compás.

## 1.2.0
- Mejora: detecta blancas inclinadas o finas que antes se escapaban.
- Mejora: detecta el tresillo «3» también cuando está dentro del pentagrama.
- Mejora: cuenta bien las dobles barras (semicorcheas) cuando quedan muy juntas.
- Con tus 6 partituras, 656 de 679 compases suman exactamente el compás (antes 506 de 653).

## 1.1.0
- Mejora: detecta silencios (redonda, blanca, negra, corchea, semicorchea y puntillo); se ven marcados en verde y cuentan en el tiempo.
- Mejora: detecta ligaduras de unión (la segunda nota no se vuelve a tocar y alarga a la primera).
- Mejora: detecta tresillos por la cifra «3» y ajusta su duración.
- Mejora: exportar a MusicXML (MuseScore, Finale, Sibelius…), con compases, silencios, ligaduras, tresillos, armadura y clave.
- Mejora: botones Ligada y Tresillo para corregir a mano.
- Corrección: las barras con plicas largas se contaban mal (muchas corcheas salían como semicorcheas).
- Corrección: el «8» del compás 3/8 aparecía como nota hueca en algunas partituras.
- Con tus 6 partituras, 506 de 653 compases suman exactamente el compás (antes 468).

## 1.0.0
- Mejora: detecta el ritmo de cada nota (blanca, negra, corchea, semicorchea, redonda y puntillo) a partir de la cabeza, la plica, las barras y los puntos.
- Mejora: la reproducción respeta las duraciones; el tempo se da en negras por minuto.
- Mejora: exportar a MIDI (botón MIDI) con el instrumento y el tempo elegidos, y el compás detectado o elegido.
- Mejora: se puede cambiar la duración y el puntillo de la nota seleccionada.
- Límites: aún no se detectan silencios, ligaduras ni tresillos.

## 0.9.0
- Mejora: reproducción de las notas detectadas (▶ o Espacio) con Piano, Saxo, Clarinete y Gaita gallega, y tempo ajustable. Sonidos FluidR3_GM (CC BY 3.0).

## 0.8.0
- Mejora: aviso de nueva versión al arrancar (consulta la última release en GitHub).

## 0.7.0
- Mejora: se puede cambiar la altura de la nota seleccionada (▲▼ o Mayús+↑/↓).

## 0.6.0
- Mejora: detecta pentagramas de línea muy fina (PDFs de MuseScore/Sibelius con líneas tenues).
- Mejora: tolera plicas finas con cortes de 1-2 px, que antes hacían perder notas.
- Mejora: descarta restos de barras de corchea que se confundían con notas.

## 0.5.1
- Corrección: las cifras del compás (p. ej. el «8» de 6/8) se marcaban como notas.
- Corrección: posible desbordamiento al medir el encabezado de un pentagrama.

## 0.5.0
- Mejora: detección de clave (Sol / Fa en 4.ª) y armadura automáticas por pentagrama.
- Mejora: menos falsas notas (óvalos de las dinámicas p / pp, bucle de la clave de Sol).
- Mejora: reconoce notas huecas sobre líneas adicionales.

## 0.4.0
- Mejora: interfaz en inglés y español (botón EN/ES).

## 0.3.0
- Mejora: detecta notas huecas (blancas y redondas).

## 0.2.0
- Mejora: botón Donar con PayPal y código QR.

## 0.1.0
- Primera versión: detección de notas negras y alteraciones, vista previa con corrección manual y exportación a PDF.
