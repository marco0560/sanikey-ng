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
}

const CHAPTERS: &[Chapter] = &[
    Chapter {
        title: "1. A cosa serve SaniKey",
        body: r#"SaniKey prepara una consultazione locale dei documenti e delle informazioni configurate per ciascuna persona. Il generatore lavora sui file sorgente e sui metadati curati, produce un archivio consultabile e una pagina web statica. La consultazione è progettata per funzionare senza rete e senza installare SaniKey sul computer che apre la chiavetta.

La build e la distribuzione sono attività diverse. La build prepara gli artefatti nel percorso locale configurato per la persona. Nel pannello «Export USB Linux» puoi assemblare e validare un'immagine multi-persona dopo aver completato le build delle persone abilitate. Poi scegli una directory esistente sul volume Linux, controlli le informazioni lette del filesystem e dello spazio, confermi esplicitamente la destinazione e avvii copia e verifica. Il riepilogo finale distingue file copiati, riutilizzati, rimossi e byte scritti.

SaniKey non sostituisce la valutazione clinica né trasforma le copie in originali autorevoli. I documenti sorgente e i metadati curati restano la base; estrazioni, anteprime e report sono derivati. Le anteprime DICOM non sono diagnostiche e gli originali DICOM restano disponibili. Il flusso USB integrato è disponibile solo su Linux; il supporto fisico e gli altri sistemi operativi richiedono qualifica separata."#,
    },
    Chapter {
        title: "2. Persone e isolamento dei dati",
        body: r#"Il profilo contiene una o più persone. Ogni persona ha un identificatore stabile, un nome visualizzato e percorsi separati per documenti sorgente, metadati e build locale. Le persone abilitate vengono validate prima che inizi l'elaborazione: un errore nel preflight impedisce di avviare la fase successiva.

Dopo il preflight puoi consultare il riepilogo e rivedere i documenti duplicati. Le esclusioni scelte valgono solo per la sessione corrente e non modificano i file originali.

Il modello separa gli archivi per persona. Documenti, cache di estrazione, database, report e pagine generate di una persona devono rimanere nel suo perimetro. Quando si organizzano i dati, non usare una cartella sorgente condivisa per contenuti che non appartengono a quella persona.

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

Se una build segnala un conflitto fra un punto curato e uno importato, apri «Osservazioni» e premi «Rileva conflitti osservazioni». Puoi selezionare esplicitamente «Escludi il punto» per la persona interessata e ripetere il preflight prima della build. La scelta vale solo per la sessione: il punto scelto è escluso dalle serie di osservazioni generate, mentre la misura può restare in punti derivati, documenti originali e report di estrazione. I file curati e importati restano invariati. Se i dati o il contesto cambiano, riesamina i conflitti e ripeti la scelta.

La correzione della conversione temporale XLS e XLSX agisce sulle nuove importazioni: per sostituire un output generato prima della correzione occorre importare di nuovo le osservazioni. La GUI richiede un preflight riuscito per importare e azzera le scelte di esclusione. Una nuova importazione può sovrascrivere gli output generati e non garantisce da sola la risoluzione di ogni conflitto."#,
    },
    Chapter {
        title: "4. Sorgenti e preparazione",
        body: r#"La scansione visita la directory sorgente in sola lettura, applica i filtri di inclusione ed esclusione configurati e registra i documenti riconosciuti. I duplicati sono conservati per la diagnosi e poi deduplicati nella vista usata per l'elaborazione. Archivi supportati possono essere messi in staging; i file estratti sono derivati, non sostituiscono il contenitore originale.

Dopo il preflight, nella scheda «AIFA» premi «Rivedi riferimenti AIFA» per caricare i farmaci delle persone selezionate. Cerca per nome e principio attivo o con testo libero, seleziona un candidato esatto o da rivedere e confermalo: SaniKey verifica FI e RCP prima di salvare il riferimento. Se la verifica fallisce, il riferimento non viene salvato e l'errore appare vicino al farmaco e nel messaggio generale. Puoi anche indicare esplicitamente lo stato non AIFA.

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

La copia Linux aggiorna la directory `SaniKey` dentro il volume scelto. Il volume deve essere montato e la directory di destinazione selezionata deve esistere. Prima di copiare, il codice legge mount, filesystem, UUID e spazio disponibile, quindi applica gli UUID configurati, il requisito exFAT e il margine minimo di spazio. La sincronizzazione rifiuta alberi sovrapposti e link simbolici, verifica i file scritti e rimuove i file obsoleti solo dentro `SaniKey`; gli altri contenuti del volume restano intatti. L'interfaccia richiede conferma esplicita e mostra il risultato della verifica.

L'immagine contiene documenti e informazioni sanitarie. Il manifest include ID e nome visualizzato delle persone, UUID configurati e checksum; `usb-info.js` include l'UUID della persona e dettagli della generazione. Proteggi il supporto e l'immagine temporanea come dati privati, verifica la destinazione prima di autorizzare la copia e non condividere questi file nei log o nelle segnalazioni pubbliche.

L'applicazione e la build USB sono specifiche Linux in questa GUI. Restano da qualificare volumi USB fisici e le piattaforme Windows e macOS; i test con directory temporanee non costituiscono prova su supporti reali. La consultazione statica non richiede un servizio locale sul computer che apre l'indice."#,
    },
    Chapter {
        title: "7. Avvisi, errori e ripresa",
        body: r#"La build può terminare con avvisi non bloccanti, per esempio quando un convertitore esterno non è disponibile o non riesce a produrre un derivato valido. Leggere `reports/build_report.json` e il riepilogo mostrato dall'applicazione; il numero degli avvisi non basta per stabilire se il contenuto atteso è completo.

Se una persona fallisce durante `build_all`, gli output delle persone già completate vengono conservati per una ripresa incrementale. Non cancellare manualmente gli output per “ripartire da zero” senza sapere quali file sono generati e quali sono autorevoli. La cache può essere invalidata o esclusa secondo la modalità di build; le sorgenti restano separate.

Per un errore, annotare la persona selezionata, la fase, il codice e il messaggio diagnostico senza copiare contenuti clinici in ticket o log condivisi. Il logging diagnostico e la traccia possono contenere dati privati e richiedono attivazione consapevole; sono disattivati all'avvio. Usare soltanto fixture sintetiche nelle segnalazioni pubbliche."#,
    },
    Chapter {
        title: "8. Glossario e limiti",
        body: r#"Build: elaborazione locale di una persona che produce database, export, frontend e report.

Metadati curati: informazioni fornite o corrette dall'operatore, autorevoli rispetto ai valori derivati.

Derivato: file prodotto da estrazione, conversione, anteprima o generazione. Può essere ricreato e non sostituisce l'originale.

Manifest: riepilogo strutturato della build. Non è un certificato di distribuzione.

Frontend offline: pagine statiche e risorse locali che non richiedono un servizio SaniKey; l'output previsto è apribile da file://.

USB: il prodotto finale deve essere copiato e verificato sul volume atteso. Il flusso end-to-end di assemblaggio e uso di supporti fisici non è ancora qualificato in questa versione.

Questa guida descrive le funzioni implementate e i limiti di qualifica noti. Non certifica la disponibilità di tutti i convertitori, né la qualifica di Windows, macOS o supporti USB reali."#,
    },
    Chapter {
        title: "9. Aiuto, preferenze e registrazione",
        body: r#"Apri «Aiuto» dalla navigazione laterale. «Apri la guida completa» mostra questo manuale in una finestra indipendente con indice navigabile. «Configurazione» apre le preferenze personali, indipendenti dai profili: lingua, carattere, dimensioni dell'interfaccia e dell'editor, colori del testo e degli sfondi. Colori e caratteri sono visibili in anteprima; premi «Salva impostazioni GUI» per conservarli e applicare la lingua. Il controllo segnala un contrasto basso.

La preferenza «Editor iniziale» offre modalità guidata, TOML avanzato ed esterno. Selezionando l'editor esterno puoi indicare il programma da avviare. Dalla scheda Configurazione premi «Apri editor esterno»: SaniKey prepara un file temporaneo privato e lo passa al programma. L'editor può rimanere aperto. Salva lì le modifiche, poi premi «Importa modifiche dall'editor» per caricarle esplicitamente nella bozza SaniKey. Questo passaggio non applica la bozza al profilo. Rivedi e valida il testo importato prima di premere «Applica». «Chiudi sessione editor» rimuove il file temporaneo e non termina il programma esterno.

Per la registrazione apri la finestra «Registrazione» dal pannello Aiuto. Scegli «Eventi», «Diagnostica» o «Traccia completa», poi «Attiva / applica livello». Diagnostica e Traccia possono registrare dati sanitari, percorsi e altro testo privato mostrato nella GUI: spunta prima la conferma esplicita per questa sessione. Eventi non registra il testo privato della GUI. Per terminare la registrazione premi «Disattiva»; l'operazione non può essere cambiata mentre un'attività è in corso.

La registrazione è disattivata all'avvio, limitata alla sessione e non ricostruisce le azioni precedenti. Traccia e diagnostica sono soggette a copertura progressiva e possono omettere informazioni. Tratta i file di log come dati privati e condividili solo dopo aver verificato il contenuto."#,
    },
];

