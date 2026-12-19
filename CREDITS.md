# Créditos de PAMPA Streaming Software

**PAMPA** significa **Producción Audiovisual Multicámara de Plataforma Abierta**.

PAMPA Streaming Software usa libobs, el motor de código abierto de OBS Studio, para la captura, la mezcla, la grabación y la transmisión. PAMPA es un proyecto independiente y no está afiliado al OBS Project ni avalado por él. OBS y OBS Studio son marcas registradas de Wizards of OBS LLC.

PAMPA es una mesa de producción independiente. El código propio se distribuye bajo la GNU General Public License, versión 2 o posterior (GPL-2.0-or-later). El texto de la versión 2 está en [LICENSE](LICENSE).

## Motor de producción

[OBS Studio y libobs](https://github.com/obsproject/obs-studio) son obra de sus autores y colaboradores y se distribuyen bajo GPL-2.0-or-later. PAMPA carga el motor y los módulos desde una instalación local de OBS Studio. El perfil portátil queda separado de la instalación habitual. Los módulos y sus dependencias mantienen sus propias licencias.

El tema PAMPA y el parche de la interfaz de escritorio están en [obs-pampa](obs-pampa). El parche modifica la configuración inicial, la barra de herramientas y las etiquetas del modo estudio de OBS. Esos cambios están sujetos a GPL-2.0-or-later. El programa de Rust incluye el tema y usa los binarios instalados. El parche de escritorio es opcional.

## Bibliotecas de la aplicación

- [egui y eframe](https://github.com/emilk/egui) dibujan la mesa y administran la ventana.
- [image](https://github.com/image-rs/image) lee imágenes y guarda capturas en PNG.
- [ab_glyph](https://github.com/alexheretic/ab-glyph) dibuja los textos de ejemplo con las tipografías instaladas en el equipo.
- [Serde](https://serde.rs/) y [serde_json](https://github.com/serde-rs/json) leen y escriben datos del proyecto.
- [rfd](https://github.com/PolyMeilex/rfd) abre los cuadros de selección de archivos.
- [libloading](https://github.com/nagisa/rust_libloading) conecta con la biblioteca de OBS.
- [winit](https://github.com/rust-windowing/winit) aporta la gestión de ventanas.

Las ilustraciones y el sonido de ejemplo se generan en la aplicación. Las fuentes tipográficas del sistema no se redistribuyen. Las versiones de las bibliotecas están en Cargo.lock.
