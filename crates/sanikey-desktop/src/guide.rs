//! Guida operativa integrata, consultabile senza rete.
//!
//! Il chiamante mantiene `GuideState` tra i frame e invoca
//! [`GuideState::ui_in_language`] nella viewport indipendente quando l'utente
//! apre la guida.

use crate::presentation::{Classification, PresentedText};
use eframe::egui;
use sanikey_core::logging::{
    Activity, Component, DisplayControl, Outcome, Session, TraceField, TraceValue, trace_current,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Chapter {
    title: &'static str,
    body: &'static str,
}

/// Lingua del manuale integrato.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum GuideLanguage {
    #[default]
    Italian,
    French,
    English,
    German,
    Spanish,
    Chinese,
    Arabic,
}

#[path = "guide_arabic.rs"]
mod guide_arabic;
#[path = "guide_chinese.rs"]
mod guide_chinese;
#[path = "guide_english.rs"]
mod guide_english;
#[path = "guide_german.rs"]
mod guide_german;
#[path = "guide_spanish.rs"]
mod guide_spanish;

const CHAPTERS: &[Chapter] = &[
    Chapter {
        title: "1. A cosa serve SaniKey-ng",
        body: r#"SaniKey-ng prepara una consultazione locale dei documenti e delle informazioni configurate per ciascuna persona. Il generatore lavora sui file sorgente e sui metadati curati, produce un archivio consultabile e una pagina web statica. La consultazione è progettata per funzionare senza rete e senza installare SaniKey-ng sul computer che apre la chiavetta.

La build e la distribuzione sono attività diverse. La build prepara gli artefatti nel percorso locale configurato per la persona. Nel pannello «Export USB Linux» puoi assemblare e validare un'immagine multi-persona dopo aver completato le build delle persone abilitate. Poi selezioni la radice del volume Linux, controlli le informazioni lette del filesystem e dello spazio, confermi esplicitamente la destinazione e avvii copia e verifica. L'export viene copiato nella cartella `SaniKey` del volume: i file nella cartella possono essere sostituiti o rimossi, mentre gli altri file del volume restano preservati. Il riepilogo finale distingue file copiati, riutilizzati, rimossi e byte scritti.

SaniKey-ng non sostituisce la valutazione clinica né trasforma le copie in originali autorevoli. I documenti sorgente e i metadati curati restano la base; estrazioni, anteprime e report sono derivati. Le anteprime DICOM non sono diagnostiche e gli originali DICOM restano disponibili. Il flusso USB integrato è disponibile solo su Linux; il supporto fisico e gli altri sistemi operativi richiedono qualifica separata."#,
    },
    Chapter {
        title: "2. Persone e isolamento dei dati",
        body: r#"Il profilo contiene una o più persone. Ogni persona ha un identificatore stabile, un nome visualizzato e percorsi separati per documenti sorgente, metadati e build locale. Le persone abilitate vengono validate prima che inizi l'elaborazione: un errore nel preflight impedisce di avviare la fase successiva.

Dopo il preflight puoi consultare il riepilogo e rivedere i documenti duplicati. Le esclusioni scelte valgono solo per la sessione corrente e non modificano i file originali.

Il modello separa gli archivi per persona. Documenti, cache di estrazione, database, report e pagine generate di una persona devono rimanere nel suo perimetro. Quando si organizzano i dati, non usare una cartella sorgente condivisa per contenuti che non appartengono a quella persona. Per ottenere un export USB ordinato, conserva i documenti originali nella directory sorgente, i soli file TOML curati in `metadata/` e lascia database, cache e pagine a `local_build/`; l’assemblaggio crea poi `patients/<id-persona>/` con `documents/`, `medical_archive.db` e `web/`. Usa un ID stabile per persona, mantieni i nomi originali dei documenti e non mettere file di un’altra persona nella stessa directory. La cartella `generated/` dell’esempio è un nome illustrativo: il percorso effettivo è `local_build` nel profilo.

Esempio puramente sintetico di impostazione:

    profiles/demo/accounts.toml
    patients/demo-person/
      documents/       # sorgenti sintetiche della persona
      metadata/        # informazioni curate e configurazioni della persona
      generated/       # output locale della build

Questi nomi illustrano una possibile organizzazione di progetto, non sono percorsi obbligatori imposti dal programma. I percorsi reali sono quelli salvati nel profilo e possono essere assoluti o risolti rispetto alla base prevista dal formato di configurazione."#,
    },
    Chapter {
        title: "3. Configurazione e metadati",
        body: r#"Il profilo TOML descrive le impostazioni globali e le persone. Per ogni persona si configurano almeno ID, nome visualizzato, directory dei documenti, directory dei metadati, directory di build locale, stato abilitato e, quando previsto, identità del volume attesa. La configurazione può includere inoltre impostazioni di consultazione, filtri d'ingestione e riferimenti ai file di metadati.

Esempio didattico, con valori inventati:

    [global]
    config_version = 1

    [[person]]
    id = "demo-person"
    display_name = "Persona dimostrativa"
    source_documents = "../patients/demo-person/documents"
    metadata_directory = "../patients/demo-person/metadata"
    local_build = "../patients/demo-person/generated"
    usb_uuid = "SINTETICO-DA-SOSTITUIRE-SE-RICHIESTO"
    enabled = true

Non copiare questo esempio come profilo pronto all'uso: il valore di `usb_uuid` è esplicitamente fittizio e i percorsi dipendono dalla posizione del file. La configurazione deve essere validata nell'applicazione prima di usarla.

I metadati curati prevalgono sui valori derivati dall'estrazione. Una correzione manuale non va sostituita automaticamente con un risultato estratto. Nel desktop, le modifiche possono essere salvate come bozza privata anche quando il testo è incompleto; soltanto un'applicazione valida aggiorna il file attivo. I file di stato e gli output importati sono generati e una successiva importazione può sovrascriverli.

Per creare un dizionario non ancora configurato, nella scheda «Configurazione» scegli un nome che inizi con `dizionario-` e termini con `.toml`, poi premi «Crea dizionario vuoto». Il file viene creato nella cartella metadata della persona solo se il nome non esiste già. Copia il percorso mostrato nel campo del dizionario del file Account, applica e ricarica il profilo; poi seleziona il dizionario per modificarlo. Per aggiungere punti di osservazione, inserisci un nome `.toml` in «Nuovo file punti osservazioni», aggiungilo e modifica e applica la bozza.

In «Osservazioni», «Importa/aggiorna osservazioni» importa i dati e controlla i conflitti con i punti curati. Puoi selezionare esplicitamente «Escludi il punto» per la persona interessata e ripetere il preflight prima della build. La scelta vale solo per la sessione: il punto scelto è escluso dalle serie di osservazioni generate, mentre la misura può restare in punti derivati, documenti originali e report di estrazione. I file curati e importati restano invariati. Se i dati o il contesto cambiano, riesamina i conflitti e ripeti la scelta.

Per un punto importato da foglio, l'identificatore è composto da nome normalizzato della serie, data, indice della sorgente, indice dell'estrazione e indice della riga. Gli indici di sorgente ed estrazione partono da 1; quello della riga è l'indice interno più 2. Per esempio, `peso-2020-03-01-2-1-4` indica serie `peso`, data interpretata `2020-03-01`, seconda sorgente, prima estrazione e indice riga 4. La data nell'identificatore è quella interpretata durante l'importazione: se è inattesa, verifica il valore e il formato della cella sorgente e la configurazione prima di attribuirle un significato clinico.

In `observation_imports.toml`, le colonne facoltative `local_time` e `time_of_day` possono essere associate a colonne della sorgente. L'ora locale usa `HH:MM` o `HH:MM:SS`; la fascia accetta `morning`, `midday`, `evening` oppure `mattina`, `mezzogiorno`, `sera`. Un'ora esplicita nella cella data viene conservata. Se la stessa riga specifica due orari diversi l'importazione segnala l'errore. I grafici mostrano le fasce su posizioni convenzionali, non come orari misurati; nessun orario viene dedotto dalle note libere.

La correzione della conversione temporale XLS e XLSX agisce sulle nuove importazioni: per sostituire un output generato prima della correzione occorre importare di nuovo le osservazioni. L'importazione azzera le scelte di esclusione precedenti. Una nuova importazione può sovrascrivere gli output generati e non garantisce da sola la risoluzione di ogni conflitto."#,
    },
    Chapter {
        title: "4. Guida all'installazione",
        body: r#"## Prerequisiti

Gli strumenti necessari dipendono dai formati da elaborare. La conversione Office richiede Pandoc o LibreOffice secondo il formato; l’OCR dei PDF scansionati richiede PDFium e Tesseract con il modello linguistico previsto. L’applicazione può avviarsi senza alcuni convertitori, ma in quel caso conserva il documento catalogato e segnala che manca il derivato.

## Sorgenti e preparazione

La scansione visita la directory sorgente in sola lettura, applica i filtri di inclusione ed esclusione configurati e registra i documenti riconosciuti. I duplicati sono conservati per la diagnosi e poi deduplicati nella vista usata per l'elaborazione. Archivi supportati possono essere messi in staging; i file estratti sono derivati, non sostituiscono il contenitore originale.

Dopo il preflight, nella scheda «AIFA» premi «Rivedi riferimenti AIFA» per caricare i farmaci delle persone selezionate. Cerca per nome e principio attivo o con testo libero, seleziona un candidato esatto o da rivedere e confermalo: SaniKey-ng verifica FI e RCP prima di salvare il riferimento. Se la verifica fallisce, il riferimento non viene salvato e l'errore appare vicino al farmaco e nel messaggio generale. Puoi anche indicare esplicitamente lo stato non AIFA.

I formati coperti dipendono dal tipo di documento e dagli strumenti disponibili. Il catalogo corrente gestisce testo, PDF, Markdown, HTML, immagini JPEG/PNG, alcuni formati Office e DICOM. La conversione Office richiede Pandoc o LibreOffice secondo il formato; l'OCR dei PDF scansionati richiede PDFium e Tesseract con il modello linguistico previsto. L'assenza o il fallimento di un convertitore può produrre un avviso e lasciare il documento originale catalogato senza una rappresentazione derivata.

Le immagini sorgente non ricevono OCR diretto. Per DICOM, gli originali rimangono disponibili; le anteprime sono un aiuto di consultazione e non sono immagini diagnostiche. Prima dell'uso operativo, verificare gli avvisi della build e che i documenti attesi siano presenti."#,
    },
    Chapter {
        title: "5. Output della build",
        body: r#"Per ogni persona la build scrive sotto `local_build`. I nomi delle directory e dei file principali riflettono il codice corrente:

    generated/                     # esempio: local_build
      cache/extracted_text.json    # cache derivata dell'estrazione
      database/medical_archive.db  # database SQLite della consultazione
      web/
        index.html                 # punto di ingresso statico
        app.js
        style.css
        assets/
      rendered-documents/          # rappresentazioni create per alcuni formati
      web/data/                    # JSON esportato per il frontend
      manifests/manifest.json      # riepilogo della build
      reports/build_report.json    # conteggi, duplicati e avvisi
      checksums.sha256             # digest degli artefatti locali

La struttura concreta può includere ulteriori file prodotti da pipeline attive, per esempio output di parametri, materiale DICOM, documenti renderizzati e foglietti illustrativi. La cache è derivata e circoscritta alla persona. Modalità full, validation e OCR forzato non riusano la cache.

`manifest.json` riporta versione schema, ID persona, modalità, numero documenti, avvisi e data di generazione. `build_report.json` riporta conteggi, duplicati e messaggi degli avvisi. `checksums.sha256` contiene digest degli artefatti locali. Sono file informativi per ispezione e verifica; non costituiscono da soli una ricevuta di copia USB.

Esempio sintetico del contenuto di `manifests/manifest.json` (campi e tipi seguono il formato generato):

    {
      "schema_version": 1,
      "patient_id": "demo-person",
      "build_mode": "incremental",
      "documents": 2,
      "warnings": 1,
      "generated_at": "2026-01-15T10:30:00Z"
    }

Esempio sintetico di `reports/build_report.json`; il testo di avviso qui sotto è inventato:

    {
      "patient_id": "demo-person",
      "documents": 2,
      "derived_documents": 0,
      "dicom_instances": 0,
      "total_records": 2,
      "duplicates": 0,
      "warnings": 1,
      "warning_messages": ["Avviso sintetico: conversione non disponibile"]
    }

Gli ID e i valori sono dimostrativi, non identificano persone né attestano una build reale. Lo schema del report può estendersi con nuovi campi quando il prodotto evolve.

La barra di avanzamento della build combina le persone selezionate e le fasi completate usando pesi indicativi: la percentuale non è una stima del tempo rimanente. Durante l'OCR di un singolo documento può restare ferma fino al termine del documento. Il 100% indica il completamento della lavorazione delle persone selezionate; verifica comunque il risultato e gli avvisi.

Il frontend statico usa riferimenti relativi e deve poter essere aperto offline da `file://`. Questa proprietà dell'output generato non dimostra da sola che ogni browser o supporto sia stato qualificato."#,
    },
    Chapter {
        title: "6. Dalla build alla chiavetta",
        body: r#"Prima della distribuzione controllare che il profilo e i metadati siano validi, che la build sia terminata, che il report non contenga avvisi inattesi e che il frontend locale si apra senza rete. Conservare separatamente gli originali autorevoli e proteggere le directory locali, che possono contenere dati sanitari.

Il pannello USB Linux assembla i risultati delle build delle persone abilitate in una directory immagine nuova, rifiuta destinazioni esistenti o sovrapposte agli input e valida manifest, checksum, link, database e frontend. La radice dell'immagine contiene:

    index.html                    # indice con link alle persone
    assets/sanikey-logo.svg
    SANIKEY-MANIFEST.json         # versione, persone e checksum
    patients/<id-persona>/
      medical_archive.db
      documents/                  # sorgenti copiati
      web/                        # frontend statico, dati e risorse
      medication-leaflets/        # se presente nella build
      rendered-documents/         # se presente
      technical/                  # se presente
      dicom-media/                # se presente
      dicom-previews/             # se presente
      dicom-viewers/              # se presente

Ogni persona riceve anche `web/usb-info.js` con informazioni della copia, versione e strategia. La validazione controlla l'indice radice, il manifest e i checksum, oltre agli artefatti obbligatori e ai link interni.

La copia Linux aggiorna la cartella `SaniKey` del volume scelto: i file al suo interno possono essere sostituiti o rimossi, mentre gli altri file del volume restano intatti. Il volume deve essere montato e la radice selezionata deve esistere. Prima di copiare, il codice legge mount, filesystem, UUID e spazio disponibile, quindi applica gli UUID configurati, il requisito exFAT e il margine minimo di spazio. La sincronizzazione rifiuta alberi sovrapposti e link simbolici e verifica i file scritti; gli altri contenuti del volume restano intatti. L'interfaccia richiede conferma esplicita e mostra il risultato della verifica. Apri `SaniKey/index.html` sul volume; eventuali vecchie copie nella radice non vengono rimosse.

L'immagine contiene documenti e informazioni sanitarie. Il manifest include ID e nome visualizzato delle persone, UUID configurati e checksum; `usb-info.js` include l'UUID della persona e dettagli della generazione. Proteggi il supporto e l'immagine temporanea come dati privati, verifica la destinazione prima di autorizzare la copia e non condividere questi file nei log o nelle segnalazioni pubbliche.

L'applicazione e la build USB sono specifiche Linux in questa GUI. Restano da qualificare volumi USB fisici e le piattaforme Windows e macOS; i test con directory temporanee non costituiscono prova su supporti reali. La consultazione statica non richiede un servizio locale sul computer che apre l'indice."#,
    },
    Chapter {
        title: "7. Avvisi, errori e ripresa",
        body: r#"La build può terminare con avvisi non bloccanti, per esempio quando un convertitore esterno non è disponibile o non riesce a produrre un derivato valido. Leggere `reports/build_report.json` e il riepilogo mostrato dall'applicazione; il numero degli avvisi non basta per stabilire se il contenuto atteso è completo.

Se una persona fallisce durante `build_all`, gli output delle persone già completate vengono conservati per una ripresa incrementale. Non cancellare manualmente gli output per “ripartire da zero” senza sapere quali file sono generati e quali sono autorevoli. La cache può essere invalidata o esclusa secondo la modalità di build; le sorgenti restano separate.

Per interrompere il lavoro e riprenderlo, scegli «Esci» e poi «Salva seduta e chiudi». Prima salva o scarta le bozze dell'editor e attendi la fine delle operazioni: il testo non salvato non viene incluso. Alla successiva apertura dello stesso profilo puoi scegliere di riprendere lo stato ancora valido; se input o risultati sono cambiati, le elaborazioni interessate vanno ripetute. La copia USB deve essere nuovamente verificata. Lo snapshot è privato; su Windows salvataggio e ripresa sono disabilitati finché non sarà verificata una ACL privata.

Per un errore, annotare la persona selezionata, la fase, il codice e il messaggio diagnostico senza copiare contenuti clinici in ticket o log condivisi. Il logging diagnostico e la traccia possono contenere dati privati e richiedono attivazione consapevole; sono disattivati all'avvio. Usare soltanto fixture sintetiche nelle segnalazioni pubbliche."#,
    },
    Chapter {
        title: "8. Glossario e limiti",
        body: r#"Build: elaborazione locale di una persona che produce database, export, frontend e report.

Metadati curati: informazioni fornite o corrette dall'operatore, autorevoli rispetto ai valori derivati.

Derivato: file prodotto da estrazione, conversione, anteprima o generazione. Può essere ricreato e non sostituisce l'originale.

Manifest: riepilogo strutturato della build. Non è un certificato di distribuzione.

Frontend offline: pagine statiche e risorse locali che non richiedono un servizio SaniKey-ng; l'output previsto è apribile da file://.

USB: il prodotto finale deve essere copiato e verificato sul volume atteso. Il flusso end-to-end di assemblaggio e uso di supporti fisici non è ancora qualificato in questa versione.

Questa guida descrive le funzioni implementate e i limiti di qualifica noti. Non certifica la disponibilità di tutti i convertitori, né la qualifica di Windows, macOS o supporti USB reali."#,
    },
    Chapter {
        title: "9. Guida, Traccia, Preferenze e Informazioni",
        body: r#"«Guida», «Traccia», «Preferenze» e «Informazioni» sono schede separate nella navigazione laterale. «Guida» permette di aprire questo manuale in una finestra indipendente con indice navigabile. «Traccia» contiene i controlli di registrazione; «Informazioni» mostra versione e licenze. «Preferenze» apre impostazioni personali, indipendenti dai profili: lingua, carattere, dimensioni dell'interfaccia e dell'editor, colori del testo e degli sfondi. Premi «Applica» per attivare subito le preferenze e la lingua senza salvarle. Premi «Salva impostazioni GUI» per conservarle. «Ripristino default» ripristina e applica subito i valori predefiniti, senza salvarli; premi Salva se vuoi mantenerli. Il controllo segnala un contrasto basso.

La preferenza «Editor iniziale» offre modalità guidata, TOML avanzato ed esterno. Selezionando l'editor esterno puoi indicare il programma da avviare. Dalla scheda Configurazione premi «Apri editor esterno»: SaniKey-ng prepara un file temporaneo privato e lo passa al programma. L'editor può rimanere aperto. Salva lì le modifiche, poi premi «Importa modifiche dall'editor» per caricarle esplicitamente nella bozza SaniKey-ng. Questo passaggio non applica la bozza al profilo. Rivedi e valida il testo importato prima di premere «Applica». «Chiudi sessione editor» rimuove il file temporaneo e non termina il programma esterno.

Nella scheda «Traccia» scegli «Eventi», «Diagnostica» o «Traccia completa», poi «Attiva / applica livello». Diagnostica e Traccia possono registrare dati sanitari, percorsi e altro testo privato mostrato nella GUI: spunta prima la conferma esplicita per questa sessione. Eventi non registra il testo privato della GUI. Per terminare la registrazione premi «Disattiva»; l'operazione non può essere cambiata mentre un'attività è in corso.

La registrazione è disattivata all'avvio, limitata alla sessione e non ricostruisce le azioni precedenti. Traccia e diagnostica sono soggette a copertura progressiva e possono omettere informazioni. Tratta i file di log come dati privati e condividili solo dopo aver verificato il contenuto."#,
    },
    Chapter {
        title: "10. File di configurazione ed errori",
        body: concat!(
            r#"## File e formati

### `accounts.toml`
Contiene impostazioni globali e persone. Definisce i percorsi e i riferimenti da cui dipendono gli altri file.

### Dizionario di ricerca
Il file TOML indicato da `search.dictionary` contiene termini canonici, sinonimi e mesi. Il percorso può essere globale o specifico della persona; le regole parametri si collegano ai termini del dizionario.

### Regole parametri condivise
Il file comune si trova accanto al dizionario con nome `parameters.toml`; senza dizionario il percorso previsto è `metadata/parameters.common.toml`. Le regole comuni sono la base per le persone che le usano.

### Regole parametri della persona — `parameters.toml`
Il file nella directory metadata della persona aggiunge o sostituisce le regole omonime condivise. I termini devono esistere nel dizionario configurato.

### `problems.toml`
Contiene i problemi curati della persona. Gli ID sono riferimenti usati dai metadati collegati.

### `medications.toml`
Contiene i farmaci curati e gli ID usati da terapie e foglietti illustrativi.

### `medication_leaflets.toml`
Collega i farmaci ai file FI/RCP locali e registra i casi dichiarati non AIFA; `medication_id` deve riferirsi a `medications.toml`.

### `therapies.toml`
Descrive terapie e riferimenti ai farmaci; controlla ID e date insieme a `medications.toml`. Nella scheda «Configurazione» seleziona la persona interessata e poi `therapies.toml · Terapie`: «Tutti» elenca solo file globali o condivisi. Il file si trova nella directory metadata della persona. Se non esiste ancora, apri la voce e usa «Crea file vuoto selezionato», poi compila e applica i dati.

### `procedures.toml`
Contiene procedure curate con ID univoci e date eventuali.

### `observations.toml`
Contiene osservazioni curate della persona. Non confonderle con le osservazioni importate.

### `observations/series.toml`
Definisce le serie e le unità a cui si riferiscono i punti. I file dei punti in `observations/` devono usare ID di serie esistenti.

### `observation_imports.toml`
Associa sorgenti e colonne alle serie e ai punti importati. Dipende da `accounts.toml`, dalla directory dei documenti e dalle serie; l’importazione produce artefatti separati.

### `timeline_events.toml`
Contiene eventi curati e riferimenti ai documenti; gli ID devono restare stabili.

### `document_tags.toml`
Associa tag agli ID dei documenti rilevati; verifica i riferimenti dopo aver cambiato sorgenti o filtri.

### `clinical_summary.toml`
Contiene il riepilogo clinico curato. È un input distinto dalle sintesi e dagli altri contenuti generati.

### Punti osservazioni e stato importazione
I file di punti sotto `observations/` sono scoperti dinamicamente. `observations/import_state.toml`, `observations/imported/import_state.toml`, `observations/imported/series.toml` e `observations/imported/points.toml` sono stato o output dell’importatore: non modificarli per correggere le sorgenti.

## Dipendenze e ordine consigliato

    accounts.toml
        ↓ definisce percorsi e riferimenti
    file curati e parametri della persona
        ↓ usano gli ID e le directory configurati
    observation_imports.toml
        ↓ legge sorgenti e produce output derivati
    preflight → importazione → build → validazione export USB

`accounts.toml` è il profilo principale, con root `[global]` e voci `[[person]]`. La versione dello schema è `global.config_version`; `global.repository_version` è accettato come alias compatibile. Le persone sono mantenute nell'ordine del file. Ogni persona definisce `id`, `display_name`, `source_documents`, `metadata_directory`, `local_build`, `enabled` e facoltativamente `usb_uuid`. Gli ID sono stabili e univoci. I percorsi relativi sono ancorati alla directory del profilo, oppure alla radice del repository quando il file è sotto `config/`; devono restare distinti tra sorgenti, metadati e output.

Ordine consigliato di modifica:

    accounts.toml → file di metadati della persona → observation_imports.toml → parametri/dizionari → verifica e build

Modifica prima `accounts.toml`, che stabilisce percorsi e riferimenti. Poi crea o correggi i file curati nella directory metadata. Configura le importazioni solo dopo aver verificato sorgenti e nomi di colonna; infine aggiorna regole parametri e dizionario e ripeti preflight e build. Gli output importati e generati si rigenerano dall’interfaccia: non usarli come input curati.

Rappresentazione delle dipendenze e dell’ordine:

    accounts.toml
        ↓ definisce percorsi e riferimenti
    file curati e parametri della persona
        ↓ usano gli ID e le directory configurati
    observation_imports.toml
        ↓ legge sorgenti e produce output derivati
    preflight → importazione → build → validazione export USB

Le sezioni globali `[global.ui]`, `[global.search]`, `[global.ingestion]` e `[global.usb]` forniscono i valori predefiniti. Le sezioni `ui` e `search` dentro una persona fanno override dei valori globali; i filtri `ingestion.exclude_patterns` e `include_patterns` della persona si aggiungono alle liste globali. UI accetta `accent_color` `#rrggbb`, densità `compact`/`comfortable`, `default_tab` `advanced`/`documents`/`timeline`/`summary`, `timeline_order` `asc`/`desc`, `document_link_mode` `usb-relative`, `subtitle`, `background_image` e `background_opacity` da 0 a 1. I default sono colore `#2563eb`, densità `comfortable`, scheda `documents`, cronologia `desc`, link `usb-relative`, sottotitolo «Archivio sanitario personale», opacità `0.1`. Search usa un `dictionary` facoltativo e `advanced_index_warning_mb` positivo (default 25). USB usa `usb_uuid`, `require_exfat` (default falso), `min_free_space_mb` positivo (default 256) e `copy_strategy` (`portable` o `rsync-preferred`, default `rsync-preferred`). Le chiavi sconosciute vengono rifiutate.

Il dizionario indicato da `search.dictionary` è TOML con mappe `terms` e `months`; ogni chiave canonica ha una lista di espansioni. È facoltativo. I filtri sono pattern di percorso, non espressioni regolari.

I file di metadati curati sono TOML nella directory persona. Gli schemi caricati comprendono `clinical_summary.toml`, `document_tags.toml`, `medication_leaflets.toml`, `medications.toml`, `observations.toml`, `procedures.toml`, `problems.toml`, `therapies.toml` e `timeline_events.toml`; `medication_leaflets.toml` può contenere sia voci `leaflet` sia `unavailable`. Il layout d'importazione delle osservazioni associa le sorgenti e le colonne ai campi importati, incluse `local_time` (`HH:MM` o `HH:MM:SS`) e `time_of_day` (`morning`, `midday`, `evening` o equivalenti italiani). Gli output delle osservazioni possono includere `observations/series.toml`, punti sotto `observations/` e `observations/imported/series.toml`, `points.toml` e `import_state.toml`: sono artefatti generati, non dati curati da modificare per correggere una sorgente. `parameters.toml` contiene regole condivise e il file parametri della persona può aggiungere regole locali; dizionari/alias hanno schema distinto. Non inventare chiavi: usa l'editor guidato o un modello vuoto creato dal programma. I dati importati e i file in output sono derivati; i file curati sono input autorevoli. Il JSON è usato negli artefatti esportati, non come sostituto dei TOML sorgente.

Campi dei metadati curati: `clinical_summary.toml` ammette `summary` stringa facoltativa. `document_tags.toml` usa `[tags]` con chiave ID documento e lista di tag stringa. Ogni `[[problem]]` richiede `id`, `title` e può avere `status` (default `unknown`). `[[medication]]` richiede `id`, `name`; `active_ingredient`, `form`, `strength_per_unit` sono facoltativi. `[[leaflet]]` richiede `medication_id`, `codice_sis`, `aic6`; `downloaded_at` e `source_fingerprint` sono facoltativi e indicano data di download e impronta sorgente. `[[unavailable]]` richiede `medication_id`; `reason` ammette solo `non_aifa` (default). `[[therapy]]` richiede `medication_id`; `id` è facoltativo e generato se assente; `start_date`, `end_date`, `dosage`, `role`, lista `schedule` e `instructions` sono facoltativi. `[[procedure]]` richiede `id`, `title`, con `date` facoltativa e `status` predefinito `unknown`. `[[observation]]` richiede `id`, `kind`, `value`, con `date` facoltativa. `[[event]]` richiede `id`, `title`; `start_date`, `end_date`, lista `links` sono facoltativi e `source` predefinito `manual`. I tag e gli altri array sono liste di stringhe; le date sono testo secondo lo schema applicativo e vanno scritte nel formato data documentato, non dedotte da note libere.

Per `observations/series.toml`, ogni `[[series]]` richiede `id`, `name`, `value_type`; `unit`, `description`, `synonyms` sono facoltativi e `warn_duplicate_same_day` è vero per default. Ogni punto richiede `id`, `series_id`, `observation_date`, `source_type` e `source_reference`; può includere `local_time`, `time_of_day`, `numeric_value`, `text_value`, `systolic`, `diastolic`, `pulse` e `note`. Ora e fascia devono rispettare le forme sopra indicate. Non mischiare import output e dati curati: l'importatore mantiene i risultati sotto `observations/imported/` e lo stato sotto directory `imported`.

`observation_imports.toml` richiede un array `series`; ciascuna `[[series]]` richiede `id`, `name`, `value_type`, con `unit`, `description` e `warn_duplicate_same_day` (default vero) facoltativi. Richiede anche `source`; ciascuna `[[source]]` richiede `path` e almeno un'estrazione con `series_id` e `[source.columns]` (ruoli → nomi colonna). `source_reference` è facoltativo e defaulta al percorso; `extract` può contenere più estrazioni. Opzioni sorgente facoltative: `sheet`, `header_row` oppure `header_rows`, `data_start_row`, `fill_down`, `layout`, `matrix`. Opzioni estrazione: `note_columns`, `note_join` (default `; `), `static_note`, `date_policy` (default `exact`), `skip_invalid_dates`; `compound_value` può indicare `column` e regex `pattern`. La mappa columns usa ruoli supportati come `date`, `numeric_value`, `text_value`, `systolic`, `diastolic`, `pulse`, `local_time` e `time_of_day`; valori extra o tipo errato sono rifiutati. I percorsi relativi sono risolti rispetto a `source_documents` e devono puntare a file CSV o fogli di calcolo supportati. Per `parameters.toml`, i valori in `number_formats` ammessi sono `integer`, `decimal-comma`, `decimal-point`, `grouped-comma-decimal-point`, `grouped-point-decimal-comma`; `conversions` è una lista di tabelle con `from_unit`, `to_unit`, `multiplier` e `offset`. Il validatore rifiuta chiavi sconosciute, campi obbligatori assenti, enum non supportati e intervalli invertiti.

Il TOML delle regole parametri (nel corpus `parameters.toml`; il nome è scelto dal profilo) può essere comune e per persona. Il file comune è richiesto quando si usa la combinazione, il file persona è facoltativo e sostituisce le regole omonime; `[discovery]` della persona sostituisce la sezione comune solo se presente. `discovery` accetta soglie positive `min_label_length`, `max_label_length`, `max_label_words`, `min_occurrences`, `min_distinct_documents`, `min_distinct_dates` e `excluded_labels`. `[parameters.<id>]` richiede `display_name`, `term`, `version`, `value_type` (`scalar`/`qualified-scalar`), `number_formats`, `unit_policy` (`required`, `allowed-but-unknown`, `assume-configured-unit`) ed `enabled`. `term` deve esistere nel dizionario di ricerca. I campi facoltativi sono `series_id`, `units`, `canonical_unit`, `assumed_unit`, `minimum`, `maximum`, `document_categories`, `required_context`, `excluded_context`, `conversions`, `specimen` e `default_specimen_labels`; i limiti devono essere coerenti e `assumed_unit` è richiesto dalla relativa unit policy. I formati numerici ammessi sono `integer`, `decimal-comma`, `decimal-point`, `grouped-comma-decimal-point`, `grouped-point-decimal-comma`; ogni conversione ha `from_unit`, `to_unit`, `multiplier` e `offset`. Alias e dizionari estendono i nomi riconosciuti, non cambiano l'identità delle fonti. Le directory metadata e i riferimenti effettivi vengono dal profilo: gli esempi del corpus sono illustrativi e non sono percorsi predefiniti.

Per `layout = "repeating_matrix"`, `matrix.year`, `matrix.start_month` e `matrix.date_column_start` sono numeri obbligatori; quest'ultimo indica la prima colonna delle date, numerata da 1. `matrix.value_rows` è una lista non vuota di etichette delle righe di valori. `matrix.block_height` indica l'altezza del blocco (default: numero di etichette più uno); `matrix.date_column`, `matrix.label_column` e `matrix.value_column` sono i nomi delle colonne virtuali (default `Data`, `label`, `value`) usati dalle estrazioni. Il mese avanza quando il giorno diminuisce nell'intestazione. Con `date_policy = "year_start"` o `"period_start"` la data assegnata è convenzionale e approssimata, non prova del giorno della misura; `exact` richiede invece una data riconoscibile.

Le preferenze desktop sono private dell'utente, separate dal profilo e non necessarie per il generatore. Le bozze dell'editor sono TOML testuale: salva pure una bozza incompleta, ma applica solo dopo validazione. Controlla intestazioni, ID e riferimenti prima di applicare; se il file attivo cambia dall'esterno, ricarica e confronta invece di sovrascriverlo.

## Messaggi ed errori

Il pannello classifica gli esiti come configurazione, privacy o USB. «Annullata» indica una richiesta cooperativa; può lasciare file di destinazione parzialmente aggiornati, perciò ripeti la stessa operazione dopo aver verificato il volume. Gli avvisi della build non sono errori bloccanti: consulta il report della persona e verifica quali derivati mancano.

## Famiglie di messaggi e diagnosi

Le voci seguenti sono famiglie di triage, non un elenco completo di messaggi o ID applicativi. Il codice stabile è la famiglia prima del punto; il testo visibile può contenere valori e dettagli variabili. Applica questo rimedio in base alla famiglia:

- `config.*`, `profile.*`, `accounts.*`, `dictionary.*`: profilo, percorso, chiave o valore non leggibile/valido. Correggi TOML, ID/riferimenti o percorso; non eliminare la sorgente.
- `metadata.*`, `clinical_summary.*`, `document_tags.*`, `problems.*`, `medications.*`, `medication_leaflets.*`, `therapies.*`, `procedures.*`, `timeline_events.*`: record curato o riferimento incompleto/incoerente. Correggi i campi richiesti nel file della persona, poi ricarica e valida.
- `observations.*`, `observation_imports.*`, `import_state.*`, `series.*`, `points.*`: sorgente, mappatura, data/ora, layout o output importato non valido/non aggiornato. Controlla percorso, colonne, foglio e formato; correggi il manifest e ripeti l'importazione. Se gli output non corrispondono al manifest, riconciliali prima di build.
- `parameter_rules.*`, `parameters.*`, `parameter_slices.*`: regola, unità, conversione, intervallo o contesto non valido. Correggi ID/termine e campi richiesti; verifica unità canonica, soglie e precedenza comune/persona.
- `build.*`, `container_staging.*`, `containers.*`, `inventory.*`, `document.*`, `documents.*`, `frontend.*`, `database.*`: input/derivato mancante, non supportato o non validabile. Leggi il report tecnico, verifica l'originale e il convertitore, poi ripeti la build; conserva report e originali.
- `usb.*`, `usb_copy.*`, `usb_image.*`, `linux_volume.*`: immagine, spazio, mount, identità, destinazione o verifica USB non valida. Ferma l'operazione se l'identità cambia; riseleziona il volume, libera spazio o ripeti la copia sul volume confermato. Una copia interrotta può essere parziale; la ripresa usa la stessa destinazione.
- `aifa.*`: ricerca, conferma, download, coppia FI/RCP o scrittura locale non riuscita. Controlla connessione, risposta e farmaco confermato; non associare manualmente un foglietto a un farmaco diverso.
- `dicom.*`, `dicom_media.*`, `dicom_previews.*`, `viewer.*`: media o anteprima non leggibile/producibile. Conserva l'originale, verifica la serie e annota che l'anteprima non è diagnostica.
- `export.*`, `exports.*`, `report.*`, `manifest.*`: export/report/manifest non serializzabile o non valido. Verifica input e destinazione, quindi rigenera e valida l'artefatto.
- `privacy.*`: preflight privacy o permessi non soddisfatti. Rivedi il percorso e i permessi indicati; non copiare il dato in directory condivise.
- `desktop.*`, `config_editor.*`, `editor.*`, `settings.*`, `session.*`: stato UI, bozza, preferenza o sessione non applicabile. Salva/esporta la bozza, ricarica il profilo e riprova; una bozza non valida non va applicata.
- `cli.*`, `operation.*`: argomento/operazione o annullamento non completato. Correggi il parametro indicato o ripeti l'operazione dopo aver verificato gli effetti parziali.

Le famiglie sono orientamenti di triage. Il supplemento italiano `guide_error_reference_it.md` raccoglie gli errori con ID stabile censiti e i rimedi verificati, oltre a messaggi senza ID e classi di dettaglio dinamico esaminate. I test confrontano ID letterali noti tra sorgente e guida, ma non attestano completezza formale né provano ogni rimedio. Percorsi, cause OS e dettagli di servizi, UDisks/polkit, convertitori e librerie restano variabili e non enumerati in modo esaustivo. Leggi il testo completo nel contesto; annota fase, ID e rimedio tentato. Non condividere percorsi personali, log diagnostici o dati sanitari.

Per `accounts.toml` o TOML di metadati: sintassi, chiave sconosciuta, campo obbligatorio, enum o tipo non valido significano che il parser non può costruire la configurazione; correggi la riga indicata e valida di nuovo. ID duplicato o riferimento mancante richiede di rendere univoci gli ID e aggiornare i riferimenti. Percorso mancante/non leggibile, percorso sovrapposto o destinazione esistente richiede di correggere il percorso e i permessi, senza spostare o cancellare sorgenti. Per importazioni, controlla nomi di colonna, formati data/ora e conflitti con punti curati; non attribuire significato clinico a date interpretate in modo inatteso.

Per build: errori di lettura, conversione o database indicano un file non accessibile, un convertitore assente/non riuscito o un artefatto invalido; consulta il report tecnico, verifica l'originale e ripeti la build dopo aver corretto la causa. Per USB: sorgente o manifest non validi richiedono una nuova validazione/assemblaggio; spazio insufficiente richiede spazio libero oltre al margine configurato; UUID, filesystem, mount o identità cambiati richiedono di interrompere e riselezionare il volume; errore di copia o verifica richiede di controllare il riepilogo e ripetere sullo stesso volume. La copia aggiorna la cartella dedicata `SaniKey`; gli altri contenuti del volume non vengono modificati.

I codici localizzati interni identificano famiglie (per esempio `config.*`, `usb.*`, `privacy.*` e `operation.*`), non una lista finita di testi. Permessi del sistema, errori I/O, UDisks/polkit, convertitori e altre librerie possono restituire dettagli dinamici che cambiano con piattaforma e versione. Leggi il testo completo nel contesto dell'operazione; annota fase, codice e rimedio tentato. Non condividere percorsi personali, log diagnostici o dati sanitari. Se il messaggio esterno non è chiaro, verifica prima permessi, spazio e file sorgente; poi conserva il dettaglio localmente per l'assistenza."#,
            "\n\n",
            include_str!("guide_error_reference_it.md")
        ),
    },
];

