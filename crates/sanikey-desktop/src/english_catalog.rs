//! Explicit English catalog entries for desktop GUI strings.
//!
//! Missing keys return `None`; callers identify untranslated messages explicitly.

#[must_use]
pub(crate) fn lookup(italian: &str) -> Option<&'static str> {
    Some(match italian {
        "Salva e riprendi conserverà lo stato verificabile nella directory locale privata di SaniKey-ng." => {
            "Save and resume will keep the verifiable state in SaniKey-ng's private local directory."
        }
        "Sfondo schermate" => "Screen background",
        "Sfondo campi" => "Field background",
        "Colore principale" => "Accent color",
        "Cartella log" => "Log folder",
        "Aprire un profilo account per iniziare" => "Open an account profile to begin",
        "Completa o scarta i campi guidati incompleti prima di aprire l'editor esterno." => {
            "Complete or discard incomplete guided fields before opening the external editor."
        }
        "Esiste già una sessione di editor esterno per questo documento." => {
            "An external editor session already exists for this document."
        }
        "Il percorso metadata esiste ma non è una cartella." => {
            "The metadata path exists but is not a directory."
        }
        "Impossibile controllare il percorso metadata." => "Cannot inspect the metadata path.",
        "Inserire una chiave non vuota." => "Enter a nonempty key.",
        "Intestazione TOML non valida." => "Invalid TOML header.",
        "La bozza contiene campi guidati incompleti; importazione rifiutata." => {
            "The draft contains incomplete guided fields; import refused."
        }
        "La bozza interna è cambiata dall'apertura dell'editor esterno. Chiudi la sessione e riaprila dalla bozza corrente." => {
            "The internal draft changed after the external editor opened. Close the session and reopen it from the current draft."
        }
        "La cartella metadata è un collegamento simbolico; creazione rifiutata." => {
            "The metadata directory is a symbolic link; creation refused."
        }
        "La chiave esiste già in questa sezione." => "The key already exists in this section.",
        "La posizione del valore TOML non è sicura per una modifica." => {
            "The TOML value location is not safe to edit."
        }
        "Le modifiche si sovrappongono o non corrispondono più al testo corrente." => {
            "The changes overlap or no longer match the current text."
        }
        "Nome del dizionario non valido." => "Invalid dictionary name.",
        "Posizione array TOML non valida." => "Invalid TOML array location.",
        "Posizione della sezione TOML non disponibile." => "TOML section location unavailable.",
        "Questa è una sezione implicita creata da chiavi puntate; aggiungere la voce dall'editor TOML avanzato per evitare di cambiare ambito." => {
            "This implicit section was created by dotted keys; add the entry in the advanced TOML editor to avoid changing its scope."
        }
        "Ricaricare il profilo dal file aggiornato prima di riaprire i documenti dipendenti." => {
            "Reload the profile from the updated file before reopening dependent documents."
        }
        "Salvare o scartare tutte le bozze modificate prima di cambiare il profilo selezionato." => {
            "Save or discard all modified drafts before changing the selected profile."
        }
        "Scegliere sì o no." => "Choose yes or no.",
        " alla riga {line}" => " at line {line}",
        " alla riga {line}, colonna {column}" => " at line {line}, column {column}",
        "Conferma eliminazione file" => "Confirm file deletion",
        "Crea file vuoto selezionato" => "Create selected empty file",
        "Creazione dizionario fallita: {error}" => "Could not create dictionary: {error}",
        "Dizionario creato: {path}. Collega questo percorso nel file Account e applica il profilo." => {
            "Dictionary created: {path}. Link this path in the Account file and apply the profile."
        }
        "Elimina file selezionato…" => "Delete selected file…",
        "Elimina il file selezionato" => "Delete the selected file",
        "File selezionato: {name}" => "Selected file: {name}",
        "Il campo {path} è cambiato mentre era incompleto. Apri di nuovo la sezione e salva la bozza." => {
            "The {path} field changed while incomplete. Reopen the section and save the draft."
        }
        "Il file selezionato sarà eliminato definitivamente. Verifica ambito e percorso prima di confermare." => {
            "The selected file will be permanently deleted. Check its scope and path before confirming."
        }
        "Inserire un numero decimale valido per {path}, oppure salvare la bozza privata per continuare la correzione in TOML avanzato." => {
            "Enter a valid decimal number for {path}, or save the private draft to continue editing in advanced TOML."
        }
        "Inserire un numero intero valido per {path}, oppure salvare la bozza privata per continuare la correzione in TOML avanzato." => {
            "Enter a valid integer for {path}, or save the private draft to continue editing in advanced TOML."
        }
        "Inserire una data/ora TOML valida per {path}, oppure salvare la bozza privata per continuare la correzione in TOML avanzato." => {
            "Enter a valid TOML date/time for {path}, or save the private draft to continue editing in advanced TOML."
        }
        "Metadati · {label}" => "Metadata · {label}",
        "Nessun documento di configurazione modificabile è stato trovato." => {
            "No editable configuration file was found."
        }
        "Nessuna bozza salvata da ripristinare o scartare." => {
            "No saved draft to restore or discard."
        }
        "Nuovo dizionario nella cartella metadata" => "New dictionary in the metadata folder",
        "Percorso: {path}" => "Path: {path}",
        "Posizione TOML non disponibile per {path}." => "TOML location unavailable for {path}.",
        "Punti osservazioni · {name}" => "Observation points · {name}",
        "Ricarica base mantenendo la bozza" => "Reload base and keep draft",
        "Rimuovi campo" => "Remove field",
        "Rimuovi elemento" => "Remove item",
        "Rimuovi record" => "Remove record",
        "Rimuovi sezione" => "Remove section",
        "Rimuovi voce" => "Remove entry",
        "Ripristina bozza" => "Restore draft",
        "Salva bozza privata" => "Save private draft",
        "Salva la bozza corrente oppure scarta le modifiche in memoria prima di ripristinare quella salvata." => {
            "Save the current draft or discard in-memory changes before restoring the saved draft."
        }
        "Salva la bozza o scarta le modifiche prima di scegliere un altro file." => {
            "Save the draft or discard changes before choosing another file."
        }
        "Salva o scarta le bozze degli altri documenti prima di applicare e ricaricare il profilo." => {
            "Save or discard drafts of the other files before applying and reloading the profile."
        }
        "Salva tutte le bozze modificate" => "Save all modified drafts",
        "Scarta bozza salvata" => "Discard saved draft",
        "Scarta modifiche in memoria" => "Discard in-memory changes",
        "Scelta del file" => "Choose file",
        "Seleziona un file" => "Select a file",
        "Sezione {path}" => "Section {path}",
        "Sintassi TOML non valida{location}. L'editor guidato è disattivato finché la bozza non è corretta." => {
            "Invalid TOML syntax{location}. The guided editor is disabled until the draft is corrected."
        }
        "Sintassi e validazione semantica valide." => "Syntax and semantic validation passed.",
        "Sì/No" => "Yes/No",
        "Tabella" => "Table",
        "Testo" => "Text",
        "Tipo" => "Type",
        "Un altro file da cui dipendono queste regole è cambiato. Aprilo e ricarica la base mantenendo la bozza prima di applicare." => {
            "Another file these rules depend on has changed. Open it and reload the base while keeping the draft before applying."
        }
        "Un file di contesto non è più verificabile. Riaprire il profilo prima di applicare." => {
            "A context file can no longer be verified. Reopen the profile before applying."
        }
        "Usa un nome .toml con lettere, numeri, trattini o underscore." => {
            "Use a .toml name with letters, digits, hyphens or underscores."
        }
        "Validazione semantica: {message}" => "Semantic validation: {message}",
        "Valore" => "Value",
        "Verrà creata una struttura vuota da compilare qui sotto." => {
            "An empty structure will be created for you to complete below."
        }
        "nome" => "name",
        "Registrazione log per questa sessione" => "Session logging",
        "Stato: attiva" => "Status: active",
        "Stato: non attiva" => "Status: inactive",
        "Confermo l'avvio di una nuova registrazione e la creazione di un nuovo file." => {
            "I confirm starting a new logging session and creating a new file."
        }
        "Avvia una nuova registrazione" => "Start a new logging session",
        "Confermo di voler registrare contenuti privati per questa sessione." => {
            "I confirm that I want to record private content for this session."
        }
        "Registra eventi operativi senza testo privato della GUI." => {
            "Records operational events without private GUI text."
        }
        "Può registrare dati sanitari, percorsi e altro testo privato mostrato nella GUI." => {
            "May record health data, file paths, and other private text shown in the GUI."
        }
        "Può includere dati privati. La copertura delle funzioni è progressiva e il log può avere omissioni." => {
            "May include private data. Function coverage is incremental and the log may contain omissions."
        }
        "Su sistemi non Unix l'accesso ai log dipende dalle ACL ereditate, non verificate dalla GUI." => {
            "On non-Unix systems, log access depends on inherited ACLs, which the GUI does not verify."
        }
        "Su Windows la ripresa della seduta è disabilitata perché le ACL della directory di stato non sono verificate da SaniKey." => {
            "On Windows, session resume is disabled because SaniKey does not verify the ACLs of the state directory."
        }
        "Durante la copia, nessun altro processo deve modificare il volume." => {
            "While copying, no other process must modify the volume."
        }
        "Durante la build, non modificare il profilo, i documenti o i file di configurazione e sfondo; le modifiche rilevate fanno scartare il risultato." => {
            "During the build, do not modify the profile, documents, configuration files, or background image; detected changes cause the result to be discarded."
        }
        "Ricarica il profilo prima di avviare la build." => {
            "Reload the profile before starting the build."
        }
        "Elaborazione" => "Processing",
        "Chiavetta" => "USB drive",
        "Preflight" => "Preflight",
        "Aiuto" => "Help",
        "Guida" => "Guide",
        "Preflight obbligatorio" => "Required preflight",
        "Completa questo controllo prima di avviare AIFA o Build." => {
            "Complete this check before starting AIFA or Build."
        }
        "Salva seduta e chiudi" => "Save session and exit",
        "Con rsync-preferred si usa rsync se disponibile e la verifica riesce; altrimenti si usa il metodo portabile." => {
            "With rsync-preferred, rsync is used when available and verification succeeds; otherwise, the portable method is used."
        }
        "Riferimenti farmaceutici AIFA" => "AIFA medicine references",
        "FI locale" => "Local leaflet",
        "RCP locale" => "Local product information",
        "disponibile" => "available",
        "assente" => "absent",
        "Data download" => "Download date",
        "non registrata" => "not recorded",
        "nessun documento locale" => "no local document",
        "Conflitti rilevati: {conflicts}" => "Conflicts found: {conflicts}",
        "Importa/aggiorna osservazioni e rileva conflitti" => {
            "Import or update observations and detect conflicts"
        }
        "Importazione delle osservazioni e rilevamento dei conflitti…" => {
            "Importing observations and detecting conflicts…"
        }
        "Strategia di copia USB" => "USB copy strategy",
        "Salva" => "Save",
        "Annulla" => "Cancel",
        "Chiudi" => "Close",
        "Configurazione" => "Settings",
        "Guida all'uso" => "User guide",
        "Informazioni" => "About",
        "Cerca" => "Search",
        "Copia" => "Copy",
        "Conferma" => "Confirm",
        "Persona" => "Person",
        "Persone" => "People",
        "Farmaci" => "Medicines",
        "Osservazioni" => "Observations",
        "Documenti" => "Documents",
        "Nessun documento disponibile." => "No documents available.",
        "Nessuna misurazione disponibile." => "No measurements available.",
        "Errore" => "Error",
        "Attenzione" => "Warning",
        "Predefinito" => "Default",
        "Abilitato" => "Enabled",
        "Disabilitato" => "Disabled",
        "non indicato" => "not specified",
        "non indicata" => "not specified",
        "Annullamento richiesto; attendo il punto sicuro." => {
            "Cancellation requested; waiting for a safe point."
        }
        "Apri un profilo prima di salvare la seduta." => {
            "Open a profile before saving the session."
        }
        "Attendi la conclusione dell’operazione attiva prima di salvare la seduta." => {
            "Wait for the active operation to finish before saving the session."
        }
        "Attendo la fine dell'operazione prima di iniziare una nuova sessione." => {
            "Waiting for the operation to finish before starting a new session."
        }
        "Chiusura forzata; l'operazione attiva potrebbe non aver completato i propri artefatti." => {
            "Forced close; the active operation may not have completed its artifacts."
        }
        "Chiusura in attesa: annullamento richiesto al worker; attendo il completamento." => {
            "Close pending: cancellation requested from the worker; waiting for completion."
        }
        "Applica mostra in anteprima colori, caratteri e lingua senza salvarli. Salva impostazioni GUI conserva le modifiche." => {
            "Apply previews the selected colors, fonts, and language without saving. Save GUI settings to keep the changes."
        }
        "Conferma esplicitamente la destinazione prima della copia." => {
            "Explicitly confirm the destination before copying."
        }
        "Configurazione della GUI" => "GUI settings",
        "Confronta i dati locali con quelli del candidato AIFA; verifica le differenze prima di confermare." => {
            "Compare local data with the AIFA candidate and review differences before confirming."
        }
        "Continua ad attendere" => "Continue waiting",
        "Controlla preflight e anomalie" => "Review preflight and issues",
        "Controllo dei conflitti tra osservazioni…" => "Checking for observation conflicts…",
        "Controllo privacy, metadati, documenti e duplicati…" => {
            "Checking privacy, metadata, documents, and duplicates…"
        }
        "Copia USB in corso; verifica finale in attesa…" => {
            "USB copy in progress; final verification pending…"
        }
        "Copia annullata; il target può essere parziale e può essere riallineato ripetendo la copia." => {
            "Copy cancelled; the target may be partial and can be synchronized by repeating the copy."
        }
        "Copia completata e immagine USB validata sul volume." => {
            "Copy complete and USB image validated on the volume."
        }
        "Dati locali del medicinale" => "Local medicine data",
        "Dimensione carattere editor" => "Editor font size",
        "Dimensione carattere interfaccia" => "Interface font size",
        "Esci" => "Exit",
        "Esci da SaniKey" => "Exit SaniKey",
        "Esterno" => "External",
        "Evento terminale inatteso." => "Unexpected terminal event.",
        "File temporaneo della sessione, visualizzato in sola lettura." => {
            "Temporary session file, shown read-only."
        }
        "I percorsi relativi digitati sono risolti rispetto alla base del profilo." => {
            "Entered relative paths are resolved against the profile base directory."
        }
        "Includi questa persona" => "Include this person",
        "Indica il programma per usare l'editor esterno." => {
            "Choose a program to use the external editor."
        }
        "Lingua dell'interfaccia" => "Interface language",
        "Nessuna persona selezionata: selezionane almeno una." => {
            "No people selected; select at least one."
        }
        "Per avviare il preflight, carica prima un profilo nella scheda Profilo." => {
            "To start preflight, first load a profile in the Profile tab."
        }
        "Persona per dizionari e regole" => "Person for dictionaries and rules",
        "Profilo non caricato." => "No profile loaded.",
        "Programma editor esterno (senza argomenti)" => {
            "External editor program (without arguments)"
        }
        "Programmi installati" => "Installed programs",
        "Registrazione" => "Logging",
        "Registrazione interrotta o incompleta; verifica il file di log." => {
            "Logging stopped or incomplete; check the log file."
        }
        "Risultato importazione osservazioni" => "Observation import result",
        "Salva impostazioni GUI" => "Save GUI settings",
        "Salva le altre bozze prima di ricaricare il profilo." => {
            "Save the other drafts before reloading the profile."
        }
        "Salva o scarta le bozze modificate nella scheda Configurazione prima di chiudere." => {
            "Save or discard edited drafts in the Settings tab before closing."
        }
        "Salvataggio privato della seduta in corso…" => "Saving the private session…",
        "Scegli e conferma un volume Linux per poter copiare l'immagine." => {
            "Choose and confirm a Linux volume before copying the image."
        }
        "Scegli un file account nella scheda Profilo per iniziare a modificare la configurazione." => {
            "Choose an account file in the Profile tab to start editing settings."
        }
        "Verifica del salvataggio della seduta in corso…" => "Verifying the saved session…",
        "Build in corso; l'annullamento viene applicato al termine della persona corrente." => {
            "Build in progress; cancellation takes effect after the current person finishes."
        }
        "Confermo che il volume mostrato è quello corretto e autorizzo l'aggiornamento dei file SaniKey nella sua radice." => {
            "I confirm this is the correct volume and authorize updating SaniKey files at its root."
        }
        "I percorsi o la selezione della sessione sono cambiati. Salva o scarta le bozze prima di aggiornare il contesto." => {
            "Paths or session selection have changed. Save or discard drafts before updating the context."
        }
        "I punti selezionati saranno esclusi dalle serie di osservazioni della build. Le versioni originali restano immutate; la stessa misura può comparire in altri punti derivati, nei documenti originali e nei report di estrazione." => {
            "Selected points will be excluded from the build's observation series. Original versions remain unchanged; the same measurement may appear in other derived points, source documents, and extraction reports."
        }
        "Il colore principale ha poco contrasto con lo sfondo: titoli e collegamenti potrebbero essere poco leggibili." => {
            "The accent color has low contrast against the background; headings and links may be hard to read."
        }
        "Il contrasto fra testo e sfondo dei campi è basso." => {
            "Text contrast against field backgrounds is low."
        }
        "Il contrasto fra testo e sfondo è basso: il testo potrebbe essere difficile da leggere." => {
            "Text contrast against the background is low; text may be hard to read."
        }
        "Il preflight è già disponibile qui sotto; modifica la selezione o ripetilo." => {
            "Preflight is available below; change the selection or run it again."
        }
        "Il profilo o il dizionario sono cambiati esternamente. Salva le bozze e ricarica il contesto prima di applicare altre modifiche." => {
            "The profile or dictionary changed externally. Save drafts and reload the context before applying further changes."
        }
        "Il salvataggio della seduta non supera la verifica; risultati e selezioni non sono stati ripristinati." => {
            "The saved session did not pass validation; results and selections were not restored."
        }
        "L'importazione delle osservazioni è riuscita; la successiva build ha rilevato un errore distinto. Consulta i dettagli nella scheda Build." => {
            "Observation import succeeded; the subsequent build found a separate error. See the Build tab for details."
        }
        "La copia sostituisce i file SaniKey nella radice del volume e rimuove gli artefatti SaniKey obsoleti. Gli altri file del volume restano intatti." => {
            "Copying replaces SaniKey files at the volume root and removes obsolete SaniKey artifacts. Other files on the volume remain untouched."
        }
        "La preparazione e la copia USB del desktop sono disponibili su Linux." => {
            "Desktop USB preparation and copying are available on Linux."
        }
        "La strategia di copia USB configurata non è valida." => {
            "The configured USB copy strategy is invalid."
        }
        "Le ricerche online vengono eseguite fuori dalla finestra. Il riferimento si salva solo dopo conferma e verifica di FI e RCP." => {
            "Online searches run outside the window. A reference is saved only after confirmation and leaflet/product information verification."
        }
        "Le scelte di questa schermata non modificano il file del profilo." => {
            "Choices on this screen do not modify the profile file."
        }
        "Le scelte e i risultati della sessione saranno azzerati. I file salvati non saranno cancellati; eventuali bozze non salvate andranno perse." => {
            "Session choices and results will be cleared. Saved files will not be deleted; unsaved drafts will be lost."
        }
        "Lettura del filesystem e dello spazio libero del volume…" => {
            "Reading the volume filesystem and available space…"
        }
        "Operazione interrotta senza esito; controlla gli artefatti e ripeti la build incrementale." => {
            "Operation stopped without a result; check the artifacts and retry the incremental build."
        }
        "Per creare o modificare il file dei profili usa la scheda Configurazione." => {
            "Use the Settings tab to create or edit the profiles file."
        }
        "Preparazione e validazione dell'immagine USB multi-persona…" => {
            "Preparing and validating the multi-person USB image…"
        }
        "Punti esclusi dalle serie di osservazioni: {count}. La stessa misura può comparire in altri punti derivati, nei documenti originali e nei report di estrazione." => {
            "Points excluded from observation series: {count}. The same measurement may appear in other derived points, source documents, and extraction reports."
        }
        "Ricerca manuale" => "Manual search",
        "Rifai preflight" => "Run preflight again",
        "Salva le bozze modificate nella scheda Configurazione prima di cambiare profilo." => {
            "Save edited drafts in the Settings tab before changing profiles."
        }
        "Salva o scarta le bozze nella scheda Configurazione prima di salvare la seduta; il testo non salvato non viene incluso." => {
            "Save or discard drafts in the Settings tab before saving the session; unsaved text is not included."
        }
        "Scarta le modifiche non salvate alle impostazioni GUI." => {
            "Discard unsaved GUI setting changes."
        }
        "Se FI o RCP non sono disponibili, riprova più tardi confermando nuovamente il candidato." => {
            "If the leaflet or product information is unavailable, try again later by confirming the candidate again."
        }
        "Seduta salvata in modo privato; puoi riprenderla al prossimo avvio." => {
            "Session saved privately; you can resume it the next time you start the app."
        }
        "Il worker del salvataggio si è interrotto; nessuno stato è stato dichiarato salvato." => {
            "The save worker stopped unexpectedly; no state was reported as saved."
        }
        "SaniKey" => "SaniKey-ng",
        "AIFA" => "AIFA",
        "Annulla dopo la persona corrente" => "Cancel after the current person",
        "Apri la guida completa" => "Open the full guide",
        "Apri profilo… (Ctrl+O)" => "Open profile… (Ctrl+O)",
        "Attendi la fine dell'operazione in corso per continuare con USB." => {
            "Wait for the current operation to finish before continuing with USB."
        }
        "Attendi la fine dell'operazione in corso." => "Wait for the current operation to finish.",
        "Avvia build incrementale" => "Start incremental build",
        "Build" => "Build",
        "Build annullata al punto sicuro." => "Build cancelled at a safe point.",
        "Build completata." => "Build complete.",
        "Carattere interfaccia" => "Interface font",
        "Carica un profilo per scegliere le cartelle e avviare i flussi." => {
            "Load a profile to choose folders and start workflows."
        }
        "Caricamento dei farmaci e dei riferimenti AIFA…" => {
            "Loading medicines and AIFA references…"
        }
        "Cerca nome e principio attivo" => "Search by name and active ingredient",
        "Cerca testo" => "Search text",
        "Chiudi senza aggiornare il log" => "Close without updating the log",
        "Chiusura autorizzata senza aggiornamento completo del log." => {
            "Closing without fully updating the log was authorized."
        }
        "Completa tutte le build selezionate prima di preparare l'immagine USB." => {
            "Complete all selected builds before preparing the USB image."
        }
        "Completa tutte le build selezionate prima di preparare un'immagine USB." => {
            "Complete all selected builds before preparing a USB image."
        }
        "Completa le build selezionate prima di preparare un'immagine USB." => {
            "Complete the selected builds before preparing a USB image."
        }
        "Completa un preflight prima di importare le osservazioni." => {
            "Complete a preflight before importing observations."
        }
        "Completa un preflight prima della revisione AIFA." => {
            "Complete a preflight before reviewing AIFA references."
        }
        "Completa un preflight prima della build." => "Complete a preflight before building.",
        "Completa tutti i percorsi delle persone selezionate prima del preflight." => {
            "Complete all paths for the selected people before preflight."
        }
        "Conferma candidato e verifica FI/RCP" => {
            "Confirm candidate and verify leaflet/product information"
        }
        "Conferma nuova sessione" => "Confirm new session",
        "Conferma stato non AIFA" => "Confirm non-AIFA status",
        "Conferma il volume selezionato prima di avviare la copia." => {
            "Confirm the selected volume before starting the copy."
        }
        "Copia, verifica e mostra il risultato" => "Copy, verify, and show the result",
        "Destinazione build" => "Build destination",
        "Disattiva" => "Stop",
        "Editor iniziale" => "Initial editor",
        "Escludi il punto {id}" => "Exclude point {id}",
        "Export USB Linux" => "Linux USB export",
        "File della sessione" => "Session file",
        "File TOML degli account. I percorsi relativi sono risolti rispetto alla base del profilo." => {
            "Account TOML file. Relative paths are resolved against the profile base directory."
        }
        "Filesystem: {} · UUID: {} · liberi: {} byte" => {
            "Filesystem: {} · UUID: {} · free: {} bytes"
        }
        "Forma" => "Form",
        "Guida completa" => "Full guide",
        "Guidato" => "Guided",
        "Importa o aggiorna le osservazioni prima della build; i metadati curati restano invariati." => {
            "Import or update observations before building; curated metadata remains unchanged."
        }
        "Importa/aggiorna osservazioni" => "Import/update observations",
        "Impostazioni salvate" => "Settings saved",
        "Inserisci un testo per la ricerca manuale AIFA." => {
            "Enter text for the manual AIFA search."
        }
        "Inserisci il testo per la ricerca manuale." => "Enter text for the manual search.",
        "Licenza del carattere incorporato" => "Embedded font license",
        "Licenza del programma" => "Software license",
        "Modifica selezione" => "Change selection",
        "Modifiche non salvate" => "Unsaved changes",
        "Nessun candidato da confermare." => "No candidate to confirm.",
        "Nessun duplicato rilevato." => "No duplicates found.",
        "Nuova sessione" => "New session",
        "Percorso immagine:" => "Image path:",
        "Prepara e valida immagine USB" => "Prepare and validate USB image",
        "Profilo" => "Profile",
        "Profilo account" => "Account profile",
        "Ricarica impostazioni salvate" => "Reload saved settings",
        "Ricarica profilo e contesto" => "Reload profile and context",
        "Riepilogo preflight" => "Preflight summary",
        "Rivedi i documenti duplicati" => "Review duplicate documents",
        "Rivedi riferimenti AIFA" => "Review AIFA references",
        "Scegli programma…" => "Choose program…",
        "Scegli un programma" => "Choose a program",
        "Scegli volume Linux…" => "Choose Linux volume…",
        "Scegli…" => "Choose…",
        "Seleziona almeno una persona per avviare il preflight." => {
            "Select at least one person to start preflight."
        }
        "Seleziona almeno una persona prima di avviare la build." => {
            "Select at least one person before starting the build."
        }
        "Seleziona almeno una persona prima di importare le osservazioni." => {
            "Select at least one person before importing observations."
        }
        "Seleziona almeno una persona prima di rivedere i farmaci AIFA." => {
            "Select at least one person before reviewing AIFA medicines."
        }
        "Seleziona almeno una persona prima di importare." => {
            "Select at least one person before importing."
        }
        "Stato registrato: non applicabile ad AIFA." => "Saved status: not applicable to AIFA.",
        "TOML avanzato" => "Advanced TOML",
        "USB" => "USB",
        "Visualizza riepilogo in sola lettura" => "View read-only summary",
        "Worker ancora attivo" => "Worker still active",
        "Aggiungi" => "Add",
        "Aggiungi elemento" => "Add item",
        "Aggiungi file" => "Add file",
        "Aggiungi record vuoto" => "Add empty record",
        "Aggiungi voce" => "Add entry",
        "Applica" => "Apply",
        "Tutti" => "Everyone",
        "Scegli una persona e un file. Per i file comuni a più persone, scegli Tutti." => {
            "Choose a person and a file. For files shared by multiple people, choose Everyone."
        }
        "Seleziona una persona" => "Select a person",
        "Apri file selezionato" => "Open selected file",
        "Apri file con editor esterno" => "Open file in external editor",
        "Seleziona un file disponibile." => "Select an available file.",
        "Configura prima un editor esterno nelle preferenze." => {
            "Configure an external editor in Preferences first."
        }
        "Nessun file modificabile disponibile per questa selezione." => {
            "No editable files are available for this selection."
        }
        "Traccia" => "Trace",
        "Preferenze" => "Preferences",
        "Ripristino default" => "Restore defaults",
        "Contenuto TOML avanzato" => "Advanced TOML content",
        "Crea dizionario vuoto" => "Create empty dictionary",
        "Data e ora" => "Date and time",
        "Data/ora" => "Date/time",
        "Editor esterno" => "External editor",
        "Editor guidato" => "Guided editor",
        "Elenco" => "List",
        "File condivisi o misti" => "Shared or mixed files",
        "File da modificare" => "File to edit",
        "File della persona" => "Person files",
        "File globali" => "Global files",
        "Importa modifiche dall'editor" => "Import changes from editor",
        "Intero" => "Integer",
        "Modifica del file" => "Edit file",
        "Nuova chiave" => "New key",
        "Nuovo campo" => "New field",
        "Nuovo file punti osservazioni" => "New observation-points file",
        "Percorso TOML" => "TOML path",
        "Numero" => "Number",
        "Numero decimale" => "Decimal number",
        "Aiuto per {full_path}" => "Help for {full_path}",
        "Apri editor esterno" => "Open external editor",
        "Apri editor esterno (predefinito)" => "Open external editor (default)",
        "Apri l'aiuto per questo campo" => "Open help for this field",
        "Chiudere la sessione rimuove il file temporaneo e non termina il processo." => {
            "Closing the session removes the temporary file but does not stop the process."
        }
        "Chiudi sessione editor" => "Close editor session",
        "Codice di uscita dell'editor: {code}." => "Editor exit code: {code}.",
        "Completa o correggi i campi numerici e data/ora incompleti. Puoi usare «Scarta modifiche in memoria» per eliminarli." => {
            "Complete or correct incomplete number and date/time fields. Use “Discard in-memory changes” to remove them."
        }
        "Configurazione applicata. Ricaricare il profilo prima di continuare." => {
            "Configuration applied. Reload the profile before continuing."
        }
        "Controllo preliminare valido; la verifica completa viene eseguita all'applicazione." => {
            "Preliminary check passed; full validation runs when you apply the configuration."
        }
        "Crea cartella metadata privata" => "Create private metadata folder",
        "Editor guidato non disponibile con sintassi non valida." => {
            "Guided editor unavailable while the syntax is invalid."
        }
        "File generato: una successiva importazione può sovrascrivere le modifiche." => {
            "Generated file: a later import may overwrite changes."
        }
        "Il file attivo è cambiato dall'apertura. La bozza resta invariata. Ricaricare la base mantiene la bozza senza unione automatica; applicandola, sostituirà le modifiche esterne." => {
            "The active file changed since it was opened. The draft is unchanged. Reloading the base keeps the draft without merging; applying it will replace external changes."
        }
        "Il nome del dizionario deve iniziare con dizionario- e terminare con .toml." => {
            "The dictionary name must start with dizionario- and end with .toml."
        }
        "Il profilo non configura un dizionario di ricerca: la ricerca usa le espansioni predefinite." => {
            "The profile does not configure a search dictionary; search uses the default expansions."
        }
        "La base account o il dizionario è stata ricaricata. Ricarica il profilo e il contesto prima di applicare file dipendenti." => {
            "The account base or dictionary was reloaded. Reload the profile and context before applying dependent files."
        }
        "Le modifiche ai file attivi sono disabilitate mentre un'operazione è in corso." => {
            "Changes to active files are disabled while an operation is running."
        }
        "Modifica i valori e le voci mantenendo invariati i byte delle altre sezioni." => {
            "Edit values and entries while preserving the bytes in other sections."
        }
        "Modifica la bozza privata nell'editor esterno, salvala e poi importa esplicitamente le modifiche." => {
            "Edit the private draft in the external editor, save it, then explicitly import the changes."
        }
        "Conferma l'avviso e digita l'identificatore completo del dispositivo." => {
            "Confirm the warning and enter the complete device identifier."
        }
        "Formattazione USB in corso; le fasi completate saranno indicate in caso di errore…" => {
            "USB formatting in progress; completed stages will be listed if an error occurs…"
        }
        "La guida è disponibile solo in italiano e francese." => {
            "The guide is available only in Italian and French."
        }
        "Ricerca dei dispositivi USB…" => "Searching for USB devices…",
        "Nessun dispositivo USB idoneo trovato." => "No eligible USB device was found.",
        "Dispositivi USB rilevati; verifica seriale e capacità prima di procedere." => {
            "USB devices found; check the serial number and capacity before proceeding."
        }
        "Formattazione completata e verificata: GPT, una partizione exFAT. Fasi: {phases}." => {
            "Formatting completed and verified: GPT, one exFAT partition. Stages: {phases}."
        }
        "Salva o scarta le bozze prima di chiudere l'editor di configurazione." => {
            "Save or discard drafts before closing the configuration editor."
        }
        "cartella utente non disponibile" => "user directory unavailable",
        "i" => "i",
        "Seduta in verifica" => "Checking session",
        "Le modifiche sono temporaneamente sospese; attendi il controllo degli artefatti." => {
            "Changes are temporarily paused while artifacts are checked; please wait."
        }
        "La seduta può contenere selezioni, build concluse e un’immagine USB non ancora copiata." => {
            "The session may contain selections, completed builds, and a USB image that has not yet been copied."
        }
        "Le bozze Configurazione devono essere salvate o scartate prima di uscire: il testo non salvato non viene incluso." => {
            "Configuration drafts must be saved or discarded before exiting; unsaved text will not be included."
        }
        "Esci senza salvare" => "Exit without saving",
        "Verifica o salvataggio in corso; attendi il completamento." => {
            "Verification or saving is in progress; wait for it to finish."
        }
        "Riprendere la seduta salvata?" => "Resume the saved session?",
        "Le scelte dei conflitti saranno riapplicate solo dopo una nuova ricognizione univoca. Una copia su USB non viene considerata verificata al ripristino." => {
            "Conflict choices will be applied again only after a unique rescan. A USB copy is not considered verified when restoring."
        }
        "Riprendi stato valido" => "Resume verified state",
        "Inizia senza riprendere" => "Start without resuming",
        "Configurazione account" => "Account configuration",
        "Sono presenti bozze non salvate: completale o scartale prima di chiudere l'editor." => {
            "Unsaved drafts are present. Complete them or discard them before closing the editor."
        }
        "Nota: la data importata può essere approssimata; controlla la nota e la fonte prima di escludere un punto." => {
            "Note: the imported date may be approximate; check the note and source before excluding an item."
        }
        "Seduta ripresa; una bozza non salvata richiede riapertura manuale." => {
            "Session resumed; an unsaved draft must be reopened manually."
        }
        "Seduta ripresa; scelte conflitti osservazioni da ricontrollare." => {
            "Session resumed; observation conflict choices must be reviewed again."
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::lookup;

    #[test]
    fn catalog_has_explicit_entries_and_does_not_fallback() {
        assert_eq!(lookup("Salva"), Some("Save"));
        assert_eq!(lookup("__UNKNOWN_SYNTHETIC_KEY__"), None);
    }
}
