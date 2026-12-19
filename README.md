<p align="center"><img src="docs/img/PAMPA_logo.png" alt="PAMPA Streaming Software" width="520"></p>

<p align="center"><b>Producción Audiovisual Multicámara de Plataforma Abierta</b><br>
Mesa de producción en vivo para Windows, en español, con el flujo de trabajo de una mesa de video (previa, programa, entradas con GO, capas 1-4, T-bar) y el motor de código abierto de OBS Studio por debajo.</p>

<p align="center">🇦🇷 Español · <a href="#english">English below</a></p>

---

## 🌱 Proyecto semilla: buscamos quien tome la posta

PAMPA nació en una **escuela técnica agropecuaria de Santa Fe, Argentina**, con una necesidad concreta: transmitir actos, clases y eventos con varias cámaras, con una mesa simple y linda de usar, **sin pagar licencias**.

Lo armó un docente **sin formación de programador, con ayuda de inteligencia artificial**. Llegó hasta acá: un prototipo que funciona, compila y tiene la mesa completa conectada a OBS. **Para que se convierta en un programa sólido hace falta gente que sepa.** Si te interesa, este proyecto es tuyo también.

### Cómo podés ayudar
- 🦀 **Desarrolladores Rust**: revisar y mejorar el código (`egui`, FFI con `libobs`).
- 🎥 **Gente de OBS / video en vivo**: integración con libobs, plugins, salidas, rendimiento.
- 🧪 **Testers**: probarlo con cámaras reales y contar qué pasa → [anotate acá](../../issues/new?template=quiero-probar.yml).
- 🎨 **Diseño y UX**, 🌍 **traducciones**, 📖 **documentación**.

Leé [CONTRIBUTING.md](CONTRIBUTING.md) y mirá la [hoja de ruta](ROADMAP.md).

## Qué funciona hoy (versión 0.1, alfa)
- Motor **libobs** cargado desde la instalación de OBS Studio (31 o posterior; probado con 33.0.3), con perfil propio que **no toca el OBS del usuario**.
- **Previa y Programa en tiempo real**, Pase rápido, Corte, transiciones (fundido, barrido, deslizar, zoom), **T-bar** manual y **A negro**.
- **Entradas** con botón GO y **capas 1 a 4** por entrada: cámaras, micrófonos, videos, imágenes, títulos y zócalos, captura de pantalla, colores y fuentes de navegador.
- **Mezclador** con vúmetros, volumen y silencio.
- Carga los **plugins de OBS** instalados (filtros y fuentes).
- Guarda y abre **colecciones de escenas en formato OBS**; botón para abrir **OBS completo** con el mismo perfil.
- Reconexión automática de cámaras (probado con webcam USB y teléfono Motorola vía Smart Connect).
- 30 pruebas automáticas.

## Problemas conocidos
- Algunos desplegables (por ejemplo, **"Añadir filtro de OBS…"**) pueden congelar la ventana: consultan a OBS desde el hilo de la interfaz. Ya se corrigió en el diálogo de cámara (de 92 ms a 6 ms por cuadro); falta aplicar la misma solución en el resto.
- Con algunos controladores, la lista de resoluciones de la cámara llega vacía.
- Falta terminar gráficos, transmisión e **instalador** (ver [ROADMAP.md](ROADMAP.md)).
- Solo se probó en **Windows 11**.

## Compilar
Requisitos: Windows 10/11 de 64 bits, [Rust](https://rustup.rs) estable (edición 2024, Rust 1.85 o posterior) y [OBS Studio 31+](https://obsproject.com/download) instalado.

```powershell
git clone https://github.com/LeandroSG623/pampa.git
cd pampa
cargo build --release
.\target\release\pampa.exe
```
Si OBS no está en `C:\Program Files\obs-studio`, indicá la carpeta con la variable `PAMPA_OBS_DIR` (la que contiene `bin`, `data` y `obs-plugins`).

Manual de uso: [docs/MANUAL.md](docs/MANUAL.md).

## Créditos y marcas
PAMPA Streaming Software usa **libobs**, el motor de código abierto de OBS Studio, para la captura, la mezcla, la grabación y la transmisión. PAMPA es un proyecto independiente y **no está afiliado al OBS Project ni avalado por él**. OBS y OBS Studio son marcas registradas de Wizards of OBS LLC. Los nombres de otros productos se usan solo como referencia y pertenecen a sus dueños.

Este proyecto se desarrolló **con ayuda de herramientas de inteligencia artificial**. Todo el código es nuevo y se publica bajo licencia libre.

## Licencia
[GPL-2.0-or-later](LICENSE), la misma que OBS Studio.

---

<a id="english"></a>
## 🇬🇧 English

**PAMPA** is a live production desk for Windows (Spanish UI) with a classic vision-mixer workflow — preview/program, inputs with GO, overlay layers 1–4, T-bar, fade to black, audio mixer — built in Rust (`egui`) on top of **libobs**, the open-source engine of OBS Studio, so all OBS plugins are available.

It was started at a rural agricultural technical school in Santa Fe, Argentina, by a teacher **with no programming background, using AI tools**. It works as a prototype, but it needs **experienced developers to take it further**. Rust devs, libobs/OBS folks, testers, designers and translators are very welcome — see [CONTRIBUTING.md](CONTRIBUTING.md) and the [roadmap](ROADMAP.md).

Build: Windows 10/11 x64, stable Rust (edition 2024), OBS Studio 31+ installed → `cargo build --release`.

PAMPA is an independent project, not affiliated with or endorsed by the OBS Project. OBS and OBS Studio are registered trademarks of Wizards of OBS LLC. License: GPL-2.0-or-later.