const CHAPTERS_FR: &[Chapter] = &[
    Chapter {
        title: "1. À quoi sert SaniKey-ng",
        body: r#"SaniKey-ng prépare la consultation locale des documents et des informations configurés pour chaque personne. Le générateur traite les fichiers sources et les métadonnées gérées, puis produit une archive consultable et une page web statique. La consultation est conçue pour fonctionner sans réseau et sans installer SaniKey-ng sur l'ordinateur qui ouvre la clé USB.

La génération et la distribution sont deux opérations distinctes. La génération prépare les artefacts dans le chemin local configuré pour la personne. Dans le panneau « Export USB Linux », vous pouvez assembler et valider une image contenant plusieurs personnes après avoir terminé les générations des personnes activées. Choisissez ensuite un répertoire existant sur le volume Linux, vérifiez les informations lues sur le système de fichiers et l'espace disponible, confirmez explicitement la destination, puis lancez la copie et sa vérification. Le récapitulatif final distingue les fichiers copiés, réutilisés et supprimés, ainsi que les octets écrits.

SaniKey-ng ne remplace pas l'évaluation clinique et ne transforme pas les copies en originaux faisant autorité. Les documents sources et les métadonnées gérées restent la référence ; les extractions, aperçus et rapports sont des éléments dérivés. Les aperçus DICOM ne sont pas diagnostiques et les originaux DICOM restent disponibles. Le flux USB intégré est disponible uniquement sous Linux ; les supports physiques et les autres systèmes d'exploitation nécessitent une qualification distincte."#,
    },
    Chapter {
        title: "2. Personnes et isolation des données",
        body: r#"Le profil contient une ou plusieurs personnes. Chaque personne possède un identifiant stable, un nom affiché et des chemins distincts pour les documents sources, les métadonnées et la génération locale. Les personnes activées sont validées avant le début du traitement : une erreur lors du contrôle préalable empêche de lancer l'étape suivante.

Après le contrôle préalable, consultez le résumé et examinez les documents en double. Les exclusions choisies ne valent que pour la session en cours et ne modifient pas les fichiers d'origine.

Le modèle sépare les archives par personne. Les documents, caches d'extraction, bases de données, rapports et pages générées d'une personne doivent rester dans son propre périmètre. Lors de l'organisation des données, n'utilisez pas un dossier source partagé pour des contenus qui n'appartiennent pas à cette personne. Pour un export USB ordonné, gardez les documents originaux dans le dossier source, les TOML curés dans `metadata/` et les bases, caches et pages sous `local_build/` ; l’assemblage crée ensuite `patients/<id-persona>/` avec `documents/`, `medical_archive.db` et `web/`. Gardez un ID stable par personne, les noms d’origine et des dossiers séparés. `generated/` dans l’exemple est illustratif ; le chemin réel du profil est `local_build`.

Exemple purement synthétique d'organisation :

    profiles/demo/accounts.toml
    patients/demo-person/
      documents/       # sources synthétiques de la personne
      metadata/        # informations gérées et configuration de la personne
      generated/       # sortie locale de la génération

Ces noms illustrent une organisation possible du projet ; le programme n'impose pas ces chemins. Les chemins réels sont ceux enregistrés dans le profil. Ils peuvent être absolus ou résolus par rapport à la base prévue par le format de configuration."#,
    },
    Chapter {
        title: "3. Configuration et métadonnées",
        body: r#"Le profil TOML décrit les paramètres globaux et les personnes. Pour chaque personne, il définit au minimum l'ID, le nom affiché, le répertoire des documents, le répertoire des métadonnées, le répertoire de génération locale, l'état activé et, le cas échéant, l'identité attendue du volume. La configuration peut aussi inclure des paramètres de consultation, des filtres d'ingestion et des références aux fichiers de métadonnées.

Exemple pédagogique avec des valeurs inventées :

    [global]
    config_version = 1

    [[person]]
    id = "demo-person"
    display_name = "Personne de démonstration"
    source_documents = "../patients/demo-person/documents"
    metadata_directory = "../patients/demo-person/metadata"
    local_build = "../patients/demo-person/generated"
    usb_uuid = "SYNTHETIQUE-A-REMPLACER-SI-REQUIS"
    enabled = true

Ne copiez pas cet exemple comme profil prêt à l'emploi : la valeur de `usb_uuid` est explicitement fictive et les chemins dépendent de l'emplacement du fichier. La configuration doit être validée dans l'application avant utilisation.

Les métadonnées gérées prévalent sur les valeurs dérivées de l'extraction. Une correction manuelle ne doit pas être remplacée automatiquement par un résultat extrait. Dans l'application de bureau, les modifications peuvent être enregistrées comme brouillon privé même si le texte est incomplet ; seul un brouillon valide met à jour le fichier actif. Les fichiers d'état et les sorties importées sont générés et peuvent être écrasés par une importation ultérieure.

Dans « Observations », « Importer/actualiser les observations » importe les données et recherche les conflits avec les points gérés. Vous pouvez sélectionner explicitement « Exclure le point » pour la personne concernée, puis relancer le contrôle préalable avant la génération. Le choix ne vaut que pour la session : le point choisi est exclu des séries d’observations générées, mais la mesure peut rester dans des points dérivés, les documents originaux et les rapports d’extraction. Les fichiers gérés et importés restent inchangés. Si les données ou le contexte changent, réexaminez les conflits et renouvelez votre choix.

Pour un point importé d'un tableur, l'identifiant associe le nom normalisé de la série, la date interprétée, l'indice de la source, celui de l'extraction et celui de la ligne. Les indices de source et d'extraction commencent à 1 ; celui de la ligne est l'indice interne augmenté de 2. Une date inattendue doit être vérifiée dans la cellule source et dans la configuration avant toute interprétation clinique.

Dans `observation_imports.toml`, les colonnes facultatives `local_time` et `time_of_day` peuvent être associées aux colonnes de la source. L'heure locale utilise `HH:MM` ou `HH:MM:SS` ; la période accepte `morning`, `midday`, `evening` ou les termes italiens correspondants. Une heure explicite dans la cellule de date est conservée. Deux heures différentes dans la même ligne provoquent une erreur. Les graphiques placent les périodes à des positions conventionnelles, sans les présenter comme des heures mesurées ; aucune heure n'est déduite des notes libres.

La correction de conversion des cellules temporelles XLS et XLSX s'applique aux nouvelles importations : pour remplacer une sortie générée avant la correction, il faut importer à nouveau les observations. L'importation efface les choix d'exclusion précédents. Une nouvelle importation peut écraser les sorties générées et ne garantit pas à elle seule la résolution de tous les conflits."#,
    },
    Chapter {
        title: "4. Guide d’installation",
        body: r#"## Prérequis

Les outils nécessaires dépendent des formats à traiter. La conversion Office nécessite Pandoc ou LibreOffice selon le format ; l’OCR des PDF numérisés nécessite PDFium et Tesseract avec le modèle linguistique prévu. Sans certains convertisseurs, l’application peut démarrer, mais elle conserve le document catalogué et signale que sa représentation dérivée manque.

## Sources et préparation

L'analyse parcourt le répertoire source en lecture seule, applique les filtres d'inclusion et d'exclusion configurés, puis répertorie les documents reconnus. Les doublons sont conservés pour le diagnostic, puis dédupliqués dans la vue utilisée pour le traitement. Les archives prises en charge peuvent être préparées dans un espace temporaire ; les fichiers extraits sont dérivés et ne remplacent pas le conteneur d'origine.

Après le contrôle préalable, ouvrez l'onglet « AIFA » et cliquez sur « Examiner les références AIFA » pour charger les médicaments des personnes sélectionnées. Recherchez par nom et principe actif ou par texte libre, sélectionnez un candidat exact ou à examiner, puis confirmez : SaniKey-ng vérifie la notice et le RCP avant d'enregistrer la référence. Si la vérification échoue, la référence n'est pas enregistrée et l'erreur apparaît près du médicament et dans le message général. Vous pouvez aussi indiquer explicitement le statut non AIFA.

Les formats pris en charge dépendent du type de document et des outils disponibles. Le catalogue actuel gère le texte, PDF, Markdown, HTML, les images JPEG/PNG, certains formats Office et DICOM. La conversion Office nécessite Pandoc ou LibreOffice selon le format ; l'OCR des PDF numérisés nécessite PDFium et Tesseract avec le modèle linguistique prévu. L'absence ou l'échec d'un convertisseur peut produire un avertissement et laisser le document d'origine répertorié sans représentation dérivée.

Les images sources ne font pas l'objet d'un OCR direct. Pour DICOM, les originaux restent disponibles ; les aperçus facilitent la consultation et ne sont pas des images diagnostiques. Avant toute utilisation opérationnelle, vérifiez les avertissements de la génération et la présence des documents attendus."#,
    },
    Chapter {
        title: "5. Sorties de la génération",
        body: r#"Pour chaque personne, la génération écrit dans `local_build`. Les principaux noms de répertoires et de fichiers correspondent au code actuel :

    generated/                     # exemple : local_build
      cache/extracted_text.json    # cache dérivé de l'extraction
      database/medical_archive.db  # base SQLite de consultation
      web/
        index.html                 # point d'entrée statique
        app.js
        style.css
        assets/
      rendered-documents/          # représentations créées pour certains formats
      web/data/                    # JSON exporté pour l'interface web
      manifests/manifest.json      # récapitulatif de la génération
      reports/build_report.json    # nombres, doublons et avertissements
      checksums.sha256             # empreintes des artefacts locaux

La structure réelle peut contenir d'autres fichiers produits par les traitements actifs, par exemple des sorties de paramètres, des éléments DICOM, des documents rendus et des notices de médicaments. Le cache est dérivé et limité à la personne. Les modes `full`, `validation` et OCR forcé ne réutilisent pas le cache.

`manifest.json` indique la version du schéma, l'ID de la personne, le mode, le nombre de documents, les avertissements et la date de génération. `build_report.json` indique les nombres, les doublons et les messages d'avertissement. `checksums.sha256` contient les empreintes des artefacts locaux. Ces fichiers servent à l'inspection et à la vérification ; ils ne constituent pas à eux seuls un reçu de copie USB.

Exemple synthétique du contenu de `manifests/manifest.json` (les champs et types correspondent au format généré) :

    {
      "schema_version": 1,
      "patient_id": "demo-person",
      "build_mode": "incremental",
      "documents": 2,
      "warnings": 1,
      "generated_at": "2026-01-15T10:30:00Z"
    }

Exemple synthétique de `reports/build_report.json` ; le message ci-dessous est inventé :

    {
      "patient_id": "demo-person",
      "documents": 2,
      "derived_documents": 0,
      "dicom_instances": 0,
      "total_records": 2,
      "duplicates": 0,
      "warnings": 1,
      "warning_messages": ["Avertissement synthétique : conversion indisponible"]
    }

Les identifiants et les valeurs sont des exemples : ils ne désignent aucune personne et n'attestent pas d'une génération réelle. Le schéma du rapport peut évoluer avec de nouveaux champs.

La barre de progression combine les personnes sélectionnées et les étapes achevées avec des pondérations indicatives : le pourcentage n'est pas une estimation du temps restant. Pendant l'OCR d'un document, il peut rester inchangé jusqu'à la fin du document. Les 100 % indiquent la fin du traitement des personnes sélectionnées ; vérifiez néanmoins le résultat et les avertissements.

L'interface web statique utilise des références relatives et doit pouvoir être ouverte hors ligne avec `file://`. Cette propriété des fichiers générés ne prouve pas à elle seule que tous les navigateurs ou supports ont été qualifiés."#,
    },
    Chapter {
        title: "6. De la génération à la clé USB",
        body: r#"Avant la distribution, vérifiez que le profil et les métadonnées sont valides, que la génération est terminée, que le rapport ne contient pas d'avertissements inattendus et que l'interface locale s'ouvre sans réseau. Conservez séparément les originaux faisant autorité et protégez les répertoires locaux, qui peuvent contenir des données de santé.

Le panneau USB Linux assemble les résultats des générations des personnes activées dans un nouveau répertoire image. Il refuse les destinations existantes ou qui chevauchent les entrées, puis valide le manifeste, les sommes de contrôle, les liens, la base de données et l'interface web. La racine de l'image contient :

    index.html                    # index avec les liens vers les personnes
    assets/sanikey-logo.svg
    SANIKEY-MANIFEST.json         # version, personnes et sommes de contrôle
    patients/<id-persona>/
      medical_archive.db
      documents/                  # sources copiées
      web/                        # interface statique, données et ressources
      medication-leaflets/        # si présent dans la génération
      rendered-documents/         # si présent
      technical/                  # si présent
      dicom-media/                # si présent
      dicom-previews/             # si présent
      dicom-viewers/              # si présent

Chaque personne reçoit aussi `web/usb-info.js`, qui contient des informations sur la copie, la version et la stratégie. La validation contrôle l'index racine, le manifeste et les sommes de contrôle, ainsi que les artefacts obligatoires et les liens internes.

La copie Linux met à jour le dossier `SaniKey` du volume choisi : ses fichiers peuvent être remplacés ou supprimés, tandis que les autres fichiers du volume restent intacts. Le volume doit être monté et la racine sélectionnée doit déjà exister. Avant la copie, le programme lit le point de montage, le système de fichiers, l'UUID et l'espace disponible, puis vérifie les UUID configurés, l'exigence exFAT et la marge minimale d'espace. La synchronisation refuse les arborescences qui se chevauchent et les liens symboliques et vérifie les fichiers écrits ; les autres contenus du volume restent intacts. L'interface exige une confirmation explicite et affiche le résultat de la vérification. Ouvrez `SaniKey/index.html` sur le volume ; les anciennes copies à la racine ne sont pas supprimées.

L'image contient des documents et des informations de santé. Le manifeste comprend les ID et les noms affichés des personnes, les UUID configurés et les sommes de contrôle ; `usb-info.js` comprend l'UUID de la personne et des détails de génération. Protégez le support et l'image temporaire comme des données privées, vérifiez la destination avant d'autoriser la copie et ne partagez pas ces fichiers dans des journaux ou signalements publics.

Dans cette interface, l'application et la génération USB sont spécifiques à Linux. Les clés USB physiques et les plateformes Windows et macOS restent à qualifier ; les tests avec des répertoires temporaires ne constituent pas une preuve sur des supports réels. La consultation statique ne nécessite pas de service local sur l'ordinateur qui ouvre l'index."#,
    },
    Chapter {
        title: "7. Avertissements, erreurs et reprise",
        body: r#"La génération peut se terminer avec des avertissements non bloquants, par exemple lorsqu'un convertisseur externe est indisponible ou ne parvient pas à produire un élément dérivé valide. Consultez `reports/build_report.json` et le récapitulatif affiché par l'application ; le nombre d'avertissements ne suffit pas à déterminer si le contenu attendu est complet.

Si le traitement d'une personne échoue pendant `build_all`, les sorties des personnes déjà terminées sont conservées pour permettre une reprise incrémentale. Ne supprimez pas manuellement les sorties pour « repartir de zéro » sans savoir quels fichiers sont générés et lesquels font autorité. Le cache peut être invalidé ou exclu selon le mode de génération ; les sources restent séparées.

Pour reprendre plus tard, choisissez « Quitter » puis « Enregistrer la session et quitter ». Attendez la fin des opérations et enregistrez ou abandonnez les brouillons : le texte non enregistré n'est pas inclus. À la réouverture du même profil, vous pouvez reprendre l'état encore valide ; les résultats dont les entrées ont changé doivent être régénérés et la copie USB doit être vérifiée à nouveau. Sous Windows, l'enregistrement et la reprise sont désactivés tant qu'une ACL privée n'a pas été vérifiée.

En cas d'erreur, notez la personne sélectionnée, l'étape, le code et le message de diagnostic, sans copier de contenu clinique dans des tickets ou journaux partagés. Les journaux de diagnostic et la trace peuvent contenir des données privées et nécessitent une activation explicite ; ils sont désactivés au démarrage. N'utilisez que des données de test synthétiques dans les signalements publics."#,
    },
    Chapter {
        title: "8. Glossaire et limites",
        body: r#"Génération : traitement local d'une personne qui produit une base de données, des exports, une interface web et des rapports.

Métadonnées gérées : informations fournies ou corrigées par l'opérateur, qui font autorité par rapport aux valeurs dérivées.

Élément dérivé : fichier produit par extraction, conversion, aperçu ou génération. Il peut être recréé et ne remplace pas l'original.

Manifeste : récapitulatif structuré de la génération. Ce n'est pas un certificat de distribution.

Interface hors ligne : pages statiques et ressources locales qui ne nécessitent pas de service SaniKey-ng ; la sortie prévue peut être ouverte avec `file://`.

USB : le produit final doit être copié sur le volume prévu et vérifié. Dans cette version, le flux complet d'assemblage et d'utilisation de supports physiques n'est pas encore qualifié.

Ce guide décrit les fonctions implémentées et les limites de qualification connues. Il ne certifie ni la disponibilité de tous les convertisseurs, ni la qualification de Windows, macOS ou de supports USB réels."#,
    },
    Chapter {
        title: "9. Guide, trace, préférences et informations",
        body: r#"« Guide », « Trace », « Préférences » et « Informations » sont des onglets distincts dans la navigation latérale. « Guide » permet d'ouvrir ce manuel dans une fenêtre indépendante avec un sommaire navigable. « Trace » contient les commandes de journalisation ; « Informations » affiche la version et les licences. « Préférences » ouvre les réglages personnels, indépendants des profils : langue, police, tailles de l'interface et de l'éditeur, couleurs du texte et des arrière-plans. Cliquez sur « Appliquer » pour activer immédiatement les préférences et la langue sans les enregistrer. Cliquez sur « Enregistrer les paramètres de l'interface » pour les conserver. « Rétablir les valeurs par défaut » rétablit et applique immédiatement les valeurs par défaut sans les enregistrer ; cliquez sur Enregistrer pour les conserver. Le contrôle signale un contraste faible.

La préférence « Éditeur au démarrage » propose les modes guidé, TOML avancé et externe. Si vous choisissez un éditeur externe, vous pouvez indiquer le programme à lancer. Dans l'onglet Configuration, cliquez sur « Ouvrir l'éditeur externe » : SaniKey-ng crée un fichier temporaire privé et le transmet au programme. L'éditeur peut rester ouvert. Enregistrez-y les modifications, puis cliquez sur « Importer les modifications de l'éditeur » pour les charger explicitement dans le brouillon SaniKey-ng. Cette étape n'applique pas le brouillon au profil. Vérifiez et validez le texte importé avant de cliquer sur « Appliquer ». « Fermer la session de l'éditeur » supprime le fichier temporaire sans fermer le programme externe.

Dans l'onglet « Trace », choisissez « Événements », « Diagnostic » ou « Trace complète », puis « Activer / appliquer le niveau ». Le diagnostic et la trace peuvent enregistrer des données de santé, des chemins et d'autres textes privés affichés dans l'interface : cochez d'abord la confirmation explicite pour cette session. Le niveau Événements n'enregistre pas le texte privé de l'interface. Pour arrêter la journalisation, cliquez sur « Désactiver » ; le niveau ne peut pas être modifié pendant une opération en cours.

La journalisation est désactivée au démarrage, limitée à la session et ne reconstitue pas les actions antérieures. La couverture du diagnostic et de la trace progresse et certaines informations peuvent manquer. Traitez les fichiers journaux comme des données privées et vérifiez leur contenu avant de les partager."#,
    },
    Chapter {
        title: "10. Fichiers de configuration et erreurs",
        body: concat!(
            r#"## Fichiers et formats

## Dépendances et ordre conseillé

    accounts.toml
        ↓ définit les chemins et références
    fichiers curés et paramètres de la personne
        ↓ utilisent les identifiants et répertoires configurés
    observation_imports.toml
        ↓ lit les sources et produit des sorties dérivées
    préflight → importation → build → validation de l’export USB

`accounts.toml` est le profil principal, avec la table racine `[global]` et des entrées `[[person]]`. `global.config_version` indique le schéma ; `global.repository_version` est accepté comme alias compatible. Il faut au moins une personne. Chaque entrée exige `id`, `display_name`, `source_documents`, `metadata_directory` et `local_build` ; `enabled` (vrai par défaut), `usb_uuid` et les sections `ui`, `search`, `ingestion` sont facultatifs. Les identifiants sont stables et uniques. Les chemins relatifs sont ancrés au dossier du profil, ou à la racine du dépôt si le fichier se trouve sous `config/` ; ils doivent séparer sources, métadonnées et sorties.

Les sections globales `[ui]`, `[search]`, `[ingestion]` et `[usb]` fournissent les valeurs par défaut. Les sections correspondantes d'une personne remplacent les valeurs UI et recherche ; ses filtres d'ingestion s'ajoutent aux filtres globaux. UI utilise une couleur `#rrggbb`, une densité `compact`/`comfortable`, l'ordre `asc`/`desc`, l'onglet initial et un mode de liens pris en charge ; `subtitle`, `background_image` et `background_opacity` règlent le texte et l'arrière-plan. Search utilise `dictionary` et `advanced_index_warning_mb`. USB utilise `usb_uuid`, `require_exfat`, `min_free_space_mb` et `copy_strategy` (`portable` ou `rsync-preferred`). Dans ingestion, `exclude_patterns` filtre avant le traitement et `include_patterns` peut réinclure un chemin exclu. Le parseur et le validateur fixent les valeurs admises et les défauts.

Le dictionnaire désigné par `search.dictionary` est un TOML avec les cartes `terms` et `months` ; chaque clé canonique possède une liste d'expansions. Il est facultatif. Les filtres sont des motifs de chemin, pas des expressions régulières.

Les métadonnées d'une personne sont en TOML. Les schémas actuels comprennent `clinical_summary.toml`, `document_tags.toml`, `medication_leaflets.toml`, `medications.toml`, `observations.toml`, `observation_imports.toml`, `procedures.toml`, `problems.toml`, `therapies.toml` et `timeline_events.toml`. Ils décrivent respectivement le résumé clinique, les étiquettes des documents, l'état/liens des notices, les médicaments, les points curés, les correspondances d'importation, les procédures, problèmes, thérapies et événements chronologiques. `observation_imports.toml` associe les colonnes source aux champs importés, dont `local_time` (`HH:MM` ou `HH:MM:SS`) et `time_of_day` (`morning`, `midday`, `evening` ou équivalents italiens). Les dictionnaires et alias ainsi que les règles partagées ont leurs propres schémas TOML. N'inventez pas de clés : utilisez l'éditeur guidé ou un modèle vierge. Les imports et sorties sont dérivés ; les fichiers curés sont les entrées de référence. Le JSON est utilisé dans les artefacts exportés, pas comme remplacement des TOML source.

Dans les métadonnées curées, `clinical_summary.toml` accepte `summary` (chaîne facultative) ; `document_tags.toml` utilise `[tags]` (ID de document → liste de chaînes). Chaque `[[problem]]` exige `id` et `title`, avec `status` facultatif (`unknown` par défaut). `[[medication]]` exige `id` et `name`; `active_ingredient`, `form` et `strength_per_unit` sont facultatifs. `[[leaflet]]` exige `medication_id`, `codice_sis`, `aic6`; `downloaded_at` et `source_fingerprint` sont facultatifs. `[[unavailable]]` exige `medication_id`; `reason` accepte uniquement `non_aifa` (défaut). `[[therapy]]` exige `medication_id`; `id` peut être généré, `start_date`, `end_date`, `dosage`, `role`, `schedule` (liste de chaînes) et `instructions` sont facultatifs. `[[procedure]]` exige `id`, `title`; `date` est facultative et `status` vaut `unknown` par défaut. `[[observation]]` exige `id`, `kind`, `value`, avec `date` facultative. `[[event]]` exige `id`, `title`; `start_date`, `end_date`, `links` (liste de chaînes) sont facultatifs et `source` vaut `manual` par défaut.

`observations/series.toml` contient des `[[series]]` exigeant `id`, `name`, `value_type`; `unit`, `description`, `synonyms` sont facultatifs et `warn_duplicate_same_day` vaut vrai par défaut. Chaque point exige `id`, `series_id`, `observation_date`, `source_type`, `source_reference`; il peut contenir `local_time`, `time_of_day`, `numeric_value`, `text_value`, `systolic`, `diastolic`, `pulse` et `note`.

`observation_imports.toml` exige `series` (`id`, `name`, `value_type`; `unit`, `description`, `warn_duplicate_same_day` facultatifs) et `source`. Chaque `[[source]]` exige `path` et une extraction qui exige `series_id` et `[source.columns]` (rôle → nom de colonne). Options source : `sheet`, `header_row`/`header_rows`, `data_start_row`, `fill_down`, `layout`, `matrix`; `source_reference` est facultatif et utilise le chemin par défaut. `extract` peut contenir plusieurs extractions. Options d'extraction : `note_columns`, `note_join` (défaut `; `), `static_note`, `date_policy` (défaut `exact`), `skip_invalid_dates`; `compound_value` peut préciser `column` et une regex `pattern`. Rôles pris en charge incluent `date`, `numeric_value`, `text_value`, `systolic`, `diastolic`, `pulse`, `local_time`, `time_of_day`. Les chemins relatifs sont résolus depuis `source_documents`; les fichiers CSV et feuilles de calcul pris en charge peuvent être importés.

Pour `layout = "repeating_matrix"`, `matrix.year`, `matrix.start_month` et `matrix.date_column_start` sont obligatoires ; la première colonne des dates est numérotée à partir de 1. `matrix.value_rows` est une liste non vide d'étiquettes de lignes. `matrix.block_height` est la hauteur du bloc (par défaut le nombre d'étiquettes plus un). `matrix.date_column`, `matrix.label_column` et `matrix.value_column` nomment les colonnes virtuelles utilisées par les extractions (défaut `Data`, `label`, `value`). Le mois avance lorsque le jour diminue dans l'en-tête. Les politiques `year_start` et `period_start` produisent une date conventionnelle approximative, pas une preuve du jour de mesure ; `exact` exige une date reconnue.

Le TOML des règles de paramètres (nommé `parameters.toml` dans le corpus ; le nom effectif est choisi par le profil) peut être commun et propre à une personne. Le fichier commun est requis pour la combinaison ; le fichier personne est facultatif et remplace les règles de même ID. Le `[discovery]` de la personne remplace la section commune seulement s'il est présent. `discovery` accepte les seuils positifs `min_label_length`, `max_label_length`, `max_label_words`, `min_occurrences`, `min_distinct_documents`, `min_distinct_dates` et `excluded_labels`. `[parameters.<id>]` exige `display_name`, `term`, `version`, `value_type` (`scalar`/`qualified-scalar`), `number_formats`, `unit_policy` (`required`, `allowed-but-unknown`, `assume-configured-unit`) et `enabled`. `term` doit exister dans le dictionnaire de recherche. Les champs facultatifs sont `series_id`, `units`, `canonical_unit`, `assumed_unit`, `minimum`, `maximum`, `document_categories`, `required_context`, `excluded_context`, `conversions`, `specimen` et `default_specimen_labels`; les limites doivent être cohérentes et `assumed_unit` est requis par la politique correspondante. Les formats admis sont `integer`, `decimal-comma`, `decimal-point`, `grouped-comma-decimal-point`, `grouped-point-decimal-comma`; chaque conversion contient `from_unit`, `to_unit`, `multiplier` et `offset`. Les alias et dictionnaires étendent les noms reconnus, sans modifier l'identité des sources. Les répertoires metadata et références effectifs proviennent du profil ; les exemples du corpus ne sont pas des chemins par défaut.

Les préférences du bureau sont privées, indépendantes du profil et non requises par le générateur. Les brouillons sont du TOML texte ; ils peuvent rester incomplets, mais ne s'appliquent qu'après validation. Vérifiez en-têtes, identifiants et références. Si le fichier actif a changé à l'extérieur, rechargez et comparez avant toute application.

## Messages et erreurs

Le panneau classe les résultats en configuration, confidentialité ou USB. « Annulée » indique une demande coopérative ; la destination peut être partiellement mise à jour. Vérifiez le volume et relancez la même opération. Les avertissements de génération ne bloquent pas le résultat : consultez le rapport de la personne et vérifiez les sorties manquantes.

Pour un TOML de profil ou de métadonnées, une syntaxe, clé, valeur ou champ invalide empêche l'analyse : corrigez la ligne indiquée et validez de nouveau. Un identifiant en double ou une référence absente demande des identifiants uniques et des références mises à jour. Un chemin absent, illisible, chevauchant ou une destination déjà présente demande de corriger chemin et permissions sans déplacer les sources. Pour un import, vérifiez colonnes, formats de date/heure et conflits avec les points curés ; ne donnez pas de sens clinique à une date interprétée de façon inattendue.

Pour une génération, les erreurs de lecture, conversion ou base de données indiquent un fichier inaccessible, un convertisseur absent/en échec ou un artefact invalide ; consultez le rapport technique, vérifiez l'original puis relancez après correction. Pour USB, une source ou un manifeste invalide demande une nouvelle validation/génération ; un espace insuffisant demande de libérer l'espace et respecter la marge ; un UUID, système de fichiers, montage ou identité modifiés demande d'arrêter et de sélectionner de nouveau le volume. Après une erreur de copie ou de vérification, consultez le résumé et relancez sur le même volume. La copie dans le dossier `SaniKey` conserve les autres fichiers du volume.

Le supplément italien `guide_error_reference_it.md` rassemble les erreurs à ID stable recensées et les remèdes vérifiés, notamment pour `config.*` et `usb.*`, ainsi que des messages sans ID et des catégories de détails dynamiques examinées. Les tests comparent les ID littéraux connus entre le code et le guide ; ils ne prouvent ni l'exhaustivité formelle ni chaque remède. Les chemins, causes du système et détails des services, d'UDisks/polkit, des convertisseurs et bibliothèques restent variables et ne sont pas énumérés de façon exhaustive. Lisez le message complet dans son contexte ; notez phase, code et remède essayé. Ne partagez pas de chemins personnels, journaux de diagnostic ou données de santé. Si le détail externe reste obscur, vérifiez permissions, espace et fichiers source, puis conservez localement le message complet pour l'assistance."#,
            "\n\n",
            include_str!("guide_error_reference_it.md")
        ),
    },
];