const CHAPTERS_FR: &[Chapter] = &[
    Chapter {
        title: "1. À quoi sert SaniKey",
        body: r#"SaniKey prépare la consultation locale des documents et des informations configurés pour chaque personne. Le générateur traite les fichiers sources et les métadonnées gérées, puis produit une archive consultable et une page web statique. La consultation est conçue pour fonctionner sans réseau et sans installer SaniKey sur l'ordinateur qui ouvre la clé USB.

La génération et la distribution sont deux opérations distinctes. La génération prépare les artefacts dans le chemin local configuré pour la personne. Dans le panneau « Export USB Linux », vous pouvez assembler et valider une image contenant plusieurs personnes après avoir terminé les générations des personnes activées. Choisissez ensuite un répertoire existant sur le volume Linux, vérifiez les informations lues sur le système de fichiers et l'espace disponible, confirmez explicitement la destination, puis lancez la copie et sa vérification. Le récapitulatif final distingue les fichiers copiés, réutilisés et supprimés, ainsi que les octets écrits.

SaniKey ne remplace pas l'évaluation clinique et ne transforme pas les copies en originaux faisant autorité. Les documents sources et les métadonnées gérées restent la référence ; les extractions, aperçus et rapports sont des éléments dérivés. Les aperçus DICOM ne sont pas diagnostiques et les originaux DICOM restent disponibles. Le flux USB intégré est disponible uniquement sous Linux ; les supports physiques et les autres systèmes d'exploitation nécessitent une qualification distincte."#,
    },
    Chapter {
        title: "2. Personnes et isolation des données",
        body: r#"Le profil contient une ou plusieurs personnes. Chaque personne possède un identifiant stable, un nom affiché et des chemins distincts pour les documents sources, les métadonnées et la génération locale. Les personnes activées sont validées avant le début du traitement : une erreur lors du contrôle préalable empêche de lancer l'étape suivante.

Après le contrôle préalable, consultez le résumé et examinez les documents en double. Les exclusions choisies ne valent que pour la session en cours et ne modifient pas les fichiers d'origine.

Le modèle sépare les archives par personne. Les documents, caches d'extraction, bases de données, rapports et pages générées d'une personne doivent rester dans son propre périmètre. Lors de l'organisation des données, n'utilisez pas un dossier source partagé pour des contenus qui n'appartiennent pas à cette personne.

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

Si une génération signale un conflit entre un point géré et un point importé, ouvrez « Observations » et cliquez sur « Détecter les conflits d’observations ». Vous pouvez sélectionner explicitement « Exclure le point » pour la personne concernée, puis relancer le contrôle préalable avant la génération. Le choix ne vaut que pour la session : le point choisi est exclu des séries d’observations générées, mais la mesure peut rester dans des points dérivés, les documents originaux et les rapports d’extraction. Les fichiers gérés et importés restent inchangés. Si les données ou le contexte changent, réexaminez les conflits et renouvelez votre choix.

La correction de conversion des cellules temporelles XLS et XLSX s'applique aux nouvelles importations : pour remplacer une sortie générée avant la correction, il faut importer à nouveau les observations. Dans l'interface, l'importation exige un contrôle préalable réussi et efface les choix d'exclusion. Une nouvelle importation peut écraser les sorties générées et ne garantit pas à elle seule la résolution de tous les conflits."#,
    },
    Chapter {
        title: "4. Sources et préparation",
        body: r#"L'analyse parcourt le répertoire source en lecture seule, applique les filtres d'inclusion et d'exclusion configurés, puis répertorie les documents reconnus. Les doublons sont conservés pour le diagnostic, puis dédupliqués dans la vue utilisée pour le traitement. Les archives prises en charge peuvent être préparées dans un espace temporaire ; les fichiers extraits sont dérivés et ne remplacent pas le conteneur d'origine.

Après le contrôle préalable, ouvrez l'onglet « AIFA » et cliquez sur « Examiner les références AIFA » pour charger les médicaments des personnes sélectionnées. Recherchez par nom et principe actif ou par texte libre, sélectionnez un candidat exact ou à examiner, puis confirmez : SaniKey vérifie la notice et le RCP avant d'enregistrer la référence. Si la vérification échoue, la référence n'est pas enregistrée et l'erreur apparaît près du médicament et dans le message général. Vous pouvez aussi indiquer explicitement le statut non AIFA.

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

La copie Linux met à jour le répertoire `SaniKey` sur le volume choisi. Le volume doit être monté et le répertoire de destination sélectionné doit déjà exister. Avant la copie, le programme lit le point de montage, le système de fichiers, l'UUID et l'espace disponible, puis vérifie les UUID configurés, l'exigence exFAT et la marge minimale d'espace. La synchronisation refuse les arborescences qui se chevauchent et les liens symboliques, vérifie les fichiers écrits et supprime les fichiers obsolètes uniquement dans `SaniKey` ; les autres contenus du volume restent intacts. L'interface exige une confirmation explicite et affiche le résultat de la vérification.

L'image contient des documents et des informations de santé. Le manifeste comprend les ID et les noms affichés des personnes, les UUID configurés et les sommes de contrôle ; `usb-info.js` comprend l'UUID de la personne et des détails de génération. Protégez le support et l'image temporaire comme des données privées, vérifiez la destination avant d'autoriser la copie et ne partagez pas ces fichiers dans des journaux ou signalements publics.

Dans cette interface, l'application et la génération USB sont spécifiques à Linux. Les clés USB physiques et les plateformes Windows et macOS restent à qualifier ; les tests avec des répertoires temporaires ne constituent pas une preuve sur des supports réels. La consultation statique ne nécessite pas de service local sur l'ordinateur qui ouvre l'index."#,
    },
    Chapter {
        title: "7. Avertissements, erreurs et reprise",
        body: r#"La génération peut se terminer avec des avertissements non bloquants, par exemple lorsqu'un convertisseur externe est indisponible ou ne parvient pas à produire un élément dérivé valide. Consultez `reports/build_report.json` et le récapitulatif affiché par l'application ; le nombre d'avertissements ne suffit pas à déterminer si le contenu attendu est complet.

Si le traitement d'une personne échoue pendant `build_all`, les sorties des personnes déjà terminées sont conservées pour permettre une reprise incrémentale. Ne supprimez pas manuellement les sorties pour « repartir de zéro » sans savoir quels fichiers sont générés et lesquels font autorité. Le cache peut être invalidé ou exclu selon le mode de génération ; les sources restent séparées.

En cas d'erreur, notez la personne sélectionnée, l'étape, le code et le message de diagnostic, sans copier de contenu clinique dans des tickets ou journaux partagés. Les journaux de diagnostic et la trace peuvent contenir des données privées et nécessitent une activation explicite ; ils sont désactivés au démarrage. N'utilisez que des données de test synthétiques dans les signalements publics."#,
    },
    Chapter {
        title: "8. Glossaire et limites",
        body: r#"Génération : traitement local d'une personne qui produit une base de données, des exports, une interface web et des rapports.

Métadonnées gérées : informations fournies ou corrigées par l'opérateur, qui font autorité par rapport aux valeurs dérivées.

Élément dérivé : fichier produit par extraction, conversion, aperçu ou génération. Il peut être recréé et ne remplace pas l'original.

Manifeste : récapitulatif structuré de la génération. Ce n'est pas un certificat de distribution.

Interface hors ligne : pages statiques et ressources locales qui ne nécessitent pas de service SaniKey ; la sortie prévue peut être ouverte avec `file://`.

USB : le produit final doit être copié sur le volume prévu et vérifié. Dans cette version, le flux complet d'assemblage et d'utilisation de supports physiques n'est pas encore qualifié.

Ce guide décrit les fonctions implémentées et les limites de qualification connues. Il ne certifie ni la disponibilité de tous les convertisseurs, ni la qualification de Windows, macOS ou de supports USB réels."#,
    },
    Chapter {
        title: "9. Aide, préférences et journalisation",
        body: r#"Ouvrez « Aide » dans la navigation latérale. « Ouvrir le guide complet » affiche ce manuel dans une fenêtre indépendante avec un sommaire navigable. « Configuration » ouvre les préférences personnelles, indépendantes des profils : langue, police, tailles de l'interface et de l'éditeur, couleurs du texte et des arrière-plans. Les couleurs et les polices sont affichées en aperçu ; cliquez sur « Enregistrer les paramètres de l'interface » pour les conserver et appliquer la langue. Le contrôle signale un contraste faible.

La préférence « Éditeur au démarrage » propose les modes guidé, TOML avancé et externe. Si vous choisissez un éditeur externe, vous pouvez indiquer le programme à lancer. Dans l'onglet Configuration, cliquez sur « Ouvrir l'éditeur externe » : SaniKey crée un fichier temporaire privé et le transmet au programme. L'éditeur peut rester ouvert. Enregistrez-y les modifications, puis cliquez sur « Importer les modifications de l'éditeur » pour les charger explicitement dans le brouillon SaniKey. Cette étape n'applique pas le brouillon au profil. Vérifiez et validez le texte importé avant de cliquer sur « Appliquer ». « Fermer la session de l'éditeur » supprime le fichier temporaire sans fermer le programme externe.

Pour la journalisation, ouvrez le panneau « Journalisation » en haut de l'écran Aide. Choisissez « Événements », « Diagnostic » ou « Trace complète », puis « Activer / appliquer le niveau ». Le diagnostic et la trace peuvent enregistrer des données de santé, des chemins et d'autres textes privés affichés dans l'interface : cochez d'abord la confirmation explicite pour cette session. Le niveau Événements n'enregistre pas le texte privé de l'interface. Pour arrêter la journalisation, cliquez sur « Désactiver » ; le niveau ne peut pas être modifié pendant une opération en cours.

La journalisation est désactivée au démarrage, limitée à la session et ne reconstitue pas les actions antérieures. La couverture du diagnostic et de la trace progresse et certaines informations peuvent manquer. Traitez les fichiers journaux comme des données privées et vérifiez leur contenu avant de les partager."#,
    },
];

