//! Guida operativa integrata, consultabile senza rete.
//!
//! Il chiamante mantiene `GuideState` tra i frame e invoca [`GuideState::ui`]
//! nel pannello centrale quando l'utente apre la guida.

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

I metadati curati prevalgono sui valori derivati dall'estrazione. Una correzione manuale non va sostituita automaticamente con un risultato estratto. Nel desktop, le modifiche possono essere salvate come bozza privata anche quando il testo è incompleto; soltanto un'applicazione valida aggiorna il file attivo. I file di stato e gli output importati sono generati e una successiva importazione può sovrascriverli."#,
    },
    Chapter {
        title: "4. Sorgenti e preparazione",
        body: r#"La scansione visita la directory sorgente in sola lettura, applica i filtri di inclusione ed esclusione configurati e registra i documenti riconosciuti. I duplicati sono conservati per la diagnosi e poi deduplicati nella vista usata per l'elaborazione. Archivi supportati possono essere messi in staging; i file estratti sono derivati, non sostituiscono il contenitore originale.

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
        body: r#"Apri «Aiuto» dalla navigazione laterale. Nel pannello, «Apri la guida completa» mostra questo manuale in una finestra con indice navigabile. La stessa schermata contiene le preferenze personali della GUI, indipendenti dai profili: colore di sfondo, colore del testo, colore principale, dimensione del carattere dell'interfaccia e dell'editor. Le modifiche diventano attive e persistenti quando premi «Salva impostazioni GUI»; il controllo segnala un contrasto basso tra testo e sfondo.

La preferenza «Editor iniziale» offre modalità guidata, TOML avanzato ed esterno. Selezionando l'editor esterno puoi indicare il programma da avviare. Dalla scheda Configurazione premi «Apri editor esterno»: SaniKey prepara un file temporaneo privato e lo passa al programma. L'editor può rimanere aperto. Salva lì le modifiche, poi premi «Importa modifiche dall'editor» per caricarle esplicitamente nella bozza SaniKey. Questo passaggio non applica la bozza al profilo. Rivedi e valida il testo importato prima di premere «Applica». «Chiudi sessione editor» rimuove il file temporaneo e non termina il programma esterno.

Per la registrazione apri il riquadro «Registrazione» in fondo al pannello Aiuto. Scegli «Eventi», «Diagnostica» o «Traccia completa», poi «Attiva / applica livello». Diagnostica e Traccia possono registrare dati sanitari, percorsi e altro testo privato mostrato nella GUI: spunta prima la conferma esplicita per questa sessione. Eventi non registra il testo privato della GUI. Per terminare la registrazione premi «Disattiva»; l'operazione non può essere cambiata mentre un'attività è in corso.

La registrazione è disattivata all'avvio, limitata alla sessione e non ricostruisce le azioni precedenti. Traccia e diagnostica sono soggette a copertura progressiva e possono omettere informazioni. Tratta i file di log come dati privati e condividili solo dopo aver verificato il contenuto."#,
    },
];

/// Stato UI della guida integrata.
#[derive(Clone, Debug, Default)]
pub struct GuideState {
    selected_chapter: usize,
}

impl GuideState {
    /// Disegna indice navigabile e contenuto del capitolo selezionato.
    pub fn ui(&mut self, ui: &mut egui::Ui, session: Option<&Session>, log_failure: &mut bool) {
        let trace = trace_current(Component::Desktop, "desktop::guide::GuideState::ui", || {
            vec![
                TraceField::new("selected_chapter", TraceValue::data(self.selected_chapter)),
                TraceField::new("session_active", TraceValue::data(session.is_some())),
            ]
        });
        ui.heading(
            PresentedText::new("Guida SaniKey", Classification::Public).capture(
                session,
                log_failure,
                DisplayControl::new("guide_heading"),
            ),
        );
        ui.label(
            PresentedText::new(
                "Manuale operativo integrato · disponibile senza connessione",
                Classification::Public,
            )
            .capture(session, log_failure, DisplayControl::new("guide_subtitle")),
        );
        ui.separator();
        ui.columns(2, |columns| {
            columns[0].set_min_width(210.0);
            egui::ScrollArea::vertical()
                .id_salt("sanikey-guide-index")
                .show(&mut columns[0], |ui| {
                    ui.strong(
                        PresentedText::new("Indice", Classification::Public).capture(
                            session,
                            log_failure,
                            DisplayControl::new("guide_index_heading"),
                        ),
                    );
                    for (index, chapter) in CHAPTERS.iter().enumerate() {
                        let label = PresentedText::new(chapter.title, Classification::Public)
                            .capture(session, log_failure, DisplayControl::new("guide_index"));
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
            egui::ScrollArea::vertical()
                .id_salt("sanikey-guide-content")
                .show(&mut columns[1], |ui| {
                    let chapter = &CHAPTERS[self.selected_chapter.min(CHAPTERS.len() - 1)];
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
                                        PresentedText::new(&code, Classification::Public).capture(
                                            session,
                                            log_failure,
                                            DisplayControl::new("guide_example"),
                                        ),
                                    )
                                    .monospace()
                                    .size(13.0),
                                )
                                .wrap(),
                            );
                        } else {
                            ui.label(
                                PresentedText::new(paragraph, Classification::Public).capture(
                                    session,
                                    log_failure,
                                    DisplayControl::new("guide_text"),
                                ),
                            );
                        }
                        ui.add_space(8.0);
                    }
                });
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
    use super::{CHAPTERS, GuideState};
    use crate::presentation::{Classification, PresentedText};
    use eframe::egui;

    const SCREEN: egui::Vec2 = egui::vec2(1280.0, 1000.0);

    fn frame(
        state: &mut GuideState,
        context: &egui::Context,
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
                state.ui(ui, None, &mut log_failure);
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
