# PAMPA Streaming Software

**PAMPA** significa **Producción Audiovisual Multicámara de Plataforma Abierta**.

PAMPA Streaming Software usa libobs, el motor de código abierto de OBS Studio, para la captura, la mezcla, la grabación y la transmisión. PAMPA es un proyecto independiente y no está afiliado al OBS Project ni avalado por él. OBS y OBS Studio son marcas registradas de Wizards of OBS LLC.

Podés consultar la versión y los créditos en **Ajustes → Acerca de PAMPA** o pulsando **PAMPA** en la esquina superior izquierda.

Mesa de producción para Windows con interfaz en español y motor OBS Studio. La **previa**, en celeste, muestra la próxima entrada. El **programa**, en ciruela, muestra la señal de salida.

## Primer uso

1. Usá Windows de 64 bits con [OBS Studio 31 o posterior](https://obsproject.com/download) instalado. Esta etapa se probó con OBS Studio 33.0.3. Si está en otra carpeta, indicá su ubicación con la variable `PAMPA_OBS_DIR`. Debe apuntar a la carpeta que contiene `bin`, `data` y `obs-plugins`.
2. Abrí `pampa.exe`. Podés practicar con las entradas de ejemplo sin activar la cámara, el micrófono ni una transmisión.
3. Elegí una entrada y pulsá **Pase rápido** para enviarla al programa. El botón **GO** de una tarjeta hace las dos cosas. Para mezclar a mano, arrastrá la barra central.
4. Usá **Guardar** para crear una colección de escenas de OBS en el perfil privado. **Abrir** muestra las colecciones disponibles y permite importar archivos JSON de OBS y proyectos `.pampa`. **Guardar y exportar proyecto .pampa** guarda la colección en el perfil y crea una copia con las referencias a los medios. Al importar un archivo externo, el siguiente guardado crea una copia privada. Los medios permanecen en sus ubicaciones originales.

| Control | Acción inicial |
| --- | --- |
| 1 a 9 | Elegir la entrada de previa |
| Espacio | Corte directo |
| Enter | Pase rápido de 600 ms |
| B | Fundir a negro o volver en 800 ms |
| F11 | Alternar la vista de programa a pantalla completa |

## Práctica de PAMPA con dos cámaras

Elegí **Práctica → Abrir práctica** en la barra superior. En una ventana angosta también podés ir a **Abrir → Práctica · webcam y Smart Connect**. Guardá la mesa anterior antes de cambiar de colección.

| Entrada | Fuente | Al abrir por primera vez |
| --- | --- | --- |
| 1 | Webcam de la notebook | Previa |
| 2 | Motorola mediante Smart Connect Camera o Smart Connect Video | Busca la conexión del teléfono |
| 3 | Video con barras y velero en movimiento | Programa en bucle |
| 4 | Imagen fija de paisaje | Disponible para seleccionar |
| Mezclador | Micrófono de la notebook | Permanece activo al cambiar de cámara |

Activá el modo cámara web en Smart Connect. Si una cámara no está disponible, la tarjeta informa qué falta. La búsqueda se repite en segundo plano y comprueba si siguen llegando cuadros desde la cámara. Si el controlador sigue entregando una imagen de espera, PAMPA puede recibirla como video válido. Para elegir un dispositivo concreto, abrí los ajustes de su tarjeta o pulsá el nombre del canal de micrófono. Al abrir el selector vas a ver **Buscando…** mientras se prepara la lista. **Actualizar** repite la búsqueda. Para fijar otra cámara elegila y pulsá **Aceptar**. **Cancelar** o **Esc** descartan los cambios. Comprobá que la imagen se mantenga al aceptar sin cambios y que el video en Programa siga en movimiento mientras usás el selector.

### Prueba reducida de 30 minutos

1. Comprobá ambas cámaras en Previa sin cambiar Programa. Pasá por las cuatro entradas con GO, Corte, Pase rápido y los cuatro efectos. Frená la barra manual a mitad de camino, volvé al inicio y luego completá el pase.
2. Activá y quitá una entrada distinta en cada capa del 1 al 4. Pulsá **A negro** y **Volver**. Comprobá que regresen la misma imagen y sus capas.
3. Hablá y revisá los medidores del micrófono y el máster. Bajá el volumen, silenciá y volvé a activar el canal. Usá auriculares si activás la escucha.
4. Dejá el video en Programa, desconectá y reconectá el Motorola. Verificá que el video siga en bucle, que la cámara avise si deja de recibir imagen y que se recupere sin reiniciar.
5. Guardá, abrí **OBS completo** desde el indicador de versión y comprobá las cuatro escenas. Cerrá OBS y verificá el regreso a PAMPA. Si algo falla, anotá el control que tocaste y qué mostraban Previa y Programa.

La aprobación de esta práctica habilita la siguiente etapa. La prueba con cuatro cámaras físicas sigue pendiente.

## Ajustes y complementos

La salida inicial es de 1920 × 1080 a 30 cuadros por segundo, con audio estéreo a 48 kHz. Desde **Ajustes → Imagen y sonido** podés elegir la resolución, los cuadros por segundo y la frecuencia de audio. **Guardar y aplicar** reinicia el motor y escribe los valores en el perfil PAMPA. Primero detené las salidas. OBS compone el programa con la resolución elegida. Para mostrar las dos vistas y las miniaturas usa una vista conjunta de 1280 × 720. Las dos ventanas de la mesa muestran 640 × 360 cada una. La resolución de salida es independiente de esas vistas.

**Ajustes → Complementos** indica el origen y el estado de cada módulo encontrado en la instalación y en las carpetas de complementos. Los paneles exclusivos de la ventana de OBS aparecen como **OBS completo**. Algunos módulos requieren equipos o bibliotecas adicionales.

## Entradas y pases

**Añadir entrada** permite elegir cámaras, micrófonos, medios, pantalla o ventana. El apartado **Navegador, NDI y otras fuentes de OBS** muestra los tipos instalados. En los ajustes de una tarjeta se pueden cambiar propiedades y agregar filtros. Los controles especializados de cada complemento pueden requerir OBS completo.

Las escenas de entrada se conectan a las transiciones de OBS. Si falta el complemento de zoom, la cuarta posición usa **Cortina**. La barra manual usa el primer efecto. Las capas pertenecen a la escena de programa y la transición a negro cubre la composición completa.

## Escenas compartidas

Pulsá el número de versión de OBS en la barra superior y elegí **Abrir en OBS completo**. PAMPA guarda la colección, libera el motor y espera al cierre de la copia portátil para volver a cargarla. El perfil y la colección del OBS habitual quedan separados.

El formato de trabajo es el JSON de escenas de OBS. Las tarjetas se guardan como escenas y cada toma guardada incluye sus capas. Las imágenes de ejemplo y los títulos se exportan como PNG. Al abrir una colección de OBS, los ajustes nativos y los datos de los complementos se mantienen en el documento. La vista de PAMPA representa una entrada principal y hasta cuatro capas por toma. Los grupos, las fuentes sin soporte y las transformaciones avanzadas se editan en OBS completo. Las capturas de pantalla se reactivan en los ajustes de la entrada.

## Estado de las etapas

1. PAMPA tiene su propia identidad, licencia y perfil. Los registros de trabajo de Craft Anything permanecen fuera de la aplicación.
2. Se integró el motor de OBS, los ajustes de imagen y sonido, la lista de complementos y las colecciones.
3. La mesa en vivo está en prueba. Quedan la confirmación de la práctica reducida y, más adelante, las cuatro cámaras reales.
4. La validación de gráficos, grabación y transmisión queda en espera de la confirmación de la práctica.
5. El instalador de Windows no se ha publicado ni validado.

## Tiempo del diálogo de cámara

Con la USB2.0 VGA UVC WebCam y las propiedades abiertas se midieron 100 cuadros de la ventana en egui, a 1360 × 808, tras seis cuadros de calentamiento. Se midió el tiempo de preparar los controles y dibujar el diálogo en memoria. La captura de video, la mesa completa y la presentación en pantalla quedan fuera de la medición.

| Tiempo por cuadro | Antes | Con la consulta en segundo plano | Versión final |
| --- | ---: | ---: | ---: |
| Promedio | 92,45 ms | 5,97 ms | 4,15 ms |
| Mediana | 92,93 ms | 5,77 ms | 4,07 ms |
| Percentil 95 | 112,33 ms | 9,83 ms | 6,47 ms |
| Máximo | 168,31 ms | 12,70 ms | 7,03 ms |

[Ver los 100 tiempos en milisegundos](medicion-dialogo.csv). El primer dibujo incluye el inicio de egui y las fuentes. Se midió por separado y tardó 358,71 ms antes, 129,47 ms con la consulta en segundo plano y 105,85 ms en la versión final. La búsqueda continúa en segundo plano. La prueba comprueba que se solicite una sola lista por apertura y que se descarte la respuesta si se cerró el diálogo.

En la prueba automática Windows mostró la webcam y Smart Connect, pero el módulo de captura de OBS no enumeró dispositivos de video. Estos tiempos describen el diálogo con los nombres que informa Windows. Falta verificar la lista de resoluciones y formatos con la señal real. Para probarlo, poné la webcam en Programa, abrí sus opciones, usá **Actualizar**, cancelá un cambio y aceptá sin cambiar nada. La imagen debe continuar sin cortes.

## Compilar y probar

Con Rust estable y Cargo, desde la carpeta que contiene Cargo.toml, ejecutá `cargo build --locked`. El ejecutable queda en `target/debug/pampa.exe`. Usá `cargo test --locked` para las pruebas locales. Las pruebas con la instalación de OBS se ejecutan con `cargo test --locked -- --include-ignored --test-threads=1`.

Para generar una captura sin tomar el foco, ejecutá `target\debug\pampa.exe --screenshot target\ventana.png`. La aplicación guarda la imagen y se cierra.

## Licencia

GPL-2.0-or-later. Consultá [LICENSE](LICENSE) y [Créditos](CREDITS.md).
