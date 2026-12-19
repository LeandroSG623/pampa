# Cómo colaborar con PAMPA

¡Gracias por querer sumarte! PAMPA es un proyecto semilla: lo empezó un docente con ayuda de IA y necesita gente con experiencia para crecer. Cualquier aporte suma, grande o chico.

## Formas de ayudar
- **Probar** con cámaras, micrófonos y placas de captura reales, y reportar lo que pasa: [Quiero probar PAMPA](../../issues/new?template=quiero-probar.yml) o [Reportar un error](../../issues/new?template=error.yml).
- **Código**: tomá un issue marcado `good first issue` o `ayuda buscada`, o proponé uno.
- **Revisión**: leer el código y señalar problemas de diseño, seguridad o rendimiento también es una gran ayuda.
- **Diseño, traducciones y documentación**.

## Pautas para el código
- Rust estable, edición 2024. Antes de enviar: `cargo fmt`, `cargo clippy` y `cargo test`.
- **Nunca llames a libobs desde el hilo que dibuja la interfaz**: usá un hilo aparte y guardá los resultados en memoria (ver el diálogo de cámara en `src/properties.rs`).
- No modifiques la instalación ni los perfiles normales de OBS del usuario: PAMPA usa su propio perfil portátil.
- Un cambio por pull request, con una descripción clara de qué hace y cómo lo probaste.

## Reglas del proyecto
- Todo aporte se publica bajo **GPL-2.0-or-later**.
- **No uses el nombre ni el logo de OBS** en la marca del programa, ni código, recursos o información obtenidos de programas privativos (por ejemplo, analizando sus ejecutables). PAMPA se construye solo con código propio y con proyectos de código abierto.
- Se puede usar IA para programar: decilo en el pull request y revisá lo que generó.
- Trato respetuoso siempre. Las conversaciones pueden ser en español o en inglés.

## English
Contributions are welcome in English too. Build with stable Rust (2024 edition), run `cargo fmt`, `cargo clippy` and `cargo test`, never call libobs from the UI thread, don't touch the user's regular OBS profile, and don't use OBS branding or anything derived from proprietary software. All contributions are GPL-2.0-or-later.