fn chapters(language: GuideLanguage) -> &'static [Chapter] {
    match language {
        GuideLanguage::Italian => CHAPTERS,
        GuideLanguage::French => CHAPTERS_FR,
    }
}

fn column_widths(available_width: f32, gap: f32, widest_index_label: f32) -> (f32, f32) {
    let columns_width = (available_width - gap).max(0.0);
    let index_width = (widest_index_label * 1.1).min(columns_width * 0.45);
    (index_width, columns_width - index_width)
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
                    GuideLanguage::Italian => "Guida SaniKey",
                    GuideLanguage::French => "Guide SaniKey",
                },
                Classification::Public,
            )
            .capture(session, log_failure, DisplayControl::new("guide_heading")),
        );
        ui.label(
            PresentedText::new(
                match language {
                    GuideLanguage::Italian => {
                        "Manuale operativo integrato · disponibile senza connessione"
                    }
                    GuideLanguage::French => "Guide opérationnel intégré · disponible hors ligne",
                },
                Classification::Public,
            )
            .capture(session, log_failure, DisplayControl::new("guide_subtitle")),
        );
        ui.separator();
        let available_width = ui.available_width();
        let column_gap = ui.spacing().item_spacing.x;
        let button_font = ui.style().text_styles[&egui::TextStyle::Button].clone();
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
                                            DisplayControl::new("guide_index"),
                                        );
                                if ui
                                    .selectable_label(self.selected_chapter == index, label)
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
                            let chapter = &chapters[self.selected_chapter.min(chapters.len() - 1)];
                            ui.heading(
                                PresentedText::new(chapter.title, Classification::Public).capture(
                                    session,
                                    log_failure,
                                    DisplayControl::new("guide_chapter_heading"),
                                ),
                            );
                            ui.add_space(8.0);
                            for paragraph in chapter.body.split("\n\n") {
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
                                                        DisplayControl::new("guide_example"),
                                                    ),
                                            )
                                            .monospace()
                                            .size(code_font_size),
                                        )
                                        .wrap(),
                                    );
                                } else if self.selected_chapter == 7 {
                                    let presented =
                                        PresentedText::new(paragraph, Classification::Public)
                                            .capture(
                                                session,
                                                log_failure,
                                                DisplayControl::new("guide_text"),
                                            );
                                    if let Some((term, definition)) = presented.split_once(": ") {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(crate::typography::bold(format!("{term}:")));
                                            ui.label(definition);
                                        });
                                    } else {
                                        ui.label(presented);
                                    }
                                } else {
                                    ui.label(
                                        PresentedText::new(paragraph, Classification::Public)
                                            .capture(
                                                session,
                                                log_failure,
                                                DisplayControl::new("guide_text"),
                                            ),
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
        assert!(visible.iter().any(|text| text == "Guide SaniKey"));
        assert!(visible.iter().any(|text| text == "Sommaire"));
        assert!(
            visible
                .iter()
                .any(|text| text.contains("À quoi sert SaniKey"))
        );
        assert!(visible.iter().any(|text| text.contains("générateur")));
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
