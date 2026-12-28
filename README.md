# Helion Sheets

Hoja de cálculo de escritorio para Linux, escrita en Rust con GTK4 y libadwaita. Comparte la cinta compacta de [Docs](https://github.com/exo273/helion-docs) y [Slides](https://github.com/exo273/helion-slides). [Helion Core](https://github.com/exo273/helion-core) aporta el panel de agentes, MCP y Nextcloud.

![Presupuesto trimestral con la fórmula de E7](editor.png)

## Prueba la versión 0.1.0

Abre **Archivo → Presupuesto de ejemplo** o descarga [Presupuesto.xlsx](Presupuesto.xlsx). Cambia B3 de 850 a 900 y pulsa Intro. El total de E7 pasa de 3.733,00 a 3.783,00. Pulsa Ctrl+Z para deshacer.

Para escribir una fórmula, selecciona una celda y empieza con `=`. El editor usa nombres en español, coma decimal y punto y coma entre argumentos. Para sumar una columna, selecciona el rango y pulsa **Σ Autosuma**. Comprueba el destino en la barra de fórmulas y confirma con Intro.

## Funciones

- Libros con varias hojas, pestañas, duplicación, cambio de nombre y eliminación.
- Cuadrícula que dibuja las celdas visibles, selección por arrastre, búsqueda, zoom y temas claro, oscuro y del sistema.
- Barra de fórmulas, referencias entre hojas, recálculo y selector de funciones. El motor de cálculo y el intercambio XLSX usan [IronCalc](https://github.com/ironcalc/IronCalc).
- Copia con ajuste de referencias dentro del libro, pegado tabular, relleno hacia abajo y a la derecha. Suma, promedio y recuento en la barra inferior para selecciones de hasta 50.000 celdas.
- Tamaño y estilo de letra, color y relleno, alineación, combinación de celdas, dimensiones de filas y columnas, números, porcentajes, fechas y moneda.
- Lectura de XLSX y texto delimitado UTF-8. Guardado en XLSX y exportación de los valores visibles de la hoja activa a CSV con punto y coma.

## Teclado

| Teclas | Acción |
| --- | --- |
| Ctrl+N / O / S / Mayús+S | Nuevo, abrir, guardar, guardar como |
| F2 o doble clic | Editar en la barra de fórmulas |
| Intro / Tab / Esc | Confirmar y bajar, avanzar, cancelar |
| Mayús + flechas | Extender selección |
| Ctrl+Inicio / Fin | Ir a A1 o al final del área usada |
| Ctrl+G / F | Ir a una referencia o buscar |
| Ctrl+C / X / V | Copiar, cortar, pegar |
| Ctrl+Z / Y | Deshacer, rehacer |
| Ctrl+B / I / U | Negrita, cursiva, subrayado |

## Alcance de la compatibilidad

Al abrir un archivo externo, el primer guardado requiere una copia. Conserva el original y revisa el resultado antes de usarlo en producción. No se garantiza la conservación de formatos complejos, gráficos, tablas dinámicas ni funciones exclusivas de Excel. XLS y XLSM quedan fuera de esta versión. El CSV pierde estilos y fórmulas. Las operaciones masivas con rangos, incluido el intercambio CSV, tienen un límite de 250.000 celdas. Los libros grandes pueden bloquear la interfaz durante la carga y el recálculo.

## Helion Core

En el panel de la cabecera puedes configurar el chat y vincular un XLSX guardado con Nextcloud. La sincronización trabaja sobre el archivo guardado completo. Guarda los cambios antes de sincronizar. Si habilitas el modo automático, Core comprueba el vínculo cada minuto con la ventana abierta.

El servidor MCP local se ejecuta por stdio con `~/.local/bin/helion-sheets --mcp`. Ofrece `helion_sheets_list`, `helion_sheets_read` y `helion_sheets_suggest`. Abre la aplicación y autoriza el acceso en el panel. Al compartir texto se envían referencias y valores de la hoja activa, hasta las primeras 1.000 filas y 100 columnas, con un corte aproximado de 128 kB. La hoja expuesta cambia al cambiar de pestaña. Revisa el texto sugerido y la celda de destino antes de pegarlo.

## Compilar e instalar

Se necesita Rust con edición 2024, pkg-config, GTK 4.14+, libadwaita 1.5+, Pango, Cairo y libsoup 3. Git debe tener acceso al repositorio privado de Helion Core.

```sh
git clone https://github.com/exo273/helion-sheets.git
cd helion-sheets
export CARGO_NET_GIT_FETCH_WITH_CLI=true
cargo test --locked
cargo build --release --locked
./target/release/helion-sheets --install
```

El instalador coloca el ejecutable en `~/.local/bin`, registra el lanzador y los iconos del usuario e instala un presupuesto de ejemplo. Para probar la interfaz en una sesión gráfica aislada, ejecuta `cargo test --locked editor_smoke -- --ignored`.

Consulta la [hoja de ruta](ROADMAP.md).
