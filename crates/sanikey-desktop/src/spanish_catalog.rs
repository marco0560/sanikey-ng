//! Catálogo explícito de textos de la interfaz en español.

#[must_use]
pub(crate) fn lookup(italian: &str) -> Option<&'static str> {
    Some(match italian {
        "Salva e riprendi conserverà lo stato verificabile nella directory locale privata di SaniKey-ng." => {
            "Guardar y reanudar conservará el estado verificable en el directorio local privado de SaniKey-ng."
        }
        "Sfondo schermate" => "Fondo de pantalla",
        "Sfondo campi" => "Fondo de los campos",
        "Colore principale" => "Color de énfasis",
        "Cartella log" => "Carpeta de registros",
        "Aprire un profilo account per iniziare" => "Abre un perfil de cuenta para empezar",
        "Registrazione log per questa sessione" => "Registro de esta sesión",
        "Stato: attiva" => "Estado: activo",
        "Stato: non attiva" => "Estado: inactivo",
        "Confermo l'avvio di una nuova registrazione e la creazione di un nuovo file." => {
            "Confirmo el inicio de un nuevo registro y la creación de un archivo nuevo."
        }
        "Avvia una nuova registrazione" => "Iniciar un nuevo registro",
        "Confermo di voler registrare contenuti privati per questa sessione." => {
            "Confirmo que deseo registrar contenido privado durante esta sesión."
        }
        "Registra eventi operativi senza testo privato della GUI." => {
            "Registra eventos operativos sin texto privado de la interfaz."
        }
        "Può registrare dati sanitari, percorsi e altro testo privato mostrato nella GUI." => {
            "Puede registrar datos de salud, rutas y otros textos privados mostrados en la interfaz."
        }
        "Può includere dati privati. La copertura delle funzioni è progressiva e il log può avere omissioni." => {
            "Puede incluir datos privados. La cobertura de funciones es progresiva y el registro puede tener omisiones."
        }
        "Su sistemi non Unix l'accesso ai log dipende dalle ACL ereditate, non verificate dalla GUI." => {
            "En sistemas que no son Unix, el acceso a los registros depende de las ACL heredadas, que la interfaz no verifica."
        }
        "Su Windows la ripresa della seduta è disabilitata perché le ACL della directory di stato non sono verificate da SaniKey." => {
            "En Windows, la reanudación de la sesión está deshabilitada porque SaniKey no verifica las ACL del directorio de estado."
        }
        "Durante la copia, nessun altro processo deve modificare il volume." => {
            "Durante la copia, ningún otro proceso debe modificar el volumen."
        }
        "Durante la build, non modificare il profilo, i documenti o i file di configurazione e sfondo; le modifiche rilevate fanno scartare il risultato." => {
            "Durante la compilación, no modifique el perfil, los documentos, los archivos de configuración ni la imagen de fondo; los cambios detectados hacen que se descarte el resultado."
        }
        "Ricarica il profilo prima di avviare la build." => {
            "Vuelva a cargar el perfil antes de iniciar la compilación."
        }
        "Elaborazione" => "Procesamiento",
        "Chiavetta" => "Unidad USB",
        "Preflight" => "Preflight",
        "Aiuto" => "Ayuda",
        "Guida" => "Guía",
        "Preflight obbligatorio" => "Preflight obligatorio",
        "Completa questo controllo prima di avviare AIFA o Build." => {
            "Complete esta comprobación antes de iniciar AIFA o la compilación."
        }
        "Con rsync-preferred si usa rsync se disponibile e la verifica riesce; altrimenti si usa il metodo portabile." => {
            "Con rsync-preferred se usa rsync si está disponible y la verificación tiene éxito; en caso contrario, se usa el método portátil."
        }
        "Salva seduta e chiudi" => "Guardar sesión y salir",
        "Riferimenti farmaceutici AIFA" => "Referencias de medicamentos de AIFA",
        "FI locale" => "Prospecto local",
        "RCP locale" => "Ficha técnica local",
        "disponibile" => "disponible",
        "assente" => "ausente",
        "Data download" => "Fecha de descarga",
        "non registrata" => "no registrada",
        "nessun documento locale" => "ningún documento local",
        "Conflitti rilevati: {conflicts}" => "Conflictos detectados: {conflicts}",
        "Importa/aggiorna osservazioni e rileva conflitti" => {
            "Importar o actualizar observaciones y detectar conflictos"
        }
        "Importazione delle osservazioni e rilevamento dei conflitti…" => {
            "Importando observaciones y detectando conflictos…"
        }
        "Strategia di copia USB" => "Estrategia de copia USB",
        "AIFA" => "AIFA",
        "Annulla dopo la persona corrente" => "Cancelar después de la persona actual",
        "Annullamento richiesto; attendo il punto sicuro." => {
            "Se solicitó la cancelación; esperando un punto seguro."
        }
        "Apri la guida completa" => "Abrir la guía completa",
        "Apri profilo… (Ctrl+O)" => "Abrir perfil… (Ctrl+O)",
        "Apri un profilo prima di salvare la seduta." => {
            "Abre un perfil antes de guardar la sesión."
        }
        "Attendi la conclusione dell’operazione attiva prima di salvare la seduta." => {
            "Espera a que termine la operación activa antes de guardar la sesión."
        }
        "Attendi la fine dell'operazione in corso per continuare con USB." => {
            "Espera a que termine la operación actual para continuar con USB."
        }
        "Attendi la fine dell'operazione in corso." => "Espera a que termine la operación actual.",
        "Attendo la fine dell'operazione prima di iniziare una nuova sessione." => {
            "Espero a que termine la operación antes de iniciar una sesión nueva."
        }
        "Avvia build incrementale" => "Iniciar compilación incremental",
        "Build" => "Compilación",
        "Build annullata al punto sicuro." => "Compilación cancelada en un punto seguro.",
        "Build completata." => "Compilación completada.",
        "Build in corso; l'annullamento viene applicato al termine della persona corrente." => {
            "Compilación en curso; la cancelación se aplicará al terminar con la persona actual."
        }
        "Carattere interfaccia" => "Fuente de la interfaz",
        "Carica un profilo per scegliere le cartelle e avviare i flussi." => {
            "Carga un perfil para elegir las carpetas e iniciar los procesos."
        }
        "Caricamento dei farmaci e dei riferimenti AIFA…" => {
            "Cargando medicamentos y referencias de AIFA…"
        }
        "Cerca nome e principio attivo" => "Buscar por nombre y principio activo",
        "Cerca testo" => "Buscar texto",
        "Chiudi" => "Cerrar",
        "Chiudi senza aggiornare il log" => "Cerrar sin actualizar el registro",
        "Chiusura autorizzata senza aggiornamento completo del log." => {
            "Se autorizó el cierre sin actualizar completamente el registro."
        }
        "Chiusura forzata; l'operazione attiva potrebbe non aver completato i propri artefatti." => {
            "Cierre forzado; puede que la operación activa no haya completado sus artefactos."
        }
        "Chiusura in attesa: annullamento richiesto al worker; attendo il completamento." => {
            "Cierre pendiente: se solicitó la cancelación al proceso; esperando a que termine."
        }
        "Applica mostra in anteprima colori, caratteri e lingua senza salvarli. Salva impostazioni GUI conserva le modifiche." => {
            "Aplicar muestra una vista previa de los colores, las fuentes y el idioma seleccionados sin guardarlos. Guardar la configuración de la interfaz conserva los cambios."
        }
        "Conferma" => "Confirmar",
        "Conferma candidato e verifica FI/RCP" => {
            "Confirmar candidato y verificar prospecto/ficha técnica"
        }
        "Conferma esplicitamente la destinazione prima della copia." => {
            "Confirma explícitamente el destino antes de copiar."
        }
        "Conferma il volume selezionato prima di avviare la copia." => {
            "Confirma el volumen seleccionado antes de iniciar la copia."
        }
        "Conferma nuova sessione" => "Confirmar sesión nueva",
        "Conferma stato non AIFA" => "Confirmar estado no AIFA",
        "Configurazione" => "Configuración",
        "Configurazione della GUI" => "Configuración de la interfaz",
        "Confronta i dati locali con quelli del candidato AIFA; verifica le differenze prima di confermare." => {
            "Compara los datos locales con los del candidato de AIFA y revisa las diferencias antes de confirmar."
        }
        "Continua ad attendere" => "Seguir esperando",
        "Controlla preflight e anomalie" => "Revisar la comprobación previa y las incidencias",
        "Controllo dei conflitti tra osservazioni…" => {
            "Comprobando conflictos entre observaciones…"
        }
        "Controllo privacy, metadati, documenti e duplicati…" => {
            "Comprobando privacidad, metadatos, documentos y duplicados…"
        }
        "Copia" => "Copiar",
        "Copia, verifica e mostra il risultato" => "Copiar, verificar y mostrar el resultado",
        "Copia USB in corso; verifica finale in attesa…" => {
            "Copia USB en curso; pendiente de la verificación final…"
        }
        "Copia annullata; il target può essere parziale e può essere riallineato ripetendo la copia." => {
            "Copia cancelada; el destino puede estar incompleto y se puede sincronizar repitiendo la copia."
        }
        "Copia completata e immagine USB validata sul volume." => {
            "Copia completada e imagen USB validada en el volumen."
        }
        "Dati locali del medicinale" => "Datos locales del medicamento",
        "Destinazione build" => "Destino de compilación",
        "Disattiva" => "Desactivar",
        "Documenti" => "Documentos",
        "Editor iniziale" => "Editor inicial",
        "Errore" => "Error",
        "Esci" => "Salir",
        "Esci da SaniKey" => "Salir de SaniKey",
        "Escludi il punto {id}" => "Excluir el punto {id}",
        "Esterno" => "Externo",
        "Evento terminale inatteso." => "Evento terminal inesperado.",
        "Export USB Linux" => "Exportación USB de Linux",
        "Farmaci" => "Medicamentos",
        "File della sessione" => "Archivo de sesión",
        "Filesystem: {} · UUID: {} · liberi: {} byte" => {
            "Sistema de archivos: {} · UUID: {} · libres: {} bytes"
        }
        "Forma" => "Forma",
        "Guida all'uso" => "Guía de uso",
        "Guida completa" => "Guía completa",
        "Guidato" => "Guiado",
        "Importa o aggiorna le osservazioni prima della build; i metadati curati restano invariati." => {
            "Importa o actualiza las observaciones antes de compilar; los metadatos seleccionados no cambian."
        }
        "Importa/aggiorna osservazioni" => "Importar/actualizar observaciones",
        "Informazioni" => "Acerca de",
        "Inserisci un testo per la ricerca manuale AIFA." => {
            "Introduce texto para la búsqueda manual de AIFA."
        }
        "Inserisci il testo per la ricerca manuale." => "Introduce texto para la búsqueda manual.",
        "Licenza del carattere incorporato" => "Licencia de la fuente integrada",
        "Licenza del programma" => "Licencia del programa",
        "Modifica selezione" => "Modificar selección",
        "Modifiche non salvate" => "Cambios sin guardar",
        "Nessun candidato da confermare." => "No hay candidatos que confirmar.",
        "Nessun documento disponibile." => "No hay documentos disponibles.",
        "Nessuna misurazione disponibile." => "No hay mediciones disponibles.",
        "Nessun duplicato rilevato." => "No se encontraron duplicados.",
        "Nuova sessione" => "Sesión nueva",
        "Osservazioni" => "Observaciones",
        "Persona" => "Persona",
        "Persone" => "Personas",
        "Percorso immagine:" => "Ruta de la imagen:",
        "Predefinito" => "Predeterminado",
        "Prepara e valida immagine USB" => "Preparar y validar imagen USB",
        "Profilo" => "Perfil",
        "Profilo account" => "Perfil de cuenta",
        "Profilo non caricato." => "No se ha cargado ningún perfil.",
        "Ricarica impostazioni salvate" => "Volver a cargar la configuración guardada",
        "Ricarica profilo e contesto" => "Volver a cargar el perfil y el contexto",
        "Riepilogo preflight" => "Resumen de la comprobación previa",
        "Rivedi i documenti duplicati" => "Revisar documentos duplicados",
        "Rivedi riferimenti AIFA" => "Revisar referencias de AIFA",
        "Salva" => "Guardar",
        "Salva impostazioni GUI" => "Guardar configuración de la interfaz",
        "SaniKey" => "SaniKey-ng",
        "Scarta le modifiche non salvate alle impostazioni GUI." => {
            "Descartar los cambios sin guardar de la configuración de la interfaz."
        }
        "Scegli programma…" => "Elegir programa…",
        "Scegli un programma" => "Elegir un programa",
        "Scegli volume Linux…" => "Elegir volumen Linux…",
        "Scegli…" => "Elegir…",
        "Se FI o RCP non sono disponibili, riprova più tardi confermando nuovamente il candidato." => {
            "Si el prospecto o la ficha técnica no están disponibles, vuelve a intentarlo más tarde confirmando de nuevo el candidato."
        }
        "Seleziona almeno una persona per avviare il preflight." => {
            "Selecciona al menos una persona para iniciar la comprobación previa."
        }
        "Seleziona almeno una persona prima di avviare la build." => {
            "Selecciona al menos una persona antes de iniciar la compilación."
        }
        "Seleziona almeno una persona prima di importare le osservazioni." => {
            "Selecciona al menos una persona antes de importar observaciones."
        }
        "Seleziona almeno una persona prima di rivedere i farmaci AIFA." => {
            "Selecciona al menos una persona antes de revisar los medicamentos de AIFA."
        }
        "Seleziona almeno una persona prima di importare." => {
            "Selecciona al menos una persona antes de importar."
        }
        "Stato registrato: non applicabile ad AIFA." => "Estado guardado: no aplicable a AIFA.",
        "TOML avanzato" => "TOML avanzado",
        "USB" => "USB",
        "Visualizza riepilogo in sola lettura" => "Ver resumen de solo lectura",
        "Worker ancora attivo" => "El proceso sigue activo",
        "Annulla" => "Cancelar",
        "Completa le build selezionate prima di preparare un'immagine USB." => {
            "Completa las compilaciones seleccionadas antes de preparar una imagen USB."
        }
        "Completa tutte le build selezionate prima di preparare l'immagine USB." => {
            "Completa todas las compilaciones seleccionadas antes de preparar la imagen USB."
        }
        "Completa tutti i percorsi delle persone selezionate prima del preflight." => {
            "Completa todas las rutas de las personas seleccionadas antes de la comprobación previa."
        }
        "Confermo che il volume mostrato è quello corretto e autorizzo l'aggiornamento dei file SaniKey nella sua radice." => {
            "Confirmo que este es el volumen correcto y autorizo la actualización de los archivos SaniKey en su raíz."
        }
        "Dimensione carattere editor" => "Tamaño de fuente del editor",
        "Dimensione carattere interfaccia" => "Tamaño de fuente de la interfaz",
        "File TOML degli account. I percorsi relativi sono risolti rispetto alla base del profilo." => {
            "Archivo TOML de cuentas. Las rutas relativas se resuelven desde la carpeta base del perfil."
        }
        "File temporaneo della sessione, visualizzato in sola lettura." => {
            "Archivo temporal de sesión, mostrado en modo de solo lectura."
        }
        "I percorsi o la selezione della sessione sono cambiati. Salva o scarta le bozze prima di aggiornare il contesto." => {
            "Las rutas o la selección de sesión han cambiado. Guarda o descarta los borradores antes de actualizar el contexto."
        }
        "I percorsi relativi digitati sono risolti rispetto alla base del profilo." => {
            "Las rutas relativas introducidas se resuelven desde la carpeta base del perfil."
        }
        "I punti selezionati saranno esclusi dalle serie di osservazioni della build. Le versioni originali restano immutate; la stessa misura può comparire in altri punti derivati, nei documenti originali e nei report di estrazione." => {
            "Los puntos seleccionados se excluirán de las series de observaciones de la compilación. Los originales no cambian; la misma medición puede aparecer en otros puntos derivados, documentos originales e informes de extracción."
        }
        "Il colore principale ha poco contrasto con lo sfondo: titoli e collegamenti potrebbero essere poco leggibili." => {
            "El color principal tiene poco contraste con el fondo; los títulos y enlaces pueden ser difíciles de leer."
        }
        "Il contrasto fra testo e sfondo dei campi è basso." => {
            "El contraste entre el texto y el fondo de los campos es bajo."
        }
        "Il contrasto fra testo e sfondo è basso: il testo potrebbe essere difficile da leggere." => {
            "El contraste entre el texto y el fondo es bajo; el texto puede ser difícil de leer."
        }
        "Il preflight è già disponibile qui sotto; modifica la selezione o ripetilo." => {
            "La comprobación previa ya está disponible abajo; cambia la selección o repítela."
        }
        "Il profilo o il dizionario sono cambiati esternamente. Salva le bozze e ricarica il contesto prima di applicare altre modifiche." => {
            "El perfil o el diccionario han cambiado externamente. Guarda los borradores y vuelve a cargar el contexto antes de aplicar cambios."
        }
        "Il salvataggio della seduta non supera la verifica; risultati e selezioni non sono stati ripristinati." => {
            "La sesión guardada no ha superado la validación; no se han restaurado resultados ni selecciones."
        }
        "Il worker del salvataggio si è interrotto; nessuno stato è stato dichiarato salvato." => {
            "El proceso de guardado se interrumpió; no se declaró guardado ningún estado."
        }
        "Impostazioni salvate" => "Configuración guardada",
        "Includi questa persona" => "Incluir a esta persona",
        "Indica il programma per usare l'editor esterno." => {
            "Indica el programa para usar el editor externo."
        }
        "L'importazione delle osservazioni è riuscita; la successiva build ha rilevato un errore distinto. Consulta i dettagli nella scheda Build." => {
            "La importación de observaciones se completó; la compilación posterior detectó otro error. Consulta los detalles en la pestaña Compilación."
        }
        "La copia sostituisce i file SaniKey nella radice del volume e rimuove gli artefatti SaniKey obsoleti. Gli altri file del volume restano intatti." => {
            "La copia reemplaza los archivos SaniKey en la raíz del volumen y elimina los artefactos SaniKey obsoletos. Los demás archivos permanecen intactos."
        }
        "La preparazione e la copia USB del desktop sono disponibili su Linux." => {
            "La preparación y copia USB desde el escritorio están disponibles en Linux."
        }
        "La strategia di copia USB configurata non è valida." => {
            "La estrategia de copia USB configurada no es válida."
        }
        "Le ricerche online vengono eseguite fuori dalla finestra. Il riferimento si salva solo dopo conferma e verifica di FI e RCP." => {
            "Las búsquedas en línea se ejecutan fuera de la ventana. La referencia solo se guarda tras confirmar y verificar el prospecto y la ficha técnica."
        }
        "Le scelte di questa schermata non modificano il file del profilo." => {
            "Las opciones de esta pantalla no modifican el archivo del perfil."
        }
        "Le scelte e i risultati della sessione saranno azzerati. I file salvati non saranno cancellati; eventuali bozze non salvate andranno perse." => {
            "Se borrarán las opciones y los resultados de la sesión. No se eliminarán archivos guardados; se perderán los borradores sin guardar."
        }
        "Lettura del filesystem e dello spazio libero del volume…" => {
            "Leyendo el sistema de archivos y el espacio disponible del volumen…"
        }
        "Lingua dell'interfaccia" => "Idioma de la interfaz",
        "Nessuna persona selezionata: selezionane almeno una." => {
            "No hay personas seleccionadas; selecciona al menos una."
        }
        "Operazione interrotta senza esito; controlla gli artefatti e ripeti la build incrementale." => {
            "La operación se interrumpió sin resultado; revisa los artefactos y repite la compilación incremental."
        }
        "Per avviare il preflight, carica prima un profilo nella scheda Profilo." => {
            "Para iniciar la comprobación previa, carga primero un perfil en la pestaña Perfil."
        }
        "Per creare o modificare il file dei profili usa la scheda Configurazione." => {
            "Usa la pestaña Configuración para crear o modificar el archivo de perfiles."
        }
        "Persona per dizionari e regole" => "Persona para diccionarios y reglas",
        "Preparazione e validazione dell'immagine USB multi-persona…" => {
            "Preparando y validando la imagen USB para varias personas…"
        }
        "Programma editor esterno (senza argomenti)" => {
            "Programa del editor externo (sin argumentos)"
        }
        "Programmi installati" => "Programas instalados",
        "Punti esclusi dalle serie di osservazioni: {count}. La stessa misura può comparire in altri punti derivati, nei documenti originali e nei report di estrazione." => {
            "Puntos excluidos de las series de observaciones: {count}. La misma medición puede aparecer en otros puntos derivados, documentos originales e informes de extracción."
        }
        "Registrazione" => "Registro",
        "Registrazione interrotta o incompleta; verifica il file di log." => {
            "El registro se interrumpió o está incompleto; revisa el archivo de registro."
        }
        "Ricerca manuale" => "Búsqueda manual",
        "Rifai preflight" => "Repetir comprobación previa",
        "Risultato importazione osservazioni" => "Resultado de importación de observaciones",
        "Salva le altre bozze prima di ricaricare il profilo." => {
            "Guarda los demás borradores antes de volver a cargar el perfil."
        }
        "Salva le bozze modificate nella scheda Configurazione prima di cambiare profilo." => {
            "Guarda los borradores editados en la pestaña Configuración antes de cambiar de perfil."
        }
        "Salva o scarta le bozze modificate nella scheda Configurazione prima di chiudere." => {
            "Guarda o descarta los borradores editados en la pestaña Configuración antes de cerrar."
        }
        "Salva o scarta le bozze nella scheda Configurazione prima di salvare la seduta; il testo non salvato non viene incluso." => {
            "Guarda o descarta los borradores de Configuración antes de guardar la sesión; el texto sin guardar no se incluye."
        }
        "Salvataggio privato della seduta in corso…" => "Guardando la sesión de forma privada…",
        "Scegli e conferma un volume Linux per poter copiare l'immagine." => {
            "Elige y confirma un volumen Linux para poder copiar la imagen."
        }
        "Scegli un file account nella scheda Profilo per iniziare a modificare la configurazione." => {
            "Elige un archivo de cuenta en la pestaña Perfil para empezar a modificar la configuración."
        }
        "Seduta salvata in modo privato; puoi riprenderla al prossimo avvio." => {
            "La sesión se guardó de forma privada; podrás reanudarla la próxima vez que inicies la aplicación."
        }
        "Aggiungi" => "Añadir",
        "Aggiungi elemento" => "Añadir elemento",
        "Aggiungi file" => "Añadir archivo",
        "Aggiungi record vuoto" => "Añadir registro vacío",
        "Aggiungi voce" => "Añadir entrada",
        "Applica" => "Aplicar",
        "Tutti" => "Todas las personas",
        "Scegli una persona e un file. Per i file comuni a più persone, scegli Tutti." => {
            "Elige una persona y un archivo. Para los archivos compartidos, elige Todas las personas."
        }
        "Seleziona una persona" => "Selecciona una persona",
        "Apri file selezionato" => "Abrir archivo seleccionado",
        "Apri file con editor esterno" => "Abrir archivo en el editor externo",
        "Seleziona un file disponibile." => "Selecciona un archivo disponible.",
        "Configura prima un editor esterno nelle preferenze." => {
            "Configura primero un editor externo en Preferencias."
        }
        "Nessun file modificabile disponibile per questa selezione." => {
            "No hay archivos editables disponibles para esta selección."
        }
        "Traccia" => "Registro",
        "Preferenze" => "Preferencias",
        "Ripristino default" => "Restablecer valores predeterminados",
        "Contenuto TOML avanzato" => "Contenido TOML avanzado",
        "Crea dizionario vuoto" => "Crear diccionario vacío",
        "Data e ora" => "Fecha y hora",
        "Data/ora" => "Fecha/hora",
        "Editor esterno" => "Editor externo",
        "Editor guidato" => "Editor guiado",
        "Elenco" => "Lista",
        "File condivisi o misti" => "Archivos compartidos o mixtos",
        "File da modificare" => "Archivo que se va a editar",
        "File della persona" => "Archivos de la persona",
        "File globali" => "Archivos globales",
        "Importa modifiche dall'editor" => "Importar cambios del editor",
        "Intero" => "Entero",
        "Modifica del file" => "Editar archivo",
        "Nuova chiave" => "Nueva clave",
        "Nuovo campo" => "Nuevo campo",
        "Nuovo file punti osservazioni" => "Nuevo archivo de puntos de observación",
        "Percorso TOML" => "Ruta TOML",
        "Numero" => "Número",
        "Numero decimale" => "Número decimal",
        "Aiuto per {full_path}" => "Ayuda para {full_path}",
        "Apri editor esterno" => "Abrir editor externo",
        "Apri editor esterno (predefinito)" => "Abrir editor externo (predeterminado)",
        "Apri l'aiuto per questo campo" => "Abrir la ayuda de este campo",
        "Chiudere la sessione rimuove il file temporaneo e non termina il processo." => {
            "Cerrar la sesión elimina el archivo temporal, pero no termina el proceso."
        }
        "Chiudi sessione editor" => "Cerrar sesión del editor",
        "Codice di uscita dell'editor: {code}." => "Código de salida del editor: {code}.",
        "Completa o correggi i campi numerici e data/ora incompleti. Puoi usare «Scarta modifiche in memoria» per eliminarli." => {
            "Completa o corrige los campos numéricos y de fecha/hora incompletos. Puedes usar «Descartar cambios en memoria» para eliminarlos."
        }
        "Configurazione applicata. Ricaricare il profilo prima di continuare." => {
            "Configuración aplicada. Vuelve a cargar el perfil antes de continuar."
        }
        "Controllo preliminare valido; la verifica completa viene eseguita all'applicazione." => {
            "Comprobación preliminar válida; la validación completa se ejecuta al aplicar."
        }
        "Crea cartella metadata privata" => "Crear carpeta privada de metadatos",
        "Editor guidato non disponibile con sintassi non valida." => {
            "El editor guiado no está disponible si la sintaxis no es válida."
        }
        "File generato: una successiva importazione può sovrascrivere le modifiche." => {
            "Archivo generado: una importación posterior puede sobrescribir los cambios."
        }
        "Il file attivo è cambiato dall'apertura. La bozza resta invariata. Ricaricare la base mantiene la bozza senza unione automatica; applicandola, sostituirà le modifiche esterne." => {
            "El archivo activo cambió desde que se abrió. El borrador no cambia. Al volver a cargar la base se conserva el borrador sin combinarlo automáticamente; al aplicarlo, sustituirá los cambios externos."
        }
        "Il nome del dizionario deve iniziare con dizionario- e terminare con .toml." => {
            "El nombre del diccionario debe empezar por dizionario- y terminar en .toml."
        }
        "Il profilo non configura un dizionario di ricerca: la ricerca usa le espansioni predefinite." => {
            "El perfil no configura un diccionario de búsqueda; se usan las expansiones predeterminadas."
        }
        "La base account o il dizionario è stata ricaricata. Ricarica il profilo e il contesto prima di applicare file dipendenti." => {
            "Se volvió a cargar la base de cuentas o el diccionario. Vuelve a cargar el perfil y el contexto antes de aplicar archivos dependientes."
        }
        "Le modifiche ai file attivi sono disabilitate mentre un'operazione è in corso." => {
            "Los cambios en archivos activos están deshabilitados mientras haya una operación en curso."
        }
        "Modifica i valori e le voci mantenendo invariati i byte delle altre sezioni." => {
            "Edita valores y entradas sin cambiar los bytes de las demás secciones."
        }
        "Modifica la bozza privata nell'editor esterno, salvala e poi importa esplicitamente le modifiche." => {
            "Edita el borrador privado en el editor externo, guárdalo y después importa los cambios explícitamente."
        }
        "Conferma l'avviso e digita l'identificatore completo del dispositivo." => {
            "Confirma el aviso e introduce el identificador completo del dispositivo."
        }
        "Formattazione USB in corso; le fasi completate saranno indicate in caso di errore…" => {
            "Formateando el USB; si se produce un error se indicarán las fases completadas…"
        }
        "La guida è disponibile solo in italiano e francese." => {
            "La guía solo está disponible en italiano y francés."
        }
        "Ricerca dei dispositivi USB…" => "Buscando dispositivos USB…",
        "Nessun dispositivo USB idoneo trovato." => "No se encontró ningún dispositivo USB apto.",
        "Dispositivi USB rilevati; verifica seriale e capacità prima di procedere." => {
            "Se detectaron dispositivos USB; comprueba el número de serie y la capacidad antes de continuar."
        }
        "Salva o scarta le bozze prima di chiudere l'editor di configurazione." => {
            "Guarda o descarta los borradores antes de cerrar el editor de configuración."
        }
        "Verifica del salvataggio della seduta in corso…" => "Verificando la sesión guardada…",
        "Conferma eliminazione file" => "Confirmar eliminación del archivo",
        "Crea file vuoto selezionato" => "Crear el archivo seleccionado vacío",
        "Elimina file selezionato…" => "Eliminar el archivo seleccionado…",
        "Elimina il file selezionato" => "Eliminar el archivo seleccionado",
        "Il file selezionato sarà eliminato definitivamente. Verifica ambito e percorso prima di confermare." => {
            "El archivo seleccionado se eliminará definitivamente. Verifica el alcance y la ruta antes de confirmar."
        }
        "Nessun documento di configurazione modificabile è stato trovato." => {
            "No se encontró ningún documento de configuración editable."
        }
        "Nessuna bozza salvata da ripristinare o scartare." => {
            "No hay ningún borrador guardado que restaurar o descartar."
        }
        "Nuovo dizionario nella cartella metadata" => {
            "Nuevo diccionario en la carpeta de metadatos"
        }
        "Ricarica base mantenendo la bozza" => "Recargar la base manteniendo el borrador",
        "Rimuovi campo" => "Eliminar campo",
        "Rimuovi elemento" => "Eliminar elemento",
        "Rimuovi record" => "Eliminar registro",
        "Rimuovi sezione" => "Eliminar sección",
        "Rimuovi voce" => "Eliminar entrada",
        "Ripristina bozza" => "Restaurar borrador",
        "Salva bozza privata" => "Guardar borrador privado",
        "Salva la bozza corrente oppure scarta le modifiche in memoria prima di ripristinare quella salvata." => {
            "Guarda el borrador actual o descarta los cambios en memoria antes de restaurar el guardado."
        }
        "Salva la bozza o scarta le modifiche prima di scegliere un altro file." => {
            "Guarda el borrador o descarta los cambios antes de elegir otro archivo."
        }
        "Salva o scarta le bozze degli altri documenti prima di applicare e ricaricare il profilo." => {
            "Guarda o descarta los borradores de los demás documentos antes de aplicar y recargar el perfil."
        }
        "Salva tutte le bozze modificate" => "Guardar todos los borradores modificados",
        "Scarta bozza salvata" => "Descartar borrador guardado",
        "Scarta modifiche in memoria" => "Descartar cambios en memoria",
        "Scelta del file" => "Selección de archivo",
        "Seleziona un file" => "Seleccionar un archivo",
        "Sezione {path}" => "Sección {path}",
        "Sintassi TOML non valida{location}. L'editor guidato è disattivato finché la bozza non è corretta." => {
            "Sintaxis TOML no válida{location}. El editor guiado se desactiva hasta corregir el borrador."
        }
        "Sintassi e validazione semantica valide." => "Sintaxis y validación semántica válidas.",
        "Sì/No" => "Sí/No",
        "Tabella" => "Tabla",
        "Testo" => "Texto",
        "Tipo" => "Tipo",
        "Un altro file da cui dipendono queste regole è cambiato. Aprilo e ricarica la base mantenendo la bozza prima di applicare." => {
            "Ha cambiado otro archivo del que dependen estas reglas. Ábrelo y recarga la base manteniendo el borrador antes de aplicar."
        }
        "Un file di contesto non è più verificabile. Riaprire il profilo prima di applicare." => {
            "Ya no se puede verificar un archivo de contexto. Vuelve a abrir el perfil antes de aplicar."
        }
        "Usa un nome .toml con lettere, numeri, trattini o underscore." => {
            "Usa un nombre .toml con letras, números, guiones o guiones bajos."
        }
        "Valore" => "Valor",
        "Verrà creata una struttura vuota da compilare qui sotto." => {
            "Se creará una estructura vacía para completar a continuación."
        }
        "nome" => "nombre",
        "File selezionato: {name}" => "Archivo seleccionado: {name}",
        "Dizionario creato: {path}. Collega questo percorso nel file Account e applica il profilo." => {
            "Diccionario creado: {path}. Vincula esta ruta en el archivo Account y aplica el perfil."
        }
        "Creazione dizionario fallita: {error}" => "Error al crear el diccionario: {error}",
        "Punti osservazioni · {name}" => "Puntos de observación · {name}",
        "Metadati · {label}" => "Metadatos · {label}",
        "Percorso: {path}" => "Ruta: {path}",
        " alla riga {line}, colonna {column}" => " en la línea {line}, columna {column}",
        " alla riga {line}" => " en la línea {line}",
        "Validazione semantica: {message}" => "Validación semántica: {message}",
        "Il campo {path} è cambiato mentre era incompleto. Apri di nuovo la sezione e salva la bozza." => {
            "El campo {path} cambió mientras estaba incompleto. Vuelve a abrir la sección y guarda el borrador."
        }
        "Posizione TOML non disponibile per {path}." => {
            "No hay posición TOML disponible para {path}."
        }
        "Inserire un numero intero valido per {path}, oppure salvare la bozza privata per continuare la correzione in TOML avanzato." => {
            "Introduce un número entero válido para {path}, o guarda el borrador privado para continuar corrigiéndolo en TOML avanzado."
        }
        "Inserire un numero decimale valido per {path}, oppure salvare la bozza privata per continuare la correzione in TOML avanzato." => {
            "Introduce un número decimal válido para {path}, o guarda el borrador privado para continuar corrigiéndolo en TOML avanzado."
        }
        "Inserire una data/ora TOML valida per {path}, oppure salvare la bozza privata per continuare la correzione in TOML avanzato." => {
            "Introduce una fecha/hora TOML válida para {path}, o guarda el borrador privado para continuar corrigiéndolo en TOML avanzado."
        }
        "cartella utente non disponibile" => "carpeta de usuario no disponible",
        "i" => "i",
        "Seduta in verifica" => "Verificando la sesión",
        "Le modifiche sono temporaneamente sospese; attendi il controllo degli artefatti." => {
            "Los cambios están pausados temporalmente mientras se verifican los artefactos; espera."
        }
        "La seduta può contenere selezioni, build concluse e un’immagine USB non ancora copiata." => {
            "La sesión puede contener selecciones, compilaciones terminadas y una imagen USB aún sin copiar."
        }
        "Le bozze Configurazione devono essere salvate o scartate prima di uscire: il testo non salvato non viene incluso." => {
            "Los borradores de Configuración deben guardarse o descartarse antes de salir; el texto no guardado no se incluirá."
        }
        "Esci senza salvare" => "Salir sin guardar",
        "Verifica o salvataggio in corso; attendi il completamento." => {
            "La verificación o el guardado están en curso; espera a que terminen."
        }
        "Riprendere la seduta salvata?" => "¿Reanudar la sesión guardada?",
        "Le scelte dei conflitti saranno riapplicate solo dopo una nuova ricognizione univoca. Una copia su USB non viene considerata verificata al ripristino." => {
            "Las selecciones de conflictos solo se volverán a aplicar tras una nueva revisión unívoca. Al restaurar, una copia USB no se considera verificada."
        }
        "Riprendi stato valido" => "Reanudar estado verificado",
        "Inizia senza riprendere" => "Empezar sin reanudar",
        "Configurazione account" => "Configuración de la cuenta",
        "Sono presenti bozze non salvate: completale o scartale prima di chiudere l'editor." => {
            "Hay borradores sin guardar. Complétalos o descártalos antes de cerrar el editor."
        }
        "Nota: la data importata può essere approssimata; controlla la nota e la fonte prima di escludere un punto." => {
            "Nota: la fecha importada puede ser aproximada; revisa la nota y la fuente antes de excluir un punto."
        }
        "Seduta ripresa; una bozza non salvata richiede riapertura manuale." => {
            "Sesión reanudada; hay que volver a abrir manualmente un borrador sin guardar."
        }
        "Seduta ripresa; scelte conflitti osservazioni da ricontrollare." => {
            "Sesión reanudada; hay que volver a revisar las selecciones de conflictos de observaciones."
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::lookup;

    fn literal_arguments<'a>(source: &'a str, marker: &str) -> Vec<&'a str> {
        let mut arguments = Vec::new();
        let mut offset = 0;
        while let Some(relative) = source[offset..].find(marker) {
            let marker_end = offset + relative + marker.len();
            let bytes = source.as_bytes();
            let mut start = marker_end;
            while bytes.get(start).is_some_and(u8::is_ascii_whitespace) {
                start += 1;
            }
            if bytes.get(start) != Some(&b'"') {
                offset = marker_end;
                continue;
            }
            start += 1;
            let mut end = start;
            let mut escaped = false;
            while end < bytes.len() {
                match (bytes[end], escaped) {
                    (b'\\', false) => escaped = true,
                    (b'"', false) => break,
                    (_, _) => escaped = false,
                }
                end += 1;
            }
            assert!(end < bytes.len(), "unterminated string after {marker}");
            arguments.push(&source[start..end]);
            offset = end + 1;
        }
        arguments
    }

    #[test]
    fn catalog_has_explicit_entries_and_no_fallback() {
        assert_eq!(lookup("Salva"), Some("Guardar"));
        assert_eq!(lookup("__UNKNOWN_SYNTHETIC_KEY__"), None);
    }

    #[test]
    fn spanish_catalog_covers_static_editor_text_and_interpolate_calls() {
        let source = include_str!("config_editor.rs");
        let mut keys = literal_arguments(source, "editor_i18n::text(");
        keys.extend(literal_arguments(source, "editor_i18n::interpolate("));
        keys.sort_unstable();
        keys.dedup();
        let missing = keys
            .into_iter()
            .filter(|key| lookup(key).is_none())
            .collect::<Vec<_>>();
        assert!(
            missing.is_empty(),
            "Spanish editor catalog missing: {missing:?}"
        );
    }
}