fn chapters(language: GuideLanguage) -> Vec<Chapter> {
    if language == GuideLanguage::Arabic {
        return guide_arabic::CHAPTERS_AR.to_vec();
    }
    let mut entries = match language {
        GuideLanguage::Italian => CHAPTERS,
        GuideLanguage::French => CHAPTERS_FR,
        GuideLanguage::English => guide_english::CHAPTERS_EN,
        GuideLanguage::German => guide_german::CHAPTERS_DE,
        GuideLanguage::Spanish => guide_spanish::CHAPTERS_ES,
        GuideLanguage::Chinese => guide_chinese::CHAPTERS_ZH,
        GuideLanguage::Arabic => unreachable!("la guida araba restituisce i capitoli tradotti"),
    }
    .to_vec();
    let final_chapter = entries.pop().expect("la guida contiene capitoli");
    let split = final_chapter
        .body
        .match_indices("\n## ")
        .find_map(|(index, _)| {
            let heading = &final_chapter.body[index + 4..];
            let title = heading.lines().next().unwrap_or_default().to_lowercase();
            (title.contains("error")
                || title.contains("erreur")
                || title.contains("fehler")
                || title.contains("errore")
                || title.contains("الأخطاء")
                || title.contains("错误"))
            .then_some(index + 1)
        })
        .expect("il capitolo finale contiene una sezione degli errori");
    let (configuration, errors) = final_chapter.body.split_at(split);
    let (configuration_title, errors_title) = match language {
        GuideLanguage::Italian => ("10. File di configurazione", "11. Errori"),
        GuideLanguage::French => ("10. Fichiers de configuration", "11. Erreurs"),
        GuideLanguage::English => ("10. Configuration files", "11. Errors"),
        GuideLanguage::German => ("10. Konfigurationsdateien", "11. Fehler"),
        GuideLanguage::Spanish => ("10. Archivos de configuración", "11. Errores"),
        GuideLanguage::Chinese => ("10. 配置文件", "11. 错误"),
        GuideLanguage::Arabic => ("10. ملفات الإعداد", "11. الأخطاء"),
    };
    entries.push(Chapter {
        title: configuration_title,
        body: configuration,
    });
    entries.push(Chapter {
        title: errors_title,
        body: errors,
    });
    entries
}

