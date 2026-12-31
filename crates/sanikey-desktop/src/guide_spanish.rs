//! Traducción española completa de la guía operativa sin conexión.

use super::Chapter;

pub(super) const CHAPTERS_ES: &[Chapter] = &[
    Chapter {
        title: "1. Para qué sirve SaniKey-ng",
        body: r#"SaniKey-ng prepara una consulta local de los documentos y de la información configurada para cada persona. El generador trabaja con archivos fuente y metadatos seleccionados, y produce un archivo consultable y una página web estática. La consulta funciona sin conexión y sin instalar SaniKey-ng en el ordenador que abre la memoria USB.

La compilación y la distribución son actividades distintas. La compilación prepara artefactos en la ruta local configurada para cada persona. En el panel «Export USB Linux» se puede ensamblar y validar una imagen para varias personas después de terminar sus compilaciones. Después se elige un directorio existente del volumen Linux, se comprueban el sistema de archivos y el espacio, se confirma expresamente el destino y se inicia la copia y la verificación. El resumen final distingue archivos copiados, reutilizados y eliminados, además de los bytes escritos.

SaniKey-ng no sustituye la evaluación clínica ni convierte las copias en originales autorizados. Los documentos fuente y los metadatos seleccionados siguen siendo la base; las extracciones, vistas previas e informes son derivados. Las vistas previas DICOM no son diagnósticas y los DICOM originales siguen disponibles. El flujo USB integrado solo está disponible en Linux; los soportes físicos y los demás sistemas requieren una cualificación separada."#,
    },
    Chapter {
        title: "2. Personas y aislamiento de datos",
        body: r#"El perfil contiene una o varias personas. Cada persona tiene un identificador estable, un nombre visible y rutas separadas para documentos fuente, metadatos y compilaciones locales. Las personas activadas se validan antes de comenzar: un error de preflight impide iniciar la fase siguiente.

Después del preflight se puede consultar el resumen y revisar documentos duplicados. Las exclusiones elegidas solo afectan a la sesión actual y no modifican los archivos originales.

El modelo mantiene los archivos separados por persona. Los documentos, la caché de extracción, la base de datos, los informes y las páginas generadas de una persona deben permanecer dentro de su perímetro. Al organizar los datos, no se debe usar una carpeta fuente compartida para contenido que pertenece a otra persona. Para obtener una exportación USB ordenada, conserva los documentos originales en el directorio fuente, los TOML seleccionados en `metadata/` y las bases, cachés y páginas en `local_build/`; el ensamblaje crea `patients/<id-persona>/` con `documents/`, `medical_archive.db` y `web/`. Usa un ID estable por persona, conserva los nombres originales y no mezcles personas. `generated/` es ilustrativo; la ruta real del perfil es `local_build`.

Ejemplo de organización puramente sintética:

    profiles/demo/accounts.toml
    patients/demo-person/
      documents/       # fuentes sintéticas de la persona
      metadata/        # información seleccionada y configuración
      generated/       # salida de la compilación local

Estos nombres muestran una organización posible; no son rutas obligatorias. Las rutas reales son las guardadas en el perfil y pueden ser absolutas o resolverse respecto a la base definida por el formato de configuración."#,
    },
    Chapter {
        title: "3. Configuración y metadatos",
        body: r#"El perfil TOML describe los ajustes globales y las personas. Para cada persona se configuran al menos ID, nombre visible, directorio de documentos, directorio de metadatos, directorio de compilación local, estado habilitado y, cuando corresponda, la identidad esperada del volumen. También puede contener ajustes de consulta, filtros de ingestión y referencias a archivos de metadatos.

Ejemplo didáctico con valores inventados:

    [global]
    config_version = 1

    [[person]]
    id = "demo-person"
    display_name = "Persona demostrativa"
    source_documents = "../patients/demo-person/documents"
    metadata_directory = "../patients/demo-person/metadata"
    local_build = "../patients/demo-person/generated"
    usb_uuid = "SINTETICO-SUSTITUIR-SI-ES-NECESARIO"
    enabled = true

No copies este ejemplo como perfil listo para usar: el valor de `usb_uuid` es ficticio y las rutas dependen de la ubicación del archivo. Valida la configuración en la aplicación antes de usarla.

Los metadatos seleccionados tienen prioridad sobre los valores derivados de la extracción. Una corrección manual no debe ser sustituida automáticamente por un resultado extraído. La aplicación de escritorio permite guardar un borrador privado aunque el texto esté incompleto; solo una aplicación válida actualiza el archivo activo. Los archivos de estado y las salidas importadas son generados y una importación posterior puede sobrescribirlos.

En la pestaña «Configuración», para crear un diccionario no configurado, elige un nombre que empiece por `dizionario-` y termine en `.toml`, y pulsa «Crear diccionario vacío». El archivo solo se crea en la carpeta de metadatos de la persona si todavía no existe. Copia la ruta mostrada en el campo del diccionario del archivo Account, aplica y vuelve a cargar el perfil. Para añadir puntos de observación, introduce un nombre `.toml` en «Nuevo archivo de puntos de observación», añádelo y edita y aplica el borrador.

En «Observaciones», «Importar/actualizar observaciones» importa los datos y comprueba conflictos con los puntos seleccionados. Se puede seleccionar «Excluir el punto» para la persona correspondiente y repetir el preflight antes de la compilación. La elección solo vale para la sesión: el punto queda fuera de las series generadas, aunque la medida puede seguir en puntos derivados, documentos originales e informes de extracción. Los archivos seleccionados e importados permanecen intactos.

Para un punto importado desde una hoja de cálculo, el identificador contiene el nombre normalizado de la serie, la fecha, el índice de fuente, el índice de extracción y el índice de fila. Los índices de fuente y extracción empiezan en 1; el de fila es el índice interno más 2. Por ejemplo, `peso-2020-03-01-2-1-4` indica la serie `peso`, la fecha interpretada `2020-03-01`, la segunda fuente, la primera extracción y la fila 4.

En `observation_imports.toml`, las columnas opcionales `local_time` y `time_of_day` pueden asociarse a columnas de la fuente. La hora local usa `HH:MM` o `HH:MM:SS`; la franja acepta `morning`, `midday`, `evening` o `mattina`, `mezzogiorno`, `sera`. Una hora explícita de la celda se conserva. Si una fila contiene dos horas diferentes, la importación informa del error. Los gráficos muestran franjas en posiciones convencionales, no horas medidas; no se deduce ninguna hora de notas libres.

La corrección de conversión temporal de XLS y XLSX se aplica a nuevas importaciones: para sustituir una salida anterior hay que importar de nuevo. La importación borra las exclusiones anteriores y puede sobrescribir salidas generadas."#,
    },
    Chapter {
        title: "4. Guía de instalación",
        body: r#"## Prerrequisitos

Las herramientas necesarias dependen de los formatos que se procesen. La conversión Office requiere Pandoc o LibreOffice según el formato; el OCR de PDF escaneados requiere PDFium y Tesseract con el modelo lingüístico previsto. La aplicación puede iniciarse sin algunos conversores, pero conserva el documento catalogado e informa de que falta su representación derivada.

## Fuentes y preparación

El escaneo visita el directorio fuente en modo de solo lectura, aplica los filtros de inclusión y exclusión configurados y registra los documentos reconocidos. Los duplicados se conservan para el diagnóstico y después se deduplican en la vista usada para procesar. Los archivos comprimidos compatibles pueden pasar a staging; los archivos extraídos son derivados y no sustituyen al contenedor original.

Después del preflight, en la pestaña «AIFA» pulsa «Revisar referencias AIFA» para cargar los medicamentos de las personas seleccionadas. Busca por nombre y principio activo o con texto libre, selecciona un candidato exacto o uno que deba revisarse y confírmalo: SaniKey-ng verifica FI y RCP antes de guardar la referencia. Si falla la verificación, no se guarda la referencia y el error aparece junto al medicamento y en el mensaje general. También se puede indicar explícitamente un estado no AIFA.

Los formatos admitidos dependen del tipo de documento y de las herramientas disponibles. El catálogo actual gestiona texto, PDF, Markdown, HTML, imágenes JPEG/PNG, algunos formatos Office y DICOM. La conversión Office requiere Pandoc o LibreOffice según el formato; el OCR de PDF escaneados requiere PDFium y Tesseract con el modelo lingüístico esperado. Un conversor ausente o fallido puede producir un aviso y dejar catalogado el documento original sin representación derivada.

Las imágenes fuente no reciben OCR directo. En DICOM, los originales siguen disponibles; las vistas previas ayudan a consultar pero no son diagnósticas. Antes de usar el resultado, revisa los avisos de compilación y comprueba que estén presentes los documentos esperados."#,
    },
    Chapter {
        title: "5. Salida de la compilación",
        body: r#"Para cada persona la compilación escribe bajo `local_build`. La estructura principal puede contener:

    generated/                     # ejemplo: local_build
      cache/extracted_text.json    # caché de extracción derivada
      database/medical_archive.db  # base SQLite de consulta
      web/
        index.html                 # entrada estática
        app.js
        style.css
        assets/
      rendered-documents/          # representaciones creadas
      web/data/                    # JSON exportado para el frontend
      manifests/manifest.json      # resumen de la compilación
      reports/build_report.json    # cantidades, duplicados y avisos
      checksums.sha256             # digest de los artefactos locales

La estructura concreta puede incluir resultados de parámetros, material DICOM, documentos renderizados y prospectos. La caché es derivada y está limitada a la persona. Los modos full, validation y OCR forzado no reutilizan la caché.

`manifest.json` informa de la versión del esquema, ID de persona, modo, cantidad de documentos, avisos y fecha de generación. `build_report.json` informa de cantidades, duplicados y mensajes de aviso. `checksums.sha256` contiene los digest de los artefactos locales. Son archivos informativos para inspección y verificación; por sí solos no son un recibo de copia USB.

Ejemplo sintético de `manifests/manifest.json`:

    {
      "schema_version": 1,
      "patient_id": "demo-person",
      "build_mode": "incremental",
      "documents": 2,
      "warnings": 1,
      "generated_at": "2026-01-15T10:30:00Z"
    }

Los ID y valores son ilustrativos, no identifican a ninguna persona ni certifican una compilación real. El esquema del informe puede ampliarse con nuevos campos cuando evolucione el producto.

La barra de progreso combina las personas seleccionadas y las fases terminadas mediante pesos indicativos: el porcentaje no estima el tiempo restante. Durante el OCR de un documento puede quedar sin cambios hasta que termine el documento. El 100 % indica que terminó el procesamiento de las personas seleccionadas; revisa de todos modos el resultado y los avisos.

El frontend estático usa referencias relativas y debe abrirse sin conexión desde `file://`. Esto no demuestra por sí solo que todos los navegadores o soportes hayan sido cualificados."#,
    },
    Chapter {
        title: "6. De la compilación a la memoria USB",
        body: r#"Antes de distribuir, comprueba que el perfil y los metadatos son válidos, que la compilación terminó, que el informe no contiene avisos inesperados y que el frontend local se abre sin conexión. Conserva aparte los originales autorizados y protege los directorios locales, que pueden contener datos de salud.

El panel USB Linux ensambla los resultados de las personas habilitadas en un directorio de imagen nuevo, rechaza destinos existentes o que se superponen con entradas, y valida manifiesto, checksums, enlaces, base de datos y frontend. La raíz contiene `index.html`, `assets/sanikey-logo.svg`, `SANIKEY-MANIFEST.json` y directorios `patients/<person-id>/` con `medical_archive.db`, documentos, frontend, prospectos, documentos renderizados, material técnico y vistas DICOM cuando existen.

Cada persona recibe también `web/usb-info.js` con información de copia, versión y estrategia. La validación comprueba el índice raíz, el manifiesto, los checksums, los artefactos necesarios y los enlaces internos.

La copia Linux actualiza la carpeta `SaniKey` del volumen seleccionado: los archivos que contiene pueden sustituirse o eliminarse, mientras los demás archivos del volumen se conservan. El volumen debe estar montado y la raíz de destino debe existir. Antes de copiar se leen montaje, sistema de archivos, UUID y espacio disponible, y se aplican el UUID configurado, el requisito exFAT y el margen mínimo de espacio. La sincronización rechaza árboles superpuestos y enlaces simbólicos, verifica los archivos escritos y elimina archivos obsoletos solo dentro del contenido gestionado de SaniKey-ng; los demás archivos del volumen quedan intactos. La interfaz exige confirmación explícita y muestra el resultado de la verificación. Abre `SaniKey/index.html` en el volumen; las copias anteriores en la raíz no se eliminan.

La imagen contiene documentos e información sanitaria. El manifiesto incluye IDs y nombres visibles, UUID configurados y checksums; `usb-info.js` incluye el UUID de la persona y detalles de generación. Protege el soporte y la imagen temporal como datos privados, verifica el destino antes de autorizar la copia y no compartas esos archivos en logs o informes públicos.

La aplicación y la compilación USB de esta GUI son específicas de Linux. Los volúmenes USB físicos y Windows y macOS aún requieren cualificación; las pruebas con directorios temporales no son evidencia sobre soportes reales. La consulta estática no necesita un servicio local en el ordenador que abre el índice."#,
    },
    Chapter {
        title: "7. Avisos, errores y reanudación",
        body: r#"La compilación puede terminar con avisos no bloqueantes, por ejemplo si falta un conversor externo o no puede producir un derivado válido. Lee `reports/build_report.json` y el resumen mostrado por la aplicación; el número de avisos por sí solo no permite saber si el contenido esperado está completo.

Si una persona falla durante `build_all`, se conservan las salidas de las personas ya terminadas para una reanudación incremental. No borres manualmente la salida para «empezar desde cero» sin saber qué archivos son generados y cuáles son autorizados. La caché puede invalidarse o excluirse según el modo de compilación; las fuentes permanecen separadas.

Al salir de la aplicación de escritorio, espera a que termine cualquier operación activa antes de elegir «Guardar sesión y cerrar»; no se puede guardar mientras haya un trabajador activo. Guarda o descarta primero los borradores de Configuración; el texto sin guardar no se incluye. La aplicación guarda las selecciones verificables, las compilaciones terminadas y la imagen USB para reanudarlas más adelante. Al iniciar de nuevo, comprueba el perfil y las huellas de entrada y pide confirmación antes de restaurar. Si cambian las entradas, invalida los resultados de compilación afectados y la imagen USB; vuelve a detectar los conflictos de observaciones y exige validar de nuevo cualquier copia USB. «Salir sin guardar» cierra sin crear una instantánea. El guardado y la reanudación de sesión están desactivados en Windows porque no se verifican las ACL privadas del directorio.

Ante un error, registra la persona seleccionada, la fase, el código y el mensaje de diagnóstico sin copiar contenido clínico en tickets o logs compartidos. El logging diagnóstico y el trace pueden contener datos privados y requieren activación deliberada; al iniciar están desactivados. Usa solo fixtures sintéticas en informes públicos."#,
    },
    Chapter {
        title: "8. Glosario y límites",
        body: r#"Compilación: procesamiento local de una persona que produce una base de datos, exportación, frontend e informes.

Metadatos seleccionados: información suministrada o corregida por el operador, autorizada frente a valores derivados.

Derivado: archivo producido por extracción, conversión, vista previa o generación. Puede recrearse y no sustituye al original.

Manifiesto: resumen estructurado de una compilación. No es un certificado de distribución.

Frontend sin conexión: páginas estáticas y recursos locales que no requieren un servicio SaniKey-ng; la salida esperada puede abrirse desde file://.

USB: el producto final debe copiarse y verificarse en el volumen esperado. El ensamblaje completo y el flujo con soporte físico todavía no están cualificados en esta versión.

Esta guía describe funciones implementadas y límites de cualificación conocidos. No certifica que todos los conversores estén disponibles ni que Windows, macOS o soportes USB reales estén cualificados."#,
    },
    Chapter {
        title: "9. Guía, registro, preferencias e información",
        body: r#"«Guía», «Registro», «Preferencias» e «Información» son pestañas separadas en la navegación lateral. «Guía» abre este manual en una ventana independiente con índice navegable. «Registro» contiene los controles de logging; «Información» muestra la versión y las licencias. «Preferencias» abre ajustes personales independientes de los perfiles: idioma, fuente, tamaños de interfaz y editor, colores del texto y fondos. Pulsa «Aplicar» para activar al instante los ajustes y el idioma sin guardarlos. Pulsa «Guardar configuración GUI» para conservarlos. «Restablecer valores predeterminados» restaura y aplica de inmediato los valores predeterminados sin guardarlos; pulsa Guardar si quieres conservarlos. El control avisa de un contraste bajo.

La preferencia «Editor inicial» ofrece modos guiado, TOML avanzado y externo. Al elegir el editor externo se puede indicar el programa que debe iniciarse. Desde la pestaña Configuración pulsa «Abrir editor externo»: SaniKey-ng prepara un archivo temporal privado y se lo pasa al programa. El editor puede permanecer abierto. Guarda allí los cambios y pulsa «Importar cambios del editor» para cargarlos explícitamente en el borrador de SaniKey-ng. Este paso no aplica el borrador al perfil. Revisa y valida el texto importado antes de pulsar «Aplicar». «Cerrar sesión del editor» elimina el archivo temporal, pero no termina el programa externo.

En la pestaña «Registro», elige «Eventos», «Diagnóstico» o «Trace completo», y después «Iniciar una nueva registración». Diagnóstico y Trace completo pueden registrar datos de salud, rutas y otro texto privado visible en la GUI: marca primero la confirmación explícita de esta sesión. Eventos no registra texto privado de la GUI. Para parar pulsa «Desactivar»; no se puede cambiar el nivel mientras haya una actividad en curso.

El logging está desactivado al iniciar, se limita a la sesión y no reconstruye acciones anteriores. Trace y diagnóstico tienen cobertura progresiva y pueden omitir información. Trata los archivos de log como datos privados y revisa su contenido antes de compartirlos."#,
    },
    Chapter {
        title: "10. Archivos de configuración y errores",
        body: concat!(
            r#"## Archivos y formatos

### `accounts.toml`
Contiene ajustes globales y personas. Define las rutas y referencias de las que dependen los demás archivos.

### Diccionario de búsqueda
El archivo TOML indicado por `search.dictionary` contiene términos canónicos, sinónimos y meses. La ruta puede ser global o específica de una persona; las reglas de parámetros hacen referencia a sus términos.

### Reglas de parámetros compartidas
El archivo compartido se llama `parameters.toml` junto al diccionario; sin diccionario se prevé `metadata/parameters.common.toml`. Estas reglas son la base de las personas que las usan.

### Reglas de parámetros de la persona — `parameters.toml`
El archivo de la carpeta metadata de la persona añade o sustituye reglas compartidas con los mismos ID. Los términos deben existir en el diccionario configurado.

### `problems.toml`
Contiene problemas seleccionados de la persona. Otros metadatos hacen referencia a sus ID.

### `medications.toml`
Contiene medicamentos seleccionados y los ID usados por terapias y prospectos.

### `medication_leaflets.toml`
Vincula medicamentos con archivos FI/RCP locales y registra casos AIFA no disponibles; `medication_id` debe referirse a `medications.toml`.

### `therapies.toml`
Describe terapias y referencias a medicamentos; comprueba ID y fechas junto con `medications.toml`.

### `procedures.toml`
Contiene procedimientos seleccionados con ID únicos y fechas opcionales.

### `observations.toml`
Contiene observaciones seleccionadas de la persona. No las confundas con las importadas.

### `observations/series.toml`
Define series y unidades para los puntos de observación. Los archivos de puntos en `observations/` deben usar ID de series existentes.

### `observation_imports.toml`
Asocia fuentes y columnas con series y puntos importados. Depende de `accounts.toml`, la carpeta de documentos y las series; la salida de importación se mantiene aparte.

### `timeline_events.toml`
Contiene eventos seleccionados y referencias a documentos; mantén estables los ID.

### `document_tags.toml`
Asocia etiquetas con ID de documentos detectados; revisa las referencias al cambiar fuentes o filtros.

### `clinical_summary.toml`
Contiene el resumen clínico seleccionado, separado de los resúmenes y resultados generados.

### Puntos de observación y estado de importación
Los archivos de puntos en `observations/` se detectan dinámicamente. `observations/import_state.toml`, `observations/imported/import_state.toml`, `observations/imported/series.toml` y `observations/imported/points.toml` son estado o salida del importador; no los edites para corregir las fuentes.

## Dependencias y orden recomendado

    accounts.toml
        ↓ define rutas y referencias
    archivos seleccionados y parámetros de la persona
        ↓ usan los ID y directorios configurados
    observation_imports.toml
        ↓ lee fuentes y genera resultados derivados
    preflight → importación → build → validar exportación USB

`accounts.toml` es el perfil principal, con `[global]` y entradas `[[person]]`. La versión del esquema es `global.config_version`; `global.repository_version` se acepta como alias compatible. Cada persona define `id`, `display_name`, `source_documents`, `metadata_directory`, `local_build`, `enabled` y opcionalmente `usb_uuid`; las rutas relativas parten del directorio del perfil o de la raíz del repositorio cuando el archivo está bajo `config/`. Las rutas de fuentes, metadatos y salidas deben permanecer separadas.

Las secciones globales `[global.ui]`, `[global.search]`, `[global.ingestion]` y `[global.usb]` proporcionan valores predeterminados. Las secciones `ui` y `search` de una persona sobrescriben los valores globales; sus listas `ingestion.exclude_patterns` e `include_patterns` se añaden a las globales. UI acepta `accent_color` `#rrggbb`, densidad `compact`/`comfortable`, `default_tab`, `timeline_order`, `document_link_mode` `usb-relative`, `subtitle`, `background_image` y `background_opacity` de 0 a 1. Los valores predeterminados incluyen color `#2563eb`, densidad `comfortable`, pestaña `documents`, orden `desc`, enlaces `usb-relative`, subtítulo «Archivo sanitario personal» y opacidad `0.1`. Search usa `dictionary` y `advanced_index_warning_mb`; USB usa `usb_uuid`, `require_exfat`, `min_free_space_mb` y `copy_strategy` (`portable` o `rsync-preferred`). Las claves desconocidas se rechazan.

El diccionario indicado por `search.dictionary` es TOML con mapas `terms` y `months`; cada clave canónica tiene una lista de expansiones. Es opcional. Los filtros son patrones de rutas, no expresiones regulares.

Los metadatos seleccionados incluyen `clinical_summary.toml`, `document_tags.toml`, `medication_leaflets.toml`, `medications.toml`, `observations.toml`, `observation_imports.toml`, `procedures.toml`, `problems.toml`, `therapies.toml` y `timeline_events.toml`. `observation_imports.toml` asocia columnas fuente con campos como `local_time` (`HH:MM` o `HH:MM:SS`) y `time_of_day` (`morning`, `midday`, `evening` o equivalentes italianos). Los datos importados y las salidas son derivados; los archivos seleccionados son entradas de referencia. No inventes claves: usa el editor guiado o una plantilla vacía.

En los metadatos, `clinical_summary.toml` admite `summary`; `document_tags.toml` usa `[tags]`; cada `[[problem]]` requiere `id` y `title`; cada `[[medication]]` requiere `id` y `name`; cada `[[leaflet]]` requiere `medication_id`, `codice_sis` y `aic6`, mientras `downloaded_at` y `source_fingerprint` son opcionales. `[[unavailable]]` requiere `medication_id` y acepta `reason = "non_aifa"`. Terapias, procedimientos, observaciones y eventos usan los campos documentados por sus esquemas y no deben deducir fechas clínicas de notas libres.

`observation_imports.toml` exige una matriz `series` y `source`; cada `[[source]]` exige `path` y una extracción con `series_id` y `[source.columns]`. Las opciones incluyen `sheet`, `header_row`, `header_rows`, `data_start_row`, `fill_down`, `layout`, `matrix`, `note_columns`, `note_join`, `static_note`, `date_policy`, `skip_invalid_dates` y `compound_value` con `column` y `pattern`. Los roles incluyen `date`, `numeric_value`, `text_value`, `systolic`, `diastolic`, `pulse`, `local_time` y `time_of_day`. Las rutas relativas se resuelven respecto a `source_documents`; los archivos CSV y hojas compatibles son los únicos admitidos. En `parameters.toml`, los formatos permitidos son `integer`, `decimal-comma`, `decimal-point`, `grouped-comma-decimal-point` y `grouped-point-decimal-comma`; cada conversión tiene `from_unit`, `to_unit`, `multiplier` y `offset`. El validador rechaza claves desconocidas, campos obligatorios ausentes, enumeraciones no admitidas e intervalos invertidos.

Para `layout = "repeating_matrix"`, `matrix.year`, `matrix.start_month` y `matrix.date_column_start` deben ser números; este último indica la primera columna de fecha, numerada desde 1. `matrix.value_rows` es una lista no vacía de etiquetas de filas de valores. `matrix.block_height` indica la altura del bloque y, por defecto, es el número de etiquetas más uno. `matrix.date_column`, `matrix.label_column` y `matrix.value_column` nombran las columnas virtuales usadas por las extracciones y tienen como valores predeterminados `Data`, `label` y `value`. El mes avanza cuando el día disminuye en el encabezado. Con `date_policy = "year_start"` o `"period_start"`, las fechas asignadas son aproximadas y convencionales, no prueban el día de la medición; `exact` exige una fecha reconocible.

Las preferencias de escritorio son privadas, independientes del perfil y no son necesarias para el generador. Los borradores TOML pueden guardarse incompletos, pero solo se aplican después de validar. Comprueba encabezados, identificadores y referencias; si el archivo activo cambió externamente, vuelve a cargarlo y compáralo antes de aplicar.

## Mensajes y errores

El panel clasifica los resultados como configuración, privacidad o USB. «Cancelada» indica una solicitud cooperativa; el destino puede haber quedado parcialmente actualizado, así que comprueba el volumen antes de repetir. Los avisos de compilación no bloquean el resultado: consulta el informe de la persona y revisa qué derivados faltan.

Para un TOML de perfil o metadatos, una sintaxis, clave, valor o campo inválido impide analizarlo: corrige la línea indicada y valida de nuevo. Un ID duplicado o una referencia ausente exige IDs únicos y referencias actualizadas. Una ruta ausente, ilegible, superpuesta o un destino ya existente requiere corregir ruta y permisos sin mover las fuentes. En una importación, comprueba nombres de columnas, formatos de fecha/hora y conflictos con puntos seleccionados; no atribuyas significado clínico a una fecha interpretada inesperadamente.

En una compilación, los errores de lectura, conversión o base de datos indican un archivo inaccesible, un conversor ausente o fallido, o un artefacto inválido; consulta el informe técnico y repite después de corregir. En USB, una fuente o manifiesto inválido exige validar o ensamblar de nuevo; el espacio insuficiente exige liberar espacio más allá del margen configurado; un UUID, sistema de archivos, montaje o identidad modificados exige detenerse y seleccionar de nuevo el volumen. Tras un error de copia o verificación, consulta el resumen y repite en el mismo volumen. La copia en la carpeta `SaniKey` conserva los demás archivos del volumen.

El suplemento italiano `guide_error_reference_it.md` reúne los errores con ID estable inventariados y las soluciones verificadas, además de mensajes sin ID y categorías de detalles dinámicos revisadas. Las pruebas comparan los ID literales conocidos entre el código fuente y la guía; no demuestran integridad formal ni validan cada solución. Las rutas, causas del sistema operativo y detalles de servicios, UDisks/polkit, conversores y bibliotecas siguen siendo variables y no se enumeran exhaustivamente. Lee el mensaje completo en su contexto; anota fase, código y remedio probado. No compartas rutas personales, logs de diagnóstico ni datos de salud. Si un detalle externo no está claro, revisa permisos, espacio y archivos fuente, y conserva localmente el mensaje completo para soporte."#,
            "\n\n",
            include_str!("guide_error_reference_it.md")
        ),
    },
];

#[cfg(test)]
mod tests {
    use super::CHAPTERS_ES;

    #[test]
    fn la_guia_espanola_contiene_todos_los_capitulos_y_referencias_tecnicas() {
        assert_eq!(CHAPTERS_ES.len(), 10);
        for chapter in CHAPTERS_ES {
            assert!(!chapter.title.trim().is_empty());
            assert!(!chapter.body.trim().is_empty());
            assert!(!chapter.title.contains("What SaniKey-ng"));
            assert!(!chapter.body.contains("The build"));
        }
        for token in [
            "accounts.toml",
            "observation_imports.toml",
            "medical_archive.db",
            "SANIKEY-MANIFEST.json",
            "source_fingerprint",
            "local_time",
            "time_of_day",
            "non_aifa",
        ] {
            assert!(
                CHAPTERS_ES
                    .iter()
                    .any(|chapter| chapter.body.contains(token)),
                "La guía española perdió la referencia técnica {token}"
            );
        }
    }
}
