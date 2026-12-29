//! Explizite deutsche Übersetzungen für statische GUI-Texte.

#[must_use]
pub(crate) fn lookup(italian: &str) -> Option<&'static str> {
    Some(match italian {
        "Salva e riprendi conserverà lo stato verificabile nella directory locale privata di SaniKey-ng." => {
            "Speichern und Fortsetzen bewahrt den überprüfbaren Status im privaten lokalen Verzeichnis von SaniKey-ng."
        }
        "Sfondo schermate" => "Bildschirmhintergrund",
        "Sfondo campi" => "Feldhintergrund",
        "Colore principale" => "Akzentfarbe",
        "Cartella log" => "Protokollordner",
        "Aprire un profilo account per iniziare" => "Öffnen Sie ein Kontoprofil, um zu beginnen",
        "Registrazione log per questa sessione" => "Protokollierung für diese Sitzung",
        "Stato: attiva" => "Status: aktiv",
        "Stato: non attiva" => "Status: inaktiv",
        "Confermo l'avvio di una nuova registrazione e la creazione di un nuovo file." => {
            "Ich bestätige den Start einer neuen Protokollierung und die Erstellung einer neuen Datei."
        }
        "Avvia una nuova registrazione" => "Neue Protokollierung starten",
        "Confermo di voler registrare contenuti privati per questa sessione." => {
            "Ich bestätige, private Inhalte für diese Sitzung aufzuzeichnen."
        }
        "Registra eventi operativi senza testo privato della GUI." => {
            "Zeichnet Betriebsereignisse ohne private GUI-Texte auf."
        }
        "Può registrare dati sanitari, percorsi e altro testo privato mostrato nella GUI." => {
            "Kann Gesundheitsdaten, Pfade und weitere private GUI-Texte aufzeichnen."
        }
        "Può includere dati privati. La copertura delle funzioni è progressiva e il log può avere omissioni." => {
            "Kann private Daten enthalten. Die Funktionsabdeckung wird schrittweise erweitert; im Protokoll können Einträge fehlen."
        }
        "Su sistemi non Unix l'accesso ai log dipende dalle ACL ereditate, non verificate dalla GUI." => {
            "Auf Nicht-Unix-Systemen hängt der Protokollzugriff von geerbten ACLs ab, die von der GUI nicht geprüft werden."
        }
        "Su Windows la ripresa della seduta è disabilitata perché le ACL della directory di stato non sono verificate da SaniKey." => {
            "Unter Windows ist das Fortsetzen der Sitzung deaktiviert, da SaniKey die ACLs des Statusverzeichnisses nicht überprüft."
        }
        "Durante la copia, nessun altro processo deve modificare il volume." => {
            "Während des Kopiervorgangs darf kein anderer Prozess das Volume verändern."
        }
        "Durante la build, non modificare il profilo, i documenti o i file di configurazione e sfondo; le modifiche rilevate fanno scartare il risultato." => {
            "Ändern Sie während des Builds weder das Profil noch Dokumente, Konfigurationsdateien oder das Hintergrundbild; erkannte Änderungen führen dazu, dass das Ergebnis verworfen wird."
        }
        "Ricarica il profilo prima di avviare la build." => {
            "Laden Sie das Profil neu, bevor Sie den Build starten."
        }
        "Elaborazione" => "Verarbeitung",
        "Chiavetta" => "USB-Stick",
        "Preflight" => "Vorabprüfung",
        "Aiuto" => "Hilfe",
        "Guida" => "Anleitung",
        "Preflight obbligatorio" => "Erforderliche Vorabprüfung",
        "Completa questo controllo prima di avviare AIFA o Build." => {
            "Schließen Sie diese Prüfung ab, bevor Sie AIFA oder den Build starten."
        }
        "Salva seduta e chiudi" => "Sitzung speichern und schließen",
        "Con rsync-preferred si usa rsync se disponibile e la verifica riesce; altrimenti si usa il metodo portabile." => {
            "Bei rsync-preferred wird rsync verwendet, wenn es verfügbar ist und die Prüfung erfolgreich ist; andernfalls wird die portable Methode verwendet."
        }
        "Riferimenti farmaceutici AIFA" => "AIFA-Arzneimittelreferenzen",
        "FI locale" => "Lokale Gebrauchsinformation",
        "RCP locale" => "Lokale Fachinformation",
        "disponibile" => "verfügbar",
        "assente" => "fehlt",
        "Data download" => "Download-Datum",
        "non registrata" => "nicht erfasst",
        "nessun documento locale" => "kein lokales Dokument",
        "Conflitti rilevati: {conflicts}" => "Erkannte Konflikte: {conflicts}",
        "Importa/aggiorna osservazioni e rileva conflitti" => {
            "Beobachtungen importieren/aktualisieren und Konflikte erkennen"
        }
        "Importazione delle osservazioni e rilevamento dei conflitti…" => {
            "Beobachtungen werden importiert und Konflikte erkannt…"
        }
        "Strategia di copia USB" => "USB-Kopierstrategie",
        "Salva" => "Speichern",
        "Annulla" => "Abbrechen",
        "Chiudi" => "Schließen",
        "Configurazione" => "Konfiguration",
        "Guida all'uso" => "Benutzerhandbuch",
        "Informazioni" => "Info",
        "Cerca" => "Suchen",
        "Copia" => "Kopieren",
        "Conferma" => "Bestätigen",
        "Persona" => "Person",
        "Persone" => "Personen",
        "Farmaci" => "Arzneimittel",
        "Osservazioni" => "Beobachtungen",
        "Documenti" => "Dokumente",
        "Nessun documento disponibile." => "Keine Dokumente verfügbar.",
        "Nessuna misurazione disponibile." => "Keine Messwerte verfügbar.",
        "Errore" => "Fehler",
        "Attenzione" => "Achtung",
        "Predefinito" => "Standard",
        "Abilitato" => "Aktiviert",
        "Disabilitato" => "Deaktiviert",
        "non indicato" => "nicht angegeben",
        "non indicata" => "nicht angegeben",
        "Annullamento richiesto; attendo il punto sicuro." => {
            "Abbruch angefordert; warte auf einen sicheren Punkt."
        }
        "Apri un profilo prima di salvare la seduta." => {
            "Öffne ein Profil, bevor du die Sitzung speicherst."
        }
        "Attendi la conclusione dell’operazione attiva prima di salvare la seduta." => {
            "Warte, bis der laufende Vorgang abgeschlossen ist, bevor du die Sitzung speicherst."
        }
        "Attendo la fine dell'operazione prima di iniziare una nuova sessione." => {
            "Warte auf das Ende des Vorgangs, bevor eine neue Sitzung beginnt."
        }
        "Chiusura forzata; l'operazione attiva potrebbe non aver completato i propri artefatti." => {
            "Erzwungenes Schließen; der laufende Vorgang hat seine Dateien möglicherweise nicht vollständig erstellt."
        }
        "Chiusura in attesa: annullamento richiesto al worker; attendo il completamento." => {
            "Schließen ausstehend: Abbruch beim Worker angefordert; warte auf den Abschluss."
        }
        "Applica mostra in anteprima colori, caratteri e lingua senza salvarli. Salva impostazioni GUI conserva le modifiche." => {
            "Anwenden zeigt die ausgewählten Farben, Schriftarten und Sprache als Vorschau, ohne zu speichern. GUI-Einstellungen speichern übernimmt die Änderungen."
        }
        "Conferma esplicitamente la destinazione prima della copia." => {
            "Bestätige das Ziel ausdrücklich vor dem Kopieren."
        }
        "Configurazione della GUI" => "GUI-Einstellungen",
        "Confronta i dati locali con quelli del candidato AIFA; verifica le differenze prima di confermare." => {
            "Vergleiche lokale Daten mit dem AIFA-Kandidaten und prüfe die Unterschiede vor der Bestätigung."
        }
        "Continua ad attendere" => "Weiter warten",
        "Controlla preflight e anomalie" => "Vorprüfung und Auffälligkeiten prüfen",
        "Controllo dei conflitti tra osservazioni…" => {
            "Konflikte zwischen Beobachtungen werden geprüft…"
        }
        "Controllo privacy, metadati, documenti e duplicati…" => {
            "Datenschutz, Metadaten, Dokumente und Duplikate werden geprüft…"
        }
        "Copia USB in corso; verifica finale in attesa…" => {
            "USB-Kopiervorgang läuft; abschließende Prüfung steht aus…"
        }
        "Copia annullata; il target può essere parziale e può essere riallineato ripetendo la copia." => {
            "Kopieren abgebrochen; das Ziel kann unvollständig sein und durch erneutes Kopieren abgeglichen werden."
        }
        "Copia completata e immagine USB validata sul volume." => {
            "Kopieren abgeschlossen und USB-Abbild auf dem Laufwerk geprüft."
        }
        "Dati locali del medicinale" => "Lokale Arzneimitteldaten",
        "Dimensione carattere editor" => "Schriftgröße im Editor",
        "Dimensione carattere interfaccia" => "Schriftgröße der Oberfläche",
        "Esci" => "Beenden",
        "Esci da SaniKey" => "SaniKey beenden",
        "Esterno" => "Extern",
        "Evento terminale inatteso." => "Unerwartetes abschließendes Ereignis.",
        "File temporaneo della sessione, visualizzato in sola lettura." => {
            "Temporäre Sitzungsdatei, schreibgeschützt angezeigt."
        }
        "I percorsi relativi digitati sono risolti rispetto alla base del profilo." => {
            "Eingegebene relative Pfade werden relativ zum Profilbasisordner aufgelöst."
        }
        "Includi questa persona" => "Diese Person einschließen",
        "Indica il programma per usare l'editor esterno." => {
            "Gib das Programm für den externen Editor an."
        }
        "Lingua dell'interfaccia" => "Oberflächensprache",
        "Nessuna persona selezionata: selezionane almeno una." => {
            "Keine Person ausgewählt: Wähle mindestens eine aus."
        }
        "Per avviare il preflight, carica prima un profilo nella scheda Profilo." => {
            "Lade zuerst im Profil-Reiter ein Profil, um die Vorprüfung zu starten."
        }
        "Persona per dizionari e regole" => "Person für Wörterbücher und Regeln",
        "Profilo non caricato." => "Kein Profil geladen.",
        "Programma editor esterno (senza argomenti)" => {
            "Programm des externen Editors (ohne Argumente)"
        }
        "Programmi installati" => "Installierte Programme",
        "Registrazione" => "Protokollierung",
        "Registrazione interrotta o incompleta; verifica il file di log." => {
            "Protokollierung unterbrochen oder unvollständig; prüfe die Protokolldatei."
        }
        "Risultato importazione osservazioni" => "Ergebnis des Beobachtungsimports",
        "Salva impostazioni GUI" => "GUI-Einstellungen speichern",
        "Salva le altre bozze prima di ricaricare il profilo." => {
            "Speichere die übrigen Entwürfe, bevor du das Profil neu lädst."
        }
        "Salva o scarta le bozze modificate nella scheda Configurazione prima di chiudere." => {
            "Speichere oder verwerfe die geänderten Entwürfe im Konfigurationsreiter vor dem Schließen."
        }
        "Salvataggio privato della seduta in corso…" => "Private Sitzung wird gespeichert…",
        "Scegli e conferma un volume Linux per poter copiare l'immagine." => {
            "Wähle und bestätige ein Linux-Laufwerk, um das Abbild zu kopieren."
        }
        "Scegli un file account nella scheda Profilo per iniziare a modificare la configurazione." => {
            "Wähle im Profil-Reiter eine Kontodatei, um die Konfiguration zu bearbeiten."
        }
        "Verifica del salvataggio della seduta in corso…" => "Gespeicherte Sitzung wird geprüft…",
        "Build in corso; l'annullamento viene applicato al termine della persona corrente." => {
            "Build läuft; der Abbruch erfolgt nach Abschluss der aktuellen Person."
        }
        "Confermo che il volume mostrato è quello corretto e autorizzo l'aggiornamento dei file SaniKey nella sua radice." => {
            "Ich bestätige, dass das angezeigte Laufwerk korrekt ist, und erlaube die Aktualisierung der SaniKey-Dateien in seinem Stammverzeichnis."
        }
        "I percorsi o la selezione della sessione sono cambiati. Salva o scarta le bozze prima di aggiornare il contesto." => {
            "Pfade oder Sitzungsauswahl wurden geändert. Speichere oder verwerfe Entwürfe, bevor du den Kontext aktualisierst."
        }
        "I punti selezionati saranno esclusi dalle serie di osservazioni della build. Le versioni originali restano immutate; la stessa misura può comparire in altri punti derivati, nei documenti originali e nei report di estrazione." => {
            "Die ausgewählten Punkte werden aus den Beobachtungsreihen der Build ausgeschlossen. Originale bleiben unverändert; derselbe Messwert kann an anderen abgeleiteten Punkten, in Originaldokumenten und Extraktionsberichten erscheinen."
        }
        "Il colore principale ha poco contrasto con lo sfondo: titoli e collegamenti potrebbero essere poco leggibili." => {
            "Die Hauptfarbe hat zu wenig Kontrast zum Hintergrund; Überschriften und Links könnten schwer lesbar sein."
        }
        "Il contrasto fra testo e sfondo dei campi è basso." => {
            "Der Kontrast zwischen Text und Feldhintergrund ist niedrig."
        }
        "Il contrasto fra testo e sfondo è basso: il testo potrebbe essere difficile da leggere." => {
            "Der Kontrast zwischen Text und Hintergrund ist niedrig; der Text könnte schwer lesbar sein."
        }
        "Il preflight è già disponibile qui sotto; modifica la selezione o ripetilo." => {
            "Die Vorprüfung ist bereits unten verfügbar; ändere die Auswahl oder wiederhole sie."
        }
        "Il profilo o il dizionario sono cambiati esternamente. Salva le bozze e ricarica il contesto prima di applicare altre modifiche." => {
            "Profil oder Wörterbuch wurden extern geändert. Speichere Entwürfe und lade den Kontext neu, bevor du weitere Änderungen anwendest."
        }
        "Il salvataggio della seduta non supera la verifica; risultati e selezioni non sono stati ripristinati." => {
            "Die gespeicherte Sitzung besteht die Prüfung nicht; Ergebnisse und Auswahl wurden nicht wiederhergestellt."
        }
        "L'importazione delle osservazioni è riuscita; la successiva build ha rilevato un errore distinto. Consulta i dettagli nella scheda Build." => {
            "Der Beobachtungsimport war erfolgreich; die anschließende Build hat einen separaten Fehler erkannt. Details findest du im Build-Reiter."
        }
        "La copia sostituisce i file SaniKey nella radice del volume e rimuove gli artefatti SaniKey obsoleti. Gli altri file del volume restano intatti." => {
            "Der Kopiervorgang ersetzt SaniKey-Dateien im Stammverzeichnis und entfernt veraltete SaniKey-Artefakte. Andere Dateien auf dem Laufwerk bleiben unverändert."
        }
        "La preparazione e la copia USB del desktop sono disponibili su Linux." => {
            "Vorbereitung und USB-Kopie der Desktop-Anwendung sind unter Linux verfügbar."
        }
        "La strategia di copia USB configurata non è valida." => {
            "Die konfigurierte USB-Kopierstrategie ist ungültig."
        }
        "Le ricerche online vengono eseguite fuori dalla finestra. Il riferimento si salva solo dopo conferma e verifica di FI e RCP." => {
            "Online-Suchen erfolgen außerhalb des Fensters. Die Referenz wird erst nach Bestätigung und Prüfung von Gebrauchsinformation und Fachinformation gespeichert."
        }
        "Le scelte di questa schermata non modificano il file del profilo." => {
            "Die Auswahl auf diesem Bildschirm ändert die Profildatei nicht."
        }
        "Le scelte e i risultati della sessione saranno azzerati. I file salvati non saranno cancellati; eventuali bozze non salvate andranno perse." => {
            "Auswahl und Ergebnisse der Sitzung werden zurückgesetzt. Gespeicherte Dateien bleiben erhalten; nicht gespeicherte Entwürfe gehen verloren."
        }
        "Lettura del filesystem e dello spazio libero del volume…" => {
            "Dateisystem und freier Speicherplatz des Laufwerks werden gelesen…"
        }
        "Operazione interrotta senza esito; controlla gli artefatti e ripeti la build incrementale." => {
            "Vorgang ohne Ergebnis unterbrochen; prüfe die Artefakte und wiederhole die inkrementelle Build."
        }
        "Per creare o modificare il file dei profili usa la scheda Configurazione." => {
            "Verwende den Konfigurationsreiter, um die Profildatei zu erstellen oder zu bearbeiten."
        }
        "Preparazione e validazione dell'immagine USB multi-persona…" => {
            "USB-Abbild für mehrere Personen wird vorbereitet und geprüft…"
        }
        "Punti esclusi dalle serie di osservazioni: {count}. La stessa misura può comparire in altri punti derivati, nei documenti originali e nei report di estrazione." => {
            "Aus Beobachtungsreihen ausgeschlossene Punkte: {count}. Derselbe Messwert kann an anderen abgeleiteten Punkten, in Originaldokumenten und Extraktionsberichten erscheinen."
        }
        "Ricerca manuale" => "Manuelle Suche",
        "Rifai preflight" => "Vorprüfung wiederholen",
        "Salva le bozze modificate nella scheda Configurazione prima di cambiare profilo." => {
            "Speichere geänderte Entwürfe im Konfigurationsreiter, bevor du das Profil wechselst."
        }
        "Salva o scarta le bozze nella scheda Configurazione prima di salvare la seduta; il testo non salvato non viene incluso." => {
            "Speichere oder verwerfe Entwürfe im Konfigurationsreiter vor dem Speichern der Sitzung; nicht gespeicherter Text wird nicht übernommen."
        }
        "Scarta le modifiche non salvate alle impostazioni GUI." => {
            "Nicht gespeicherte Änderungen an den GUI-Einstellungen verwerfen."
        }
        "Se FI o RCP non sono disponibili, riprova più tardi confermando nuovamente il candidato." => {
            "Falls Gebrauchs- oder Fachinformation nicht verfügbar sind, versuche es später erneut und bestätige den Kandidaten nochmals."
        }
        "Seduta salvata in modo privato; puoi riprenderla al prossimo avvio." => {
            "Sitzung privat gespeichert; du kannst sie beim nächsten Start fortsetzen."
        }
        "Il worker del salvataggio si è interrotto; nessuno stato è stato dichiarato salvato." => {
            "Der Speicher-Worker wurde unterbrochen; kein Zustand wurde als gespeichert gemeldet."
        }
        "SaniKey" => "SaniKey-ng",
        "AIFA" => "AIFA",
        "Annulla dopo la persona corrente" => "Nach der aktuellen Person abbrechen",
        "Apri la guida completa" => "Vollständiges Handbuch öffnen",
        "Apri profilo… (Ctrl+O)" => "Profil öffnen… (Strg+O)",
        "Attendi la fine dell'operazione in corso per continuare con USB." => {
            "Warte auf das Ende des laufenden Vorgangs, um mit USB fortzufahren."
        }
        "Attendi la fine dell'operazione in corso." => "Warte auf das Ende des laufenden Vorgangs.",
        "Avvia build incrementale" => "Inkrementelle Build starten",
        "Build" => "Build",
        "Build annullata al punto sicuro." => "Build am sicheren Punkt abgebrochen.",
        "Build completata." => "Build abgeschlossen.",
        "Carattere interfaccia" => "Oberflächenschriftart",
        "Carica un profilo per scegliere le cartelle e avviare i flussi." => {
            "Lade ein Profil, um Ordner auszuwählen und Abläufe zu starten."
        }
        "Caricamento dei farmaci e dei riferimenti AIFA…" => {
            "Arzneimittel und AIFA-Referenzen werden geladen…"
        }
        "Cerca nome e principio attivo" => "Name und Wirkstoff suchen",
        "Cerca testo" => "Text suchen",
        "Chiudi senza aggiornare il log" => "Schließen, ohne das Protokoll zu aktualisieren",
        "Chiusura autorizzata senza aggiornamento completo del log." => {
            "Schließen ohne vollständige Protokollaktualisierung erlaubt."
        }
        "Completa tutte le build selezionate prima di preparare l'immagine USB." => {
            "Schließe alle ausgewählten Builds ab, bevor du das USB-Abbild vorbereitest."
        }
        "Completa tutte le build selezionate prima di preparare un'immagine USB." => {
            "Schließe alle ausgewählten Builds ab, bevor du ein USB-Abbild vorbereitest."
        }
        "Completa le build selezionate prima di preparare un'immagine USB." => {
            "Schließe die ausgewählten Builds ab, bevor du ein USB-Abbild vorbereitest."
        }
        "Completa un preflight prima di importare le osservazioni." => {
            "Führe eine Vorprüfung aus, bevor du Beobachtungen importierst."
        }
        "Completa un preflight prima della revisione AIFA." => {
            "Führe eine Vorprüfung aus, bevor du AIFA prüfst."
        }
        "Completa un preflight prima della build." => {
            "Führe eine Vorprüfung aus, bevor du die Build startest."
        }
        "Completa tutti i percorsi delle persone selezionate prima del preflight." => {
            "Vervollständige alle Pfade der ausgewählten Personen vor der Vorprüfung."
        }
        "Conferma candidato e verifica FI/RCP" => {
            "Kandidaten bestätigen und Gebrauchsinformation/Fachinformation prüfen"
        }
        "Conferma nuova sessione" => "Neue Sitzung bestätigen",
        "Conferma stato non AIFA" => "Status nicht von AIFA bestätigt",
        "Conferma il volume selezionato prima di avviare la copia." => {
            "Bestätige das ausgewählte Laufwerk, bevor du den Kopiervorgang startest."
        }
        "Copia, verifica e mostra il risultato" => "Kopieren, prüfen und Ergebnis anzeigen",
        "Destinazione build" => "Build-Ziel",
        "Disattiva" => "Deaktivieren",
        "Editor iniziale" => "Starteditor",
        "Escludi il punto {id}" => "Punkt {id} ausschließen",
        "Export USB Linux" => "Linux-USB-Export",
        "File della sessione" => "Sitzungsdatei",
        "File TOML degli account. I percorsi relativi sono risolti rispetto alla base del profilo." => {
            "TOML-Kontodatei. Relative Pfade werden zum Profilbasisordner aufgelöst."
        }
        "Filesystem: {} · UUID: {} · liberi: {} byte" => {
            "Dateisystem: {} · UUID: {} · frei: {} Byte"
        }
        "Forma" => "Form",
        "Guida completa" => "Vollständiges Handbuch",
        "Guidato" => "Assistent",
        "Importa o aggiorna le osservazioni prima della build; i metadati curati restano invariati." => {
            "Importiere oder aktualisiere Beobachtungen vor der Build; kuratierte Metadaten bleiben unverändert."
        }
        "Importa/aggiorna osservazioni" => "Beobachtungen importieren/aktualisieren",
        "Impostazioni salvate" => "Einstellungen gespeichert",
        "Inserisci un testo per la ricerca manuale AIFA." => {
            "Gib einen Text für die manuelle AIFA-Suche ein."
        }
        "Inserisci il testo per la ricerca manuale." => "Gib den Text für die manuelle Suche ein.",
        "Licenza del carattere incorporato" => "Lizenz der eingebetteten Schriftart",
        "Licenza del programma" => "Programmlizenz",
        "Modifica selezione" => "Auswahl ändern",
        "Modifiche non salvate" => "Nicht gespeicherte Änderungen",
        "Nessun candidato da confermare." => "Kein Kandidat zum Bestätigen.",
        "Nessun duplicato rilevato." => "Keine Duplikate erkannt.",
        "Nuova sessione" => "Neue Sitzung",
        "Percorso immagine:" => "Abbildpfad:",
        "Prepara e valida immagine USB" => "USB-Abbild vorbereiten und prüfen",
        "Profilo" => "Profil",
        "Profilo account" => "Kontoprofil",
        "Ricarica impostazioni salvate" => "Gespeicherte Einstellungen neu laden",
        "Ricarica profilo e contesto" => "Profil und Kontext neu laden",
        "Riepilogo preflight" => "Vorprüfungsübersicht",
        "Rivedi i documenti duplicati" => "Doppelte Dokumente prüfen",
        "Rivedi riferimenti AIFA" => "AIFA-Referenzen prüfen",
        "Scegli programma…" => "Programm auswählen…",
        "Scegli un programma" => "Programm auswählen",
        "Scegli volume Linux…" => "Linux-Laufwerk auswählen…",
        "Scegli…" => "Auswählen…",
        "Seleziona almeno una persona per avviare il preflight." => {
            "Wähle mindestens eine Person aus, um die Vorprüfung zu starten."
        }
        "Seleziona almeno una persona prima di avviare la build." => {
            "Wähle mindestens eine Person aus, bevor du die Build startest."
        }
        "Seleziona almeno una persona prima di importare le osservazioni." => {
            "Wähle mindestens eine Person aus, bevor du Beobachtungen importierst."
        }
        "Seleziona almeno una persona prima di rivedere i farmaci AIFA." => {
            "Wähle mindestens eine Person aus, bevor du AIFA-Arzneimittel prüfst."
        }
        "Seleziona almeno una persona prima di importare." => {
            "Wähle mindestens eine Person aus, bevor du importierst."
        }
        "Stato registrato: non applicabile ad AIFA." => {
            "Erfasster Status: nicht auf AIFA anwendbar."
        }
        "TOML avanzato" => "Erweitertes TOML",
        "USB" => "USB",
        "Visualizza riepilogo in sola lettura" => "Zusammenfassung schreibgeschützt anzeigen",
        "Worker ancora attivo" => "Worker noch aktiv",
        "Aggiungi" => "Hinzufügen",
        "Aggiungi elemento" => "Element hinzufügen",
        "Aggiungi file" => "Datei hinzufügen",
        "Aggiungi record vuoto" => "Leeren Datensatz hinzufügen",
        "Aggiungi voce" => "Eintrag hinzufügen",
        "Applica" => "Anwenden",
        "Tutti" => "Alle Personen",
        "Scegli una persona e un file. Per i file comuni a più persone, scegli Tutti." => {
            "Wählen Sie eine Person und eine Datei. Für gemeinsame Dateien wählen Sie Alle Personen."
        }
        "Seleziona una persona" => "Person auswählen",
        "Apri file selezionato" => "Ausgewählte Datei öffnen",
        "Apri file con editor esterno" => "Datei im externen Editor öffnen",
        "Seleziona un file disponibile." => "Wählen Sie eine verfügbare Datei aus.",
        "Configura prima un editor esterno nelle preferenze." => {
            "Richten Sie zuerst in den Einstellungen einen externen Editor ein."
        }
        "Nessun file modificabile disponibile per questa selezione." => {
            "Für diese Auswahl sind keine bearbeitbaren Dateien verfügbar."
        }
        "Traccia" => "Protokoll",
        "Preferenze" => "Einstellungen",
        "Ripristino default" => "Standardeinstellungen wiederherstellen",
        "Contenuto TOML avanzato" => "Erweiterter TOML-Inhalt",
        "Crea dizionario vuoto" => "Leeres Wörterbuch erstellen",
        "Data e ora" => "Datum und Uhrzeit",
        "Data/ora" => "Datum/Uhrzeit",
        "Editor esterno" => "Externer Editor",
        "Editor guidato" => "Assistenten-Editor",
        "Elenco" => "Liste",
        "File condivisi o misti" => "Gemeinsame oder gemischte Dateien",
        "File da modificare" => "Zu bearbeitende Datei",
        "File della persona" => "Dateien der Person",
        "File globali" => "Globale Dateien",
        "Importa modifiche dall'editor" => "Änderungen aus dem Editor importieren",
        "Intero" => "Ganzzahl",
        "Modifica del file" => "Datei bearbeiten",
        "Nuova chiave" => "Neuer Schlüssel",
        "Nuovo campo" => "Neues Feld",
        "Nuovo file punti osservazioni" => "Neue Datei mit Beobachtungspunkten",
        "Percorso TOML" => "TOML-Pfad",
        "Numero" => "Zahl",
        "Numero decimale" => "Dezimalzahl",
        "Aiuto per {full_path}" => "Hilfe zu {full_path}",
        "Apri editor esterno" => "Externen Editor öffnen",
        "Apri editor esterno (predefinito)" => "Externen Editor öffnen (Standard)",
        "Apri l'aiuto per questo campo" => "Hilfe zu diesem Feld öffnen",
        "Chiudere la sessione rimuove il file temporaneo e non termina il processo." => {
            "Beim Schließen der Sitzung wird die temporäre Datei entfernt, der Prozess jedoch nicht beendet."
        }
        "Chiudi sessione editor" => "Editorsitzung schließen",
        "Codice di uscita dell'editor: {code}." => "Exit-Code des Editors: {code}.",
        "Completa o correggi i campi numerici e data/ora incompleti. Puoi usare «Scarta modifiche in memoria» per eliminarli." => {
            "Vervollständige oder korrigiere unvollständige Zahlen- und Datumsfelder. Mit „Änderungen im Speicher verwerfen“ kannst du sie entfernen."
        }
        "Configurazione applicata. Ricaricare il profilo prima di continuare." => {
            "Konfiguration angewendet. Lade das Profil neu, bevor du fortfährst."
        }
        "Controllo preliminare valido; la verifica completa viene eseguita all'applicazione." => {
            "Vorprüfung gültig; die vollständige Prüfung erfolgt beim Anwenden."
        }
        "Crea cartella metadata privata" => "Privaten Metadatenordner erstellen",
        "Editor guidato non disponibile con sintassi non valida." => {
            "Der Assistenten-Editor ist bei ungültiger Syntax nicht verfügbar."
        }
        "File generato: una successiva importazione può sovrascrivere le modifiche." => {
            "Generierte Datei: Ein späterer Import kann Änderungen überschreiben."
        }
        "Il file attivo è cambiato dall'apertura. La bozza resta invariata. Ricaricare la base mantiene la bozza senza unione automatica; applicandola, sostituirà le modifiche esterne." => {
            "Die aktive Datei wurde seit dem Öffnen geändert. Der Entwurf bleibt unverändert. Beim Neuladen der Basis bleibt der Entwurf ohne automatische Zusammenführung erhalten; beim Anwenden ersetzt er externe Änderungen."
        }
        "Il nome del dizionario deve iniziare con dizionario- e terminare con .toml." => {
            "Der Wörterbuchname muss mit dizionario- beginnen und mit .toml enden."
        }
        "Il profilo non configura un dizionario di ricerca: la ricerca usa le espansioni predefinite." => {
            "Das Profil legt kein Suchwörterbuch fest; die Suche verwendet Standarderweiterungen."
        }
        "La base account o il dizionario è stata ricaricata. Ricarica il profilo e il contesto prima di applicare file dipendenti." => {
            "Kontobasis oder Wörterbuch wurde neu geladen. Lade Profil und Kontext neu, bevor du abhängige Dateien anwendest."
        }
        "Le modifiche ai file attivi sono disabilitate mentre un'operazione è in corso." => {
            "Änderungen an aktiven Dateien sind während eines laufenden Vorgangs deaktiviert."
        }
        "Modifica i valori e le voci mantenendo invariati i byte delle altre sezioni." => {
            "Bearbeite Werte und Einträge, ohne die Bytes anderer Abschnitte zu verändern."
        }
        "Modifica la bozza privata nell'editor esterno, salvala e poi importa esplicitamente le modifiche." => {
            "Bearbeite den privaten Entwurf im externen Editor, speichere ihn und importiere anschließend die Änderungen ausdrücklich."
        }
        "Nessun documento di configurazione modificabile è stato trovato." => {
            "Keine bearbeitbare Konfigurationsdatei gefunden."
        }
        "Conferma eliminazione file" => "Dateilöschung bestätigen",
        "Il file selezionato sarà eliminato definitivamente. Verifica ambito e percorso prima di confermare." => {
            "Die ausgewählte Datei wird endgültig gelöscht. Prüfe Bereich und Pfad vor der Bestätigung."
        }
        "Elimina il file selezionato" => "Ausgewählte Datei löschen",
        "Salva tutte le bozze modificate" => "Alle geänderten Entwürfe speichern",
        "Nuovo dizionario nella cartella metadata" => "Neues Wörterbuch im Metadatenordner",
        "Usa un nome .toml con lettere, numeri, trattini o underscore." => {
            "Verwende einen .toml-Namen mit Buchstaben, Zahlen, Bindestrichen oder Unterstrichen."
        }
        "Scelta del file" => "Dateiauswahl",
        "Seleziona un file" => "Datei auswählen",
        "Salva la bozza o scarta le modifiche prima di scegliere un altro file." => {
            "Speichere den Entwurf oder verwerfe die Änderungen, bevor du eine andere Datei auswählst."
        }
        "Crea file vuoto selezionato" => "Ausgewählte leere Datei erstellen",
        "Salva bozza privata" => "Privaten Entwurf speichern",
        "Ripristina bozza" => "Entwurf wiederherstellen",
        "Scarta modifiche in memoria" => "Änderungen im Speicher verwerfen",
        "Scarta bozza salvata" => "Gespeicherten Entwurf verwerfen",
        "Elimina file selezionato…" => "Ausgewählte Datei löschen…",
        "Ricarica base mantenendo la bozza" => "Basis neu laden und Entwurf behalten",
        "Un altro file da cui dipendono queste regole è cambiato. Aprilo e ricarica la base mantenendo la bozza prima di applicare." => {
            "Eine andere Datei, von der diese Regeln abhängen, wurde geändert. Öffne sie und lade die Basis mit erhaltenem Entwurf neu, bevor du anwendest."
        }
        "Un file di contesto non è più verificabile. Riaprire il profilo prima di applicare." => {
            "Eine Kontextdatei kann nicht mehr geprüft werden. Öffne das Profil erneut, bevor du anwendest."
        }
        "Salva o scarta le bozze degli altri documenti prima di applicare e ricaricare il profilo." => {
            "Speichere oder verwerfe die Entwürfe der anderen Dokumente, bevor du das Profil anwendest und neu lädst."
        }
        "Salva la bozza corrente oppure scarta le modifiche in memoria prima di ripristinare quella salvata." => {
            "Speichere den aktuellen Entwurf oder verwerfe die Änderungen im Speicher, bevor du den gespeicherten Entwurf wiederherstellst."
        }
        "Nessuna bozza salvata da ripristinare o scartare." => {
            "Kein gespeicherter Entwurf zum Wiederherstellen oder Verwerfen."
        }
        "Sintassi TOML non valida{location}. L'editor guidato è disattivato finché la bozza non è corretta." => {
            "Ungültige TOML-Syntax{location}. Der geführte Editor bleibt deaktiviert, bis der Entwurf korrigiert ist."
        }
        "Sintassi e validazione semantica valide." => {
            "Syntax und semantische Validierung sind gültig."
        }
        "Rimuovi sezione" => "Abschnitt entfernen",
        "Rimuovi voce" => "Eintrag entfernen",
        "nome" => "Name",
        "Sezione {path}" => "Abschnitt {path}",
        "Rimuovi record" => "Datensatz entfernen",
        "Rimuovi elemento" => "Element entfernen",
        "Testo" => "Text",
        "Sì/No" => "Ja/Nein",
        "Tabella" => "Tabelle",
        "Valore" => "Wert",
        "Verrà creata una struttura vuota da compilare qui sotto." => {
            "Eine leere Struktur zum Ausfüllen wird unten erstellt."
        }
        "Rimuovi campo" => "Feld entfernen",
        "Tipo" => "Typ",
        "File selezionato: {name}" => "Ausgewählte Datei: {name}",
        "Dizionario creato: {path}. Collega questo percorso nel file Account e applica il profilo." => {
            "Wörterbuch erstellt: {path}. Verknüpfe diesen Pfad in der Account-Datei und wende das Profil an."
        }
        "Creazione dizionario fallita: {error}" => {
            "Wörterbuch konnte nicht erstellt werden: {error}"
        }
        "Punti osservazioni · {name}" => "Beobachtungspunkte · {name}",
        "Metadati · {label}" => "Metadaten · {label}",
        "Conferma l'avviso e digita l'identificatore completo del dispositivo." => {
            "Bestätige den Hinweis und gib die vollständige Gerätekennung ein."
        }
        "Formattazione USB in corso; le fasi completate saranno indicate in caso di errore…" => {
            "USB-Formatierung läuft; bei einem Fehler werden die abgeschlossenen Schritte angezeigt…"
        }
        "La guida è disponibile solo in italiano e francese." => {
            "Die Anleitung ist nur auf Italienisch und Französisch verfügbar."
        }
        "Ricerca dei dispositivi USB…" => "USB-Geräte werden gesucht…",
        "Nessun dispositivo USB idoneo trovato." => "Kein geeignetes USB-Gerät gefunden.",
        "Dispositivi USB rilevati; verifica seriale e capacità prima di procedere." => {
            "USB-Geräte gefunden; Seriennummer und Kapazität vor dem Fortfahren prüfen."
        }
        "Salva o scarta le bozze prima di chiudere l'editor di configurazione." => {
            "Speichere oder verwerfe Entwürfe, bevor du den Konfigurationseditor schließt."
        }
        "cartella utente non disponibile" => "Benutzerordner nicht verfügbar",
        "i" => "i",
        "Seduta in verifica" => "Sitzung wird geprüft",
        "Le modifiche sono temporaneamente sospese; attendi il controllo degli artefatti." => {
            "Änderungen sind während der Artefaktprüfung vorübergehend ausgesetzt; bitte warten."
        }
        "La seduta può contenere selezioni, build concluse e un’immagine USB non ancora copiata." => {
            "Die Sitzung kann Auswahlen, abgeschlossene Builds und ein noch nicht kopiertes USB-Abbild enthalten."
        }
        "Le bozze Configurazione devono essere salvate o scartate prima di uscire: il testo non salvato non viene incluso." => {
            "Entwürfe in der Konfiguration müssen vor dem Beenden gespeichert oder verworfen werden; ungespeicherter Text wird nicht übernommen."
        }
        "Esci senza salvare" => "Ohne Speichern beenden",
        "Verifica o salvataggio in corso; attendi il completamento." => {
            "Prüfung oder Speichern läuft; bitte auf den Abschluss warten."
        }
        "Riprendere la seduta salvata?" => "Gespeicherte Sitzung fortsetzen?",
        "Le scelte dei conflitti saranno riapplicate solo dopo una nuova ricognizione univoca. Una copia su USB non viene considerata verificata al ripristino." => {
            "Konfliktauswahlen werden erst nach einer erneuten eindeutigen Prüfung wieder angewendet. Eine USB-Kopie gilt beim Wiederherstellen nicht als verifiziert."
        }
        "Riprendi stato valido" => "Verifizierten Zustand fortsetzen",
        "Inizia senza riprendere" => "Ohne Fortsetzen beginnen",
        "Configurazione account" => "Kontokonfiguration",
        "Sono presenti bozze non salvate: completale o scartale prima di chiudere l'editor." => {
            "Es gibt ungespeicherte Entwürfe. Schließe sie ab oder verwerfe sie, bevor du den Editor schließt."
        }
        "Nota: la data importata può essere approssimata; controlla la nota e la fonte prima di escludere un punto." => {
            "Hinweis: Das importierte Datum kann ungenau sein; prüfe den Hinweis und die Quelle, bevor du einen Eintrag ausschließt."
        }
        "Seduta ripresa; una bozza non salvata richiede riapertura manuale." => {
            "Sitzung fortgesetzt; ein ungespeicherter Entwurf muss manuell erneut geöffnet werden."
        }
        "Seduta ripresa; scelte conflitti osservazioni da ricontrollare." => {
            "Sitzung fortgesetzt; Auswahl zu Beobachtungskonflikten muss erneut geprüft werden."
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
            let start = offset + relative + marker.len();
            let bytes = source.as_bytes();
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
    fn german_catalog_has_explicit_entries_and_no_fallback() {
        assert_eq!(lookup("Salva"), Some("Speichern"));
        assert_eq!(
            lookup("Lingua dell'interfaccia"),
            Some("Oberflächensprache")
        );
        assert_eq!(lookup("__UNKNOWN_SYNTHETIC_KEY__"), None);
    }

    #[test]
    fn german_catalog_covers_static_editor_inventory() {
        let source = include_str!("config_editor.rs");
        let production = source.split("#[cfg(test)]").next().unwrap_or(source);
        let catalog_calls = literal_arguments(production, "editor_i18n::text(\"")
            .into_iter()
            .chain(literal_arguments(production, "editor_i18n::interpolate(\""));
        let missing = catalog_calls
            .filter(|key| lookup(key).is_none())
            .collect::<Vec<_>>();
        assert!(
            missing.is_empty(),
            "German catalog missing static editor text: {missing:?}"
        );
    }
}