fn column_widths(available_width: f32, gap: f32, widest_index_label: f32) -> (f32, f32) {
    let columns_width = (available_width - gap).max(0.0);
    let index_width = (widest_index_label * 1.1).min(columns_width * 0.45);
    (index_width, columns_width - index_width)
}

struct HeadingNumbering {
    chapter: usize,
    sections: [usize; 5],
}

/// Numera i titoli del capitolo mantenendo i livelli gerarchici incontrati.
impl HeadingNumbering {
    fn new(chapter: usize) -> Self {
        Self {
            chapter,
            sections: [0; 5],
        }
    }

    fn next(&mut self, level: usize) -> String {
        let mut depth = level.saturating_sub(2).min(self.sections.len() - 1);
        while depth > 0 && self.sections[depth - 1] == 0 {
            depth -= 1;
        }
        self.sections[depth] += 1;
        self.sections[depth + 1..].fill(0);
        let mut number = self.chapter.to_string();
        for section in &self.sections[..=depth] {
            number.push('.');
            number.push_str(&section.to_string());
        }
        number
    }
}

fn markdown_heading(line: &str) -> Option<(usize, &str)> {
    let trimmed = line.trim();
    let level = trimmed.bytes().take_while(|byte| *byte == b'#').count();
    ((2..=6).contains(&level) && trimmed.as_bytes().get(level) == Some(&b' '))
        .then(|| (level, &trimmed[level + 1..]))
}

