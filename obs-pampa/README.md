# Personalización de OBS Studio

PAMPA incluye el tema `frontend/data/themes/PAMPA.ovt`. La copia portátil lo guarda en su propia carpeta de temas. El tema hereda la base Yami de OBS.

`PAMPA.patch` contiene los cambios opcionales de la ventana de escritorio para el código fuente de OBS Studio suministrado al proyecto. Para probarlos, usá una copia de trabajo del código fuente de OBS, verificá el parche con `git apply --check`, aplicalo con `git apply` y copiá el tema en la misma ruta relativa. El parche y el tema se distribuyen bajo GPL-2.0-or-later.

La compilación de la mesa Rust solo requiere el tema. No hace falta editar la instalación de OBS.