fn render_markdown(
    ui: &mut egui::Ui,
    paragraph: &str,
    body_font_size: f32,
    code_font_size: f32,
    numbering: &mut HeadingNumbering,
    capture_heading: &mut dyn FnMut(&str),
) {
    if paragraph.lines().count() > 1 {
        for line in paragraph.lines() {
            render_markdown(
                ui,
                line,
                body_font_size,
                code_font_size,
                numbering,
                capture_heading,
            );
        }
        return;
    }
    let trimmed = paragraph.trim();
    if let Some((level, heading)) = markdown_heading(trimmed) {
        let heading = heading.replace('`', "").replace("**", "");
        let number = numbering.next(level);
        let increment = match level {
            2 => 6.0,
            3 => 4.0,
            _ => 2.0,
        };
        ui.add_space(if level == 2 { 10.0 } else { 6.0 });
        let heading = format!("{number} {heading}");
        capture_heading(&heading);
        ui.label(crate::typography::bold(heading).size(body_font_size + increment));
        return;
    }
    let (bullet, text) = trimmed
        .strip_prefix("- ")
        .map_or((false, trimmed), |text| (true, text));
    ui.horizontal_wrapped(|ui| {
        if bullet {
            ui.label(egui::RichText::new("•").size(body_font_size));
        }
        let mut rest = text;
        while !rest.is_empty() {
            let code = rest.find('`');
            let bold = rest.find("**");
            let next = match (code, bold) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (Some(a), None) | (None, Some(a)) => Some(a),
                (None, None) => None,
            };
            let Some(start) = next else {
                ui.label(egui::RichText::new(rest).size(body_font_size));
                break;
            };
            if start > 0 {
                ui.label(egui::RichText::new(&rest[..start]).size(body_font_size));
            }
            if rest[start..].starts_with('`') {
                if let Some(end) = rest[start + 1..].find('`') {
                    ui.label(
                        egui::RichText::new(&rest[start + 1..start + 1 + end])
                            .monospace()
                            .size(code_font_size),
                    );
                    rest = &rest[start + end + 2..];
                } else {
                    ui.label(egui::RichText::new(&rest[start..]).size(body_font_size));
                    break;
                }
            } else if let Some(end) = rest[start + 2..].find("**") {
                ui.label(
                    egui::RichText::new(&rest[start + 2..start + 2 + end])
                        .size(body_font_size)
                        .strong(),
                );
                rest = &rest[start + end + 4..];
            } else {
                ui.label(egui::RichText::new(&rest[start..]).size(body_font_size));
                break;
            }
        }
    });
}

/// Stato UI della guida integrata.
#[derive(Clone, Debug, Default)]
pub struct GuideState {
    selected_chapter: usize,
}

/// Gestisce la navigazione persistente tra capitoli della guida.
impl GuideState {
    /// Disegna indice navigabile e contenuto nella lingua selezionata.
    pub fn ui_in_language(
        &mut self,
        ui: &mut egui::Ui,
        language: GuideLanguage,
        session: Option<&Session>,
        log_failure: &mut bool,
    ) {
        let chapters = chapters(language);
        let trace = trace_current(Component::Desktop, "desktop::guide::GuideState::ui", || {
            vec![
                TraceField::new("selected_chapter", TraceValue::data(self.selected_chapter)),
                TraceField::new("session_active", TraceValue::data(session.is_some())),
            ]
        });
        ui.heading(
            PresentedText::new(
                match language {
                    GuideLanguage::Italian => "Guida SaniKey-ng",
                    GuideLanguage::French => "Guide SaniKey-ng",
                    GuideLanguage::English => "SaniKey-ng Guide",
                    GuideLanguage::German => "SaniKey-ng-Anleitung",
                    GuideLanguage::Spanish => "Guía de SaniKey-ng",
                    GuideLanguage::Chinese => "SaniKey-ng 指南",
                    GuideLanguage::Arabic => "دليل SaniKey-ng",
                },
                Classification::Public,
            )
            .capture(session, log_failure, DisplayControl::new("guide_heading")),
        );
        ui.separator();
        let available_width = ui.available_width();
        let column_gap = ui.spacing().item_spacing.x;
        let guide_body_size = ui.style().text_styles[&egui::TextStyle::Body].size + 2.0;
        let button_font = egui::FontId::proportional(guide_body_size);
        let code_font_size = ui.style().text_styles[&egui::TextStyle::Monospace].size;
        let button_padding = ui.spacing().button_padding.x;
        let widest_index_label = ui.fonts_mut(|fonts| {
            chapters
                .iter()
                .map(|chapter| {
                    fonts
                        .layout_no_wrap(
                            chapter.title.to_owned(),
                            button_font.clone(),
                            egui::Color32::WHITE,
                        )
                        .size()
                        .x
                })
                .fold(0.0_f32, f32::max)
                + button_padding * 2.0
        });
        let (index_width, text_width) =
            column_widths(available_width, column_gap, widest_index_label);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(index_width, ui.available_height()),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("sanikey-guide-index")
                        .show(ui, |ui| {
                            ui.strong(
                                PresentedText::new(
                                    match language {
                                        GuideLanguage::Italian => "Indice",
                                        GuideLanguage::French => "Sommaire",
                                        GuideLanguage::English => "Contents",
                                        GuideLanguage::German => "Inhalt",
                                        GuideLanguage::Spanish => "Índice",
                                        GuideLanguage::Chinese => "目录",
                                        GuideLanguage::Arabic => "الفهرس",
                                    },
                                    Classification::Public,
                                )
                                .capture(
                                    session,
                                    log_failure,
                                    DisplayControl::new("guide_index_heading"),
                                ),
                            );
                            for (index, chapter) in chapters.iter().enumerate() {
                                let label =
                                    PresentedText::new(chapter.title, Classification::Public)
                                        .capture(
                                            session,
                                            log_failure,
                                            DisplayControl::indexed("guide_index", index, None),
                                        );
                                if ui
                                    .selectable_label(
                                        self.selected_chapter == index,
                                        egui::RichText::new(label).size(guide_body_size),
                                    )
                                    .clicked()
                                {
                                    self.selected_chapter = index;
                                    if let Some(session) = session {
                                        match session.start_control_action(
                                            Activity::GuiGuideChapterSelected,
                                            DisplayControl::new("guide_index"),
                                        ) {
                                            Ok(operation) => {
                                                if operation.finish(Outcome::Succeeded).is_err() {
                                                    *log_failure = true;
                                                }
                                            }
                                            Err(_) => *log_failure = true,
                                        }
                                    }
                                }
                            }
                        });
                },
            );
            ui.allocate_ui_with_layout(
                egui::vec2(text_width, ui.available_height()),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("sanikey-guide-content")
                        .show(ui, |ui| {
                            let chapter_index = self.selected_chapter.min(chapters.len() - 1);
                            let chapter = &chapters[chapter_index];
                            let mut numbering = HeadingNumbering::new(chapter_index + 1);
                            ui.label(
                                crate::typography::bold(
                                    PresentedText::new(chapter.title, Classification::Public)
                                        .capture(
                                            session,
                                            log_failure,
                                            DisplayControl::new("guide_chapter_heading"),
                                        ),
                                )
                                .size(guide_body_size + 8.0),
                            );
                            ui.add_space(8.0);
                            for (paragraph_index, paragraph) in
                                chapter.body.split("\n\n").enumerate()
                            {
                                if paragraph.lines().all(|line| line.starts_with("    ")) {
                                    let code = paragraph
                                        .lines()
                                        .map(|line| line.strip_prefix("    ").unwrap_or(line))
                                        .collect::<Vec<_>>()
                                        .join("\n");
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(
                                                PresentedText::new(&code, Classification::Public)
                                                    .capture(
                                                        session,
                                                        log_failure,
                                                        DisplayControl::indexed(
                                                            "guide_example",
                                                            self.selected_chapter,
                                                            Some(paragraph_index),
                                                        ),
                                                    ),
                                            )
                                            .monospace()
                                            .size(code_font_size),
                                        )
                                        .wrap(),
                                    );
                                } else if self.selected_chapter == 7
                                    && !paragraph
                                        .lines()
                                        .any(|line| markdown_heading(line).is_some())
                                {
                                    let presented =
                                        PresentedText::new(paragraph, Classification::Public)
                                            .capture(
                                                session,
                                                log_failure,
                                                DisplayControl::indexed(
                                                    "guide_text",
                                                    self.selected_chapter,
                                                    Some(paragraph_index),
                                                ),
                                            );
                                    if let Some((term, definition)) = presented.split_once(": ") {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                crate::typography::bold(format!("{term}:"))
                                                    .size(guide_body_size),
                                            );
                                            ui.label(
                                                egui::RichText::new(definition)
                                                    .size(guide_body_size),
                                            );
                                        });
                                    } else {
                                        ui.label(
                                            egui::RichText::new(presented).size(guide_body_size),
                                        );
                                    }
                                } else if self.selected_chapter >= 9
                                    || self.selected_chapter == 3
                                    || paragraph
                                        .lines()
                                        .any(|line| markdown_heading(line).is_some())
                                    || paragraph.contains('`')
                                    || paragraph.contains("**")
                                {
                                    let content =
                                        PresentedText::new(paragraph, Classification::Public)
                                            .capture(
                                                session,
                                                log_failure,
                                                DisplayControl::indexed(
                                                    "guide_text",
                                                    self.selected_chapter,
                                                    Some(paragraph_index),
                                                ),
                                            );
                                    let mut heading_index = 0;
                                    let mut capture_heading = |heading: &str| {
                                        PresentedText::new(heading, Classification::Public)
                                            .capture(
                                                session,
                                                log_failure,
                                                DisplayControl::nested(
                                                    "guide_subheading",
                                                    chapter_index,
                                                    paragraph_index,
                                                    heading_index,
                                                ),
                                            );
                                        heading_index += 1;
                                    };
                                    render_markdown(
                                        ui,
                                        content,
                                        guide_body_size,
                                        code_font_size,
                                        &mut numbering,
                                        &mut capture_heading,
                                    );
                                } else {
                                    ui.label(
                                        egui::RichText::new(
                                            PresentedText::new(paragraph, Classification::Public)
                                                .capture(
                                                    session,
                                                    log_failure,
                                                    DisplayControl::indexed(
                                                        "guide_text",
                                                        self.selected_chapter,
                                                        Some(paragraph_index),
                                                    ),
                                                ),
                                        )
                                        .size(guide_body_size),
                                    );
                                }
                                ui.add_space(8.0);
                            }
                        });
                },
            );
        });
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::record(&[
                TraceField::new("selected_chapter", TraceValue::data(self.selected_chapter)),
                TraceField::new("log_failure", TraceValue::data(*log_failure)),
            ]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::guide_chinese::CHAPTERS_ZH;
    use super::guide_english::CHAPTERS_EN;
    use super::guide_german::CHAPTERS_DE;
    use super::{CHAPTERS, CHAPTERS_FR, GuideLanguage, GuideState, column_widths};
    use crate::presentation::{Classification, PresentedText};
    use eframe::egui;

    const SCREEN: egui::Vec2 = egui::vec2(1280.0, 1000.0);

    fn frame(
        state: &mut GuideState,
        context: &egui::Context,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        frame_in_language(state, context, GuideLanguage::Italian, events)
    }

    fn frame_in_language(
        state: &mut GuideState,
        context: &egui::Context,
        language: GuideLanguage,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
                events,
                ..Default::default()
            },
            |ui| {
                let mut log_failure = false;
                state.ui_in_language(ui, language, None, &mut log_failure);
            },
        )
    }

    fn text_y(output: &egui::FullOutput, text: &str) -> f32 {
        output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(galley) if galley.galley.text() == text => {
                    Some(galley.visual_bounding_rect().center().y)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("testo guida non renderizzato: {text}"))
    }

    #[test]
    fn indice_e_capitoli_sono_coerenti_e_pubblici() {
        assert!(!CHAPTERS.is_empty());
        for (index, chapter) in CHAPTERS.iter().enumerate() {
            assert!(!chapter.title.trim().is_empty());
            assert!(!chapter.body.trim().is_empty());
            assert_eq!(
                PresentedText::new(chapter.title, Classification::Public)
                    .diagnostic()
                    .as_deref(),
                Some(chapter.title)
            );
            assert!(
                CHAPTERS[..index]
                    .iter()
                    .all(|previous| previous.title != chapter.title)
            );
        }
    }

    #[test]
    fn capitoli_configurazione_ed_errori_sono_separati_in_ogni_lingua() {
        for language in [
            GuideLanguage::Italian,
            GuideLanguage::French,
            GuideLanguage::English,
            GuideLanguage::German,
            GuideLanguage::Spanish,
            GuideLanguage::Chinese,
            GuideLanguage::Arabic,
        ] {
            let chapters = super::chapters(language);
            assert_eq!(chapters.len(), 11);
            assert!(chapters[9].title.starts_with("10."));
            assert!(chapters[10].title.starts_with("11."));
            assert!(chapters[9].body.contains("accounts.toml"));
            assert!(!chapters[9].body.contains("Famiglie di messaggi e diagnosi"));
            let dynamic_errors_heading = if language == GuideLanguage::Arabic {
                "أخطاء بلا معرّف ثابت"
            } else {
                "Errori senza ID statico"
            };
            assert!(chapters[10].body.contains(dynamic_errors_heading));
        }
        let context = egui::Context::default();
        let mut state = GuideState {
            selected_chapter: 9,
        };
        let mut output =
            frame_in_language(&mut state, &context, GuideLanguage::Italian, Vec::new());
        let visible_text = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(visible_text.contains("File e formati"));
        assert!(!visible_text.contains("## File e formati"));
        output.textures_delta.clear();
    }

    #[test]
    fn guida_araba_traduce_i_capitoli_e_il_riferimento_errori() {
        let chapters = super::chapters(GuideLanguage::Arabic);
        assert_eq!(chapters.len(), 11);
        assert_eq!(chapters[9].title, "10. ملفات الإعدادات");
        assert_eq!(chapters[10].title, "11. الأخطاء");
        assert!(chapters[0].body.contains("يُعدّ SaniKey-ng وسيلة محلية"));
        assert!(chapters[9].body.contains("### `accounts.toml`"));
        assert!(chapters[9].body.contains("### `observation_imports.toml`"));
        assert!(chapters[10].body.contains("## الرسائل والأخطاء"));
        assert!(
            chapters[10]
                .body
                .contains("يعرض الملحق العربي التالي الإرشادات التقنية")
        );
        assert!(chapters[10].body.contains("ملحق مرجع الأخطاء بالعربية"));
        assert!(chapters[10].body.contains("المراجع التقنية لهذه الفقرة"));
        assert!(!chapters[10].body.contains("بقي هذا الملحق بالإيطالية"));

        let italian = include_str!("guide_error_reference_it.md");
        let arabic = include_str!("guide_error_reference_ar.md");
        let inline_tokens = |text: &str| {
            text.split('`')
                .skip(1)
                .step_by(2)
                .map(str::to_owned)
                .collect::<std::collections::BTreeSet<_>>()
        };
        let technical_groups = |text: &str, marker: Option<&str>| {
            text.split("\n\n")
                .filter(|paragraph| marker.is_none_or(|value| paragraph.starts_with(value)))
                .map(|paragraph| {
                    paragraph
                        .split('`')
                        .skip(1)
                        .step_by(2)
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                })
                .filter(|tokens| !tokens.is_empty())
                .collect::<Vec<_>>()
        };
        let italian_groups = technical_groups(italian, None);
        let arabic_groups = technical_groups(arabic, Some("المراجع التقنية لهذه الفقرة: "));
        let arabic_tokens = arabic_groups
            .iter()
            .flatten()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(
            inline_tokens(italian),
            arabic_tokens,
            "il riferimento arabo deve conservare ogni ID e parametro tecnico del riferimento italiano"
        );
        assert_eq!(
            italian_groups, arabic_groups,
            "ogni rimedio arabo deve restare associato allo stesso gruppo tecnico del riferimento italiano"
        );

        let context = egui::Context::default();
        let mut state = GuideState {
            selected_chapter: 10,
        };
        let mut output = frame_in_language(&mut state, &context, GuideLanguage::Arabic, Vec::new());
        let visible_text = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(visible_text.contains("دليل SaniKey-ng"));
        assert!(visible_text.contains("11. الأخطاء"));
        assert!(visible_text.contains("يصنف التطبيق النتائج إلى إعدادات وخصوصية وUSB."));
        output.textures_delta.clear();
    }

    #[test]
    fn guida_copre_file_configurazione_formati_e_rimedi_errori() {
        let chapter = CHAPTERS.last().expect("capitolo configurazione");
        for expected in [
            "accounts.toml",
            "repository_version",
            "source_documents",
            "metadata_directory",
            "local_build",
            "default_tab",
            "advanced_index_warning_mb",
            "min_free_space_mb",
            "#2563eb",
            "rsync-preferred",
            "advanced_index_warning_mb",
            "exclude_patterns",
            "clinical_summary.toml",
            "document_tags.toml",
            "medication_leaflets.toml",
            "medications.toml",
            "observations.toml",
            "observation_imports.toml",
            "procedures.toml",
            "problems.toml",
            "therapies.toml",
            "timeline_events.toml",
            "parameters.toml",
            "strength_per_unit",
            "codice_sis",
            "aic6",
            "source_fingerprint",
            "warn_duplicate_same_day",
            "source_type",
            "note_join",
            "pattern",
            "medication_id",
            "start_date",
            "source_reference",
            "numeric_value",
            "document_tags.toml",
            "grouped-comma-decimal-point",
            "excluded_labels",
            "assume-configured-unit",
            "header_rows",
            "data_start_row",
            "fill_down",
            "date_policy",
            "skip_invalid_dates",
            "compound_value",
            "note_columns",
            "clinical_summary.toml",
            "document_tags.toml",
            "observation_date",
            "warn_duplicate_same_day",
            "canonical_unit",
            "required_context",
            "document_categories",
            "default_specimen_labels",
            "search.dictionary",
            "copy_strategy",
            "#rrggbb",
            "config.*",
            "usb.*",
            "permessi",
            "spazio insufficiente",
        ] {
            assert!(chapter.body.contains(expected), "guida senza {expected}");
        }
        let french = CHAPTERS_FR.last().expect("chapitre configuration");
        for expected in [
            "accounts.toml",
            "observation_imports.toml",
            "problems.toml",
            "config.*",
            "usb.*",
        ] {
            assert!(
                french.body.contains(expected),
                "guide française sans {expected}"
            );
        }
    }

    #[test]
    fn catalogo_errori_copre_tutte_le_famiglie_stabili_inventariate() {
        const FAMILIES: &[&str] = &[
            "config",
            "profile",
            "accounts",
            "dictionary",
            "metadata",
            "clinical_summary",
            "document_tags",
            "problems",
            "medications",
            "medication_leaflets",
            "therapies",
            "procedures",
            "timeline_events",
            "observations",
            "observation_imports",
            "import_state",
            "series",
            "points",
            "parameter_rules",
            "parameters",
            "parameter_slices",
            "build",
            "container_staging",
            "containers",
            "inventory",
            "document",
            "documents",
            "frontend",
            "database",
            "usb",
            "usb_copy",
            "usb_image",
            "linux_volume",
            "aifa",
            "dicom",
            "dicom_media",
            "dicom_previews",
            "viewer",
            "export",
            "exports",
            "report",
            "manifest",
            "privacy",
            "desktop",
            "config_editor",
            "editor",
            "settings",
            "session",
            "cli",
            "operation",
        ];
        let guide = CHAPTERS.last().unwrap().body;
        for family in FAMILIES {
            assert!(
                guide.contains(&format!("`{family}.*`")),
                "famiglia non documentata: {family}"
            );
        }
        fn rust_files(directory: &std::path::Path, files: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    rust_files(&path, files);
                } else if path.extension().is_some_and(|extension| extension == "rs") {
                    files.push(path);
                }
            }
        }
        let desktop = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let core = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../sanikey-core/src");
        let mut files = Vec::new();
        rust_files(&desktop, &mut files);
        rust_files(&core, &mut files);
        let mut ids = std::collections::BTreeSet::new();
        for path in files {
            let source = std::fs::read_to_string(path).unwrap();
            for literal in source.split('"').skip(1).step_by(2) {
                let Some((family, suffix)) = literal.split_once('.') else {
                    continue;
                };
                if FAMILIES.contains(&family)
                    && !suffix.is_empty()
                    && suffix.chars().all(|character| {
                        character.is_ascii_lowercase()
                            || character.is_ascii_digit()
                            || matches!(character, '.' | '_' | '-')
                    })
                {
                    ids.insert((family.to_owned(), literal.to_owned()));
                }
            }
        }
        assert!(
            ids.len() > 250,
            "inventario ID applicativi incompleto: {}",
            ids.len()
        );
        for (family, id) in ids {
            assert!(
                guide.contains(&format!("`{family}.*`")),
                "ID senza rimedio catalogato: {id}"
            );
        }
    }

    #[test]
    fn guida_integrata_contiene_riferimenti_usb_statici_verificati_e_casi_dinamici() {
        for language in [
            GuideLanguage::Italian,
            GuideLanguage::French,
            GuideLanguage::English,
            GuideLanguage::German,
            GuideLanguage::Spanish,
            GuideLanguage::Chinese,
            GuideLanguage::Arabic,
        ] {
            let guide = super::chapters(language)
                .last()
                .expect("capitolo errori")
                .body;
            for (source, operation_labels) in [
                (
                    include_str!("../../sanikey-core/src/usb_copy.rs"),
                    [
                        "usb.copy.validate",
                        "usb.copy.validate_image",
                        "usb.copy.validate_image_linux_volume",
                        "usb.copy.validate_linux_volume",
                    ]
                    .as_slice(),
                ),
                (
                    include_str!("../../sanikey-core/src/usb_image.rs"),
                    [].as_slice(),
                ),
                (
                    include_str!("../../sanikey-core/src/linux_volume.rs"),
                    [].as_slice(),
                ),
            ] {
                for id in source.split('"').skip(1).step_by(2) {
                    if (id.starts_with("usb.copy.")
                        || id.starts_with("usb.image.")
                        || id.starts_with("usb.linux."))
                        && !operation_labels.contains(&id)
                    {
                        assert!(guide.contains(&format!("`{id}`")), "guida senza {id}");
                    }
                }
            }
            let (dynamic_errors_heading, privacy_notice) = if language == GuideLanguage::Arabic {
                ("أخطاء بلا معرّف ثابت", "بيانات صحية أو مسارات شخصية")
            } else {
                (
                    "Errori senza ID statico",
                    "dati sanitari o percorsi personali",
                )
            };
            assert!(guide.contains(dynamic_errors_heading));
            assert!(guide.contains(privacy_notice));
        }
    }

    #[test]
    fn guida_integrata_contiene_id_statici_delle_altre_famiglie_verificate() {
        const FAMILIES: &[&str] = &[
            "aifa",
            "build",
            "config",
            "config_editor",
            "containers",
            "database",
            "desktop",
            "dicom",
            "editor",
            "exports",
            "frontend",
            "inventory",
            "metadata",
            "observation_imports",
            "office",
            "parameter_rules",
            "parameter_slices",
            "parameters",
            "privacy",
            "report",
            "txt",
        ];
        const OPERATION_LABELS: &[&str] = &[
            "aifa.download",
            "aifa.search",
            "build.patient",
            "build.all",
            "cli.info",
            "config.apply",
            "config.edit",
            "config.export",
            "config.import",
            "config.reload",
            "config.save",
            "database.build",
            "desktop.build",
            "document.build",
            "export.markdown",
            "export.report",
            "frontend.build",
            "metadata.load",
            "observations.import",
            "parameters.report",
            "build.generate",
            "config.validate",
            "aifa.metadata.loaded",
            "aifa.reference.saved",
            "aifa.search.candidate_counts",
            "aifa.search.no_candidates",
            "aifa.status.non_applicable_saved",
            "desktop.profile.loaded",
            "desktop.settings.test",
            "aifa.test.probe",
            "config_editor.rs",
            "observation_imports.toml",
            "parameters.toml",
            "metadata.dcm",
            "parameters.common.toml",
            "report.docx",
            "report.html",
            "report.json",
            "report.pdf",
            "report.txt",
        ];
        let guides = [
            GuideLanguage::Italian,
            GuideLanguage::French,
            GuideLanguage::English,
            GuideLanguage::German,
            GuideLanguage::Spanish,
            GuideLanguage::Chinese,
            GuideLanguage::Arabic,
        ]
        .map(|language| {
            super::chapters(language)
                .last()
                .expect("capitolo errori")
                .body
        });
        let mut files = Vec::new();
        fn rust_files(directory: &std::path::Path, files: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    rust_files(&path, files);
                } else if path.extension().is_some_and(|extension| extension == "rs") {
                    files.push(path);
                }
            }
        }
        let desktop = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let core = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../sanikey-core/src");
        rust_files(&desktop, &mut files);
        rust_files(&core, &mut files);
        let mut ids = std::collections::BTreeSet::new();
        for path in files {
            let source = std::fs::read_to_string(path).unwrap();
            for literal in source.split('"').skip(1).step_by(2) {
                let Some((family, suffix)) = literal.split_once('.') else {
                    continue;
                };
                if FAMILIES.contains(&family)
                    && !suffix.is_empty()
                    && !literal.starts_with("test.")
                    && !OPERATION_LABELS.contains(&literal)
                    && suffix.chars().all(|character| {
                        character.is_ascii_lowercase()
                            || character.is_ascii_digit()
                            || matches!(character, '.' | '_' | '-')
                    })
                {
                    ids.insert(literal.to_owned());
                }
            }
        }
        for guide in guides {
            let missing: Vec<_> = ids
                .iter()
                .filter(|id| !guide.contains(&format!("`{id}`")))
                .collect();
            assert!(
                missing.is_empty(),
                "ID statici senza rimedio nel supplemento guida: {missing:#?}"
            );
        }
    }

    #[test]
    fn guida_francese_contient_tous_les_chapitres_sans_reprendre_le_texte_italien() {
        assert_eq!(CHAPTERS_FR.len(), CHAPTERS.len());
        for (italian, french) in CHAPTERS.iter().zip(CHAPTERS_FR) {
            assert_ne!(french.title, italian.title);
            assert_ne!(french.body, italian.body);
            assert!(!french.title.trim().is_empty());
            assert!(!french.body.trim().is_empty());
            assert!(!french.body.contains("Questa guida descrive"));
            assert!(!french.body.contains("Apri «Aiuto»"));
        }
    }

    #[test]
    fn guida_inglese_contiene_tutti_i_capitoli_e_conserva_i_riferimenti_tecnici() {
        assert_eq!(CHAPTERS_EN.len(), CHAPTERS.len());
        for (italian, english) in CHAPTERS.iter().zip(CHAPTERS_EN) {
            assert_ne!(english.title, italian.title);
            assert_ne!(english.body, italian.body);
            assert!(!english.title.trim().is_empty());
            assert!(!english.body.trim().is_empty());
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
                CHAPTERS_EN
                    .iter()
                    .any(|chapter| chapter.body.contains(token)),
                "English guide lost technical token {token}"
            );
        }
    }

    #[test]
    fn guida_tedesca_enthaelt_alle_kapitel_und_bewahrt_technische_verweise() {
        assert_eq!(CHAPTERS_DE.len(), CHAPTERS.len());
        for (italian, german) in CHAPTERS.iter().zip(CHAPTERS_DE) {
            assert_ne!(german.title, italian.title);
            assert_ne!(german.body, italian.body);
            assert!(!german.title.trim().is_empty());
            assert!(!german.body.trim().is_empty());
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
                CHAPTERS_DE
                    .iter()
                    .any(|chapter| chapter.body.contains(token)),
                "German guide lost technical token {token}"
            );
        }
    }

    #[test]
    fn la_guida_cinese_contiene_tutti_i_capitoli_e_i_riferimenti_tecnici() {
        assert_eq!(CHAPTERS_ZH.len(), CHAPTERS.len());
        for (italian, chinese) in CHAPTERS.iter().zip(CHAPTERS_ZH) {
            assert_ne!(chinese.title, italian.title);
            assert_ne!(chinese.body, italian.body);
            assert!(!chinese.title.trim().is_empty());
            assert!(!chinese.body.trim().is_empty());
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
                CHAPTERS_ZH
                    .iter()
                    .any(|chapter| chapter.body.contains(token)),
                "中文指南缺少技术引用 {token}"
            );
        }
        assert!(CHAPTERS_ZH[5].body.contains("`SaniKey` 文件夹"));
        assert!(CHAPTERS_ZH[5].body.contains("其他文件保持不变"));
    }

    #[test]
    fn la_vue_francaise_affiche_son_titre_son_sommaire_et_son_contenu() {
        let context = egui::Context::default();
        let mut state = GuideState::default();
        let output = frame_in_language(&mut state, &context, GuideLanguage::French, Vec::new());
        let visible = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>();
        output.drop_without_applying_deltas();
        assert!(visible.iter().any(|text| text == "Guide SaniKey-ng"));
        assert!(visible.iter().any(|text| text == "Sommaire"));
        assert!(
            visible
                .iter()
                .any(|text| text.contains("À quoi sert SaniKey-ng"))
        );
        assert!(visible.iter().any(|text| text.contains("générateur")));
    }

    #[test]
    fn la_vue_anglaise_affiche_son_titre_son_sommaire_et_son_contenu() {
        let context = egui::Context::default();
        let mut state = GuideState::default();
        let output = frame_in_language(&mut state, &context, GuideLanguage::English, Vec::new());
        let visible = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>();
        output.drop_without_applying_deltas();
        assert!(visible.iter().any(|text| text == "SaniKey-ng Guide"));
        assert!(visible.iter().any(|text| text == "Contents"));
        assert!(
            visible
                .iter()
                .any(|text| text.contains("What SaniKey-ng is for"))
        );
        assert!(visible.iter().any(|text| text.contains("generator")));
    }

    #[test]
    fn die_deutsche_ansicht_zeigt_titel_inhaltsverzeichnis_und_inhalt() {
        let context = egui::Context::default();
        let mut state = GuideState::default();
        let output = frame_in_language(&mut state, &context, GuideLanguage::German, Vec::new());
        let visible = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>();
        output.drop_without_applying_deltas();
        assert!(visible.iter().any(|text| text == "SaniKey-ng-Anleitung"));
        assert!(visible.iter().any(|text| text == "Inhalt"));
        assert!(
            visible
                .iter()
                .any(|text| text.contains("Wofür SaniKey-ng gedacht ist"))
        );
        assert!(visible.iter().any(|text| text.contains("Generator")));
    }

    #[test]
    fn la_vue_espanola_muestra_su_titulo_indice_y_contenido() {
        let context = egui::Context::default();
        let mut state = GuideState::default();
        let output = frame_in_language(&mut state, &context, GuideLanguage::Spanish, Vec::new());
        let visible = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>();
        output.drop_without_applying_deltas();
        assert!(visible.iter().any(|text| text == "Guía de SaniKey-ng"));
        assert!(visible.iter().any(|text| text == "Índice"));
        assert!(
            visible
                .iter()
                .any(|text| text.contains("Para qué sirve SaniKey-ng"))
        );
        assert!(visible.iter().any(|text| text.contains("generador")));
    }

    #[test]
    fn la_vue_cinese_mostra_titolo_indice_e_contenuto() {
        let context = egui::Context::default();
        let mut state = GuideState::default();
        let output = frame_in_language(&mut state, &context, GuideLanguage::Chinese, Vec::new());
        let visible = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>();
        output.drop_without_applying_deltas();
        assert!(visible.iter().any(|text| text == "SaniKey-ng 指南"));
        assert!(visible.iter().any(|text| text == "目录"));
        assert!(
            visible
                .iter()
                .any(|text| text.contains("SaniKey-ng 的用途"))
        );
        assert!(visible.iter().any(|text| text.contains("生成器")));
    }

    #[test]
    fn les_exemples_monospaces_suivent_la_taille_configuree() {
        let context = egui::Context::default();
        let configured_size = 22.0;
        context.set_theme(egui::Theme::Light);
        context.style_mut_of(egui::Theme::Light, |style| {
            style.text_styles.insert(
                egui::TextStyle::Monospace,
                egui::FontId::monospace(configured_size),
            );
        });
        let mut state = GuideState {
            selected_chapter: 2,
        };
        let output = frame(&mut state, &context, Vec::new());
        let rendered_size = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) if text.galley.job.text.starts_with("[global]") => {
                    text.galley
                        .job
                        .sections
                        .first()
                        .map(|section| section.format.font_id.size)
                }
                _ => None,
            });
        output.drop_without_applying_deltas();
        assert_eq!(rendered_size, Some(configured_size));
    }

    #[test]
    fn corps_du_guide_ajoute_deux_points_a_la_taille_ui_configuree() {
        let context = egui::Context::default();
        context.set_theme(egui::Theme::Light);
        let mut style = (*context.style_of(egui::Theme::Light)).clone();
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(18.0));
        context.set_style_of(egui::Theme::Light, style);
        let mut state = GuideState::default();
        let mut output =
            frame_in_language(&mut state, &context, GuideLanguage::Italian, Vec::new());
        let body_size = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text)
                    if text
                        .galley
                        .text()
                        .starts_with("SaniKey-ng prepara una consultazione") =>
                {
                    text.galley
                        .job
                        .sections
                        .first()
                        .map(|section| section.format.font_id.size)
                }
                _ => None,
            })
            .expect("testo del primo capitolo renderizzato");
        output.textures_delta.clear();
        assert_eq!(body_size, 20.0);
    }

    #[test]
    fn headings_have_hierarchical_numbers_and_distinct_bold_sizes() {
        let context = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        crate::typography::register_bold_font(&mut fonts);
        context.set_fonts(fonts);
        let mut captured = Vec::new();
        let output = context.run_ui(egui::RawInput::default(), |ui| {
            let mut numbering = super::HeadingNumbering::new(10);
            for text in [
                "## File",
                "### `accounts.toml`",
                "#### Dettagli",
                "### `medications.toml`",
                "## Dipendenze",
            ] {
                super::render_markdown(ui, text, 20.0, 27.0, &mut numbering, &mut |heading| {
                    captured.push(heading.to_owned())
                });
            }
        });
        let headings = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::epaint::Shape::Text(text) => {
                    text.galley.job.sections.first().map(|section| {
                        (
                            text.galley.text().to_owned(),
                            section.format.font_id.clone(),
                        )
                    })
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        for (text, size) in [
            ("10.1 File", 26.0),
            ("10.1.1 accounts.toml", 24.0),
            ("10.1.1.1 Dettagli", 22.0),
            ("10.1.2 medications.toml", 24.0),
            ("10.2 Dipendenze", 26.0),
        ] {
            let font = &headings
                .iter()
                .find(|(actual, _)| actual == text)
                .unwrap_or_else(|| panic!("titolo assente: {text}"))
                .1;
            assert_eq!(font.size, size);
            assert_eq!(font.family, egui::FontFamily::Name("sanikey-bold".into()));
        }
        assert_eq!(
            captured,
            [
                "10.1 File",
                "10.1.1 accounts.toml",
                "10.1.1.1 Dettagli",
                "10.1.2 medications.toml",
                "10.2 Dipendenze"
            ]
        );
        output.drop_without_applying_deltas();
    }

    #[test]
    fn guide_numbers_headings_in_every_language_and_resets_per_chapter() {
        for language in [
            GuideLanguage::Italian,
            GuideLanguage::French,
            GuideLanguage::English,
            GuideLanguage::German,
            GuideLanguage::Spanish,
            GuideLanguage::Chinese,
            GuideLanguage::Arabic,
        ] {
            let context = egui::Context::default();
            let mut fonts = egui::FontDefinitions::default();
            crate::typography::register_bold_font(&mut fonts);
            context.set_fonts(fonts);
            for (chapter, prefix) in [(3, "4.1 "), (9, "10.1 "), (10, "11.1 ")] {
                let mut state = GuideState {
                    selected_chapter: chapter,
                };
                let output = frame_in_language(&mut state, &context, language, Vec::new());
                assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::epaint::Shape::Text(text) if text.galley.text().starts_with(prefix))), "lingua {language:?}, capitolo {chapter}");
                output.drop_without_applying_deltas();
            }
        }
    }

    #[test]
    fn markdown_uses_guide_size_for_prose_and_editor_size_for_code() {
        let context = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        crate::typography::register_bold_font(&mut fonts);
        context.set_fonts(fonts);
        let output = context.run_ui(egui::RawInput::default(), |ui| {
            let mut numbering = super::HeadingNumbering::new(10);
            super::render_markdown(
                ui,
                "Testo normale `accounts.toml`",
                20.0,
                27.0,
                &mut numbering,
                &mut |_| {},
            );
            super::render_markdown(
                ui,
                "### `accounts.toml`",
                20.0,
                27.0,
                &mut numbering,
                &mut |_| {},
            );
        });
        let sizes = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::epaint::Shape::Text(text) => text
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|section| (text.galley.text().to_owned(), section.format.font_id.size)),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(
            sizes
                .iter()
                .any(|(text, size)| text.contains("Testo normale") && *size == 20.0)
        );
        assert!(
            sizes
                .iter()
                .any(|(text, size)| text == "accounts.toml" && *size == 27.0)
        );
        assert!(
            sizes
                .iter()
                .any(|(text, size)| text == "10.1 accounts.toml" && *size == 24.0)
        );
        output.drop_without_applying_deltas();
    }

    #[test]
    fn markdown_chapters_use_ui_font_size_for_prose() {
        let context = egui::Context::default();
        context.set_theme(egui::Theme::Light);
        context.style_mut_of(egui::Theme::Light, |style| {
            style
                .text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(18.0));
            style
                .text_styles
                .insert(egui::TextStyle::Monospace, egui::FontId::monospace(27.0));
        });
        for (index, beginning) in [
            (3, "Gli strumenti necessari"),
            (9, "Contiene impostazioni globali"),
        ] {
            let mut state = GuideState {
                selected_chapter: index,
            };
            let output = frame(&mut state, &context, Vec::new());
            let size = output.shapes.iter().find_map(|shape| match &shape.shape {
                egui::epaint::Shape::Text(text) if text.galley.text().starts_with(beginning) => {
                    text.galley
                        .job
                        .sections
                        .first()
                        .map(|section| section.format.font_id.size)
                }
                _ => None,
            });
            assert_eq!(size, Some(20.0), "capitolo {index}");
            output.drop_without_applying_deltas();
        }
    }

    #[test]
    fn early_guide_chapters_do_not_show_inline_markdown_markers() {
        let context = egui::Context::default();
        for index in [1, 2] {
            let mut state = GuideState {
                selected_chapter: index,
            };
            let output = frame(&mut state, &context, Vec::new());
            assert!(
                !output.shapes.iter().any(|shape| matches!(
                    &shape.shape,
                    egui::epaint::Shape::Text(text) if text.galley.text().contains('`')
                )),
                "capitolo {index}"
            );
            output.drop_without_applying_deltas();
        }
    }

    #[test]
    fn indice_non_supera_il_110_percento_della_colonna_testo() {
        for available_width in [700.0, 850.0, 1280.0, 1920.0] {
            let widest_index_label = 260.0;
            let (index_width, text_width) = column_widths(available_width, 8.0, widest_index_label);
            assert!(index_width <= widest_index_label * 1.1);
            assert!(index_width + text_width <= available_width - 8.0);
            if available_width <= 700.0 {
                assert!(index_width <= (available_width - 8.0) * 0.45);
            }
        }
    }

    #[test]
    fn termini_del_glossario_hanno_un_nome_distinto_dalla_definizione() {
        for entry in CHAPTERS[7].body.split("\n\n").take(5) {
            let (term, definition) = entry
                .split_once(": ")
                .expect("voce glossario con termine in grassetto");
            assert!(!term.is_empty());
            assert!(!definition.is_empty());
        }
    }

    #[test]
    fn glossario_usa_una_vera_faccia_grassetta_in_entrambe_le_lingue() {
        for language in [GuideLanguage::Italian, GuideLanguage::French] {
            let context = egui::Context::default();
            let mut fonts = egui::FontDefinitions::default();
            crate::typography::register_bold_font(&mut fonts);
            context.set_fonts(fonts);
            let mut state = GuideState {
                selected_chapter: 7,
            };
            let output = frame_in_language(&mut state, &context, language, Vec::new());
            let (term, definition) = super::chapters(language)[7].body.split_once(": ").unwrap();
            let font_for = |expected: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::epaint::Shape::Text(text) if text.galley.text() == expected => text
                            .galley
                            .job
                            .sections
                            .first()
                            .map(|section| section.format.font_id.family.clone()),
                        _ => None,
                    })
            };
            assert_eq!(
                font_for(&format!("{term}:")),
                Some(egui::FontFamily::Name("sanikey-bold".into()))
            );
            let first_definition = definition.split("\n\n").next().unwrap();
            assert_eq!(
                font_for(first_definition),
                Some(egui::FontFamily::Proportional)
            );
            output.drop_without_applying_deltas();
        }
    }

    #[test]
    fn selezionare_un_voce_mostra_il_capitolo_corrispondente() {
        let context = egui::Context::default();
        let mut state = GuideState::default();
        let title = CHAPTERS[5].title;
        let output = frame(&mut state, &context, Vec::new());
        let position = egui::pos2(100.0, text_y(&output, title));
        output.drop_without_applying_deltas();

        for events in [
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ] {
            frame(&mut state, &context, vec![events]).drop_without_applying_deltas();
        }

        assert_eq!(state.selected_chapter, 5);
        let output = frame(&mut state, &context, Vec::new());
        assert!(output.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::epaint::Shape::Text(galley) if galley.galley.text() == title
        )));
        output.drop_without_applying_deltas();
    }
}
