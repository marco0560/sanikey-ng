//! Vollständige deutsche Übersetzung der Offline-Bedienungsanleitung.

use super::Chapter;

pub(super) const CHAPTERS_DE: &[Chapter] = &[
    Chapter {
        title: "1. Wofür SaniKey-ng gedacht ist",
        body: r#"SaniKey-ng bereitet eine lokale Ansicht der für jede Person konfigurierten Dokumente und Informationen vor. Der Generator verarbeitet Quelldateien und gepflegte Metadaten und erzeugt ein durchsuchbares Archiv sowie eine statische Webseite. Die Ansicht ist dafür ausgelegt, ohne Netzwerkverbindung und ohne Installation von SaniKey-ng auf dem Computer zu funktionieren, auf dem der USB-Stick geöffnet wird.

Erstellung und Verteilung sind verschiedene Vorgänge. Die Erstellung bereitet Artefakte im für die Person konfigurierten lokalen Pfad vor. Im Bereich «Export USB Linux» können Sie nach Abschluss der Builds für die aktivierten Personen ein Mehrpersonen-Image zusammenstellen und validieren. Wählen Sie anschließend ein vorhandenes Verzeichnis auf dem Linux-Volume, prüfen Sie die gelesenen Informationen zu Dateisystem und Speicherplatz, bestätigen Sie das Ziel ausdrücklich und starten Sie Kopie und Prüfung. Die abschließende Zusammenfassung unterscheidet kopierte, wiederverwendete und entfernte Dateien sowie geschriebene Bytes.

SaniKey-ng ersetzt keine klinische Beurteilung und macht Kopien nicht zu maßgeblichen Originalen. Quelldokumente und gepflegte Metadaten bleiben die Grundlage; Extraktionen, Vorschauen und Berichte sind abgeleitet. DICOM-Vorschauen sind nicht diagnostisch, und die ursprünglichen DICOM-Dateien bleiben verfügbar. Der integrierte USB-Ablauf ist nur unter Linux verfügbar; physische Medien und andere Betriebssysteme erfordern eine gesonderte Qualifizierung."#,
    },
    Chapter {
        title: "2. Personen und Datentrennung",
        body: r#"Das Profil enthält eine oder mehrere Personen. Jede Person hat eine stabile Kennung, einen Anzeigenamen und getrennte Pfade für Quelldokumente, Metadaten und lokale Builds. Aktivierte Personen werden vor Beginn der Verarbeitung validiert: Ein Fehler bei der Vorprüfung verhindert den Start der nächsten Stufe.

Nach der Vorprüfung können Sie die Zusammenfassung ansehen und doppelte Dokumente prüfen. Ausgewählte Ausschlüsse gelten nur für die aktuelle Sitzung und ändern die Originaldateien nicht.

Das Modell trennt die Archive nach Personen. Dokumente, Extraktionscache, Datenbank, Berichte und erzeugte Seiten einer Person müssen innerhalb ihres Bereichs bleiben. Verwenden Sie beim Organisieren der Daten keinen gemeinsamen Quellordner für Inhalte, die nicht zu dieser Person gehören. Für einen geordneten USB-Export bleiben Originaldokumente im Quellverzeichnis, kuratierte TOML-Dateien in `metadata/` und Datenbanken, Cache und Seiten unter `local_build/`; beim Zusammenstellen entsteht `patients/<id-persona>/` mit `documents/`, `medical_archive.db` und `web/`. Verwenden Sie eine stabile ID pro Person, behalten Sie Originalnamen und mischen Sie keine Personen in einem Verzeichnis. `generated/` im Beispiel ist illustrativ; der Profilpfad heißt `local_build`.

Rein synthetisches Beispiel für eine Struktur:

    profiles/demo/accounts.toml
    patients/demo-person/
      documents/       # synthetische Quellen der Person
      metadata/        # gepflegte Informationen und Personenkonfiguration
      generated/       # lokale Build-Ausgabe

Diese Namen zeigen eine mögliche Projektorganisation; sie sind keine vom Programm vorgeschriebenen Pfade. Die tatsächlichen Pfade stehen im Profil und können absolut sein oder relativ zur durch das Konfigurationsformat vorgegebenen Basis aufgelöst werden."#,
    },
    Chapter {
        title: "3. Konfiguration und Metadaten",
        body: r#"Das TOML-Profil beschreibt globale Einstellungen und Personen. Für jede Person werden mindestens ID, Anzeigename, Dokumentverzeichnis, Metadatenverzeichnis, lokales Build-Verzeichnis, Aktivierungsstatus und, falls vorgesehen, die erwartete Volume-Identität konfiguriert. Die Konfiguration kann außerdem Ansichtseinstellungen, Ingestion-Filter und Verweise auf Metadatendateien enthalten.

Lehrbeispiel mit erfundenen Werten:

    [global]
    config_version = 1

    [[person]]
    id = "demo-person"
    display_name = "Beispielperson"
    source_documents = "../patients/demo-person/documents"
    metadata_directory = "../patients/demo-person/metadata"
    local_build = "../patients/demo-person/generated"
    usb_uuid = "SYNTHETISCH-BEI-BEDARF-ERSETZEN"
    enabled = true

Kopieren Sie dieses Beispiel nicht als einsatzbereites Profil: Der Wert von `usb_uuid` ist ausdrücklich fiktiv, und die Pfade hängen vom Speicherort der Datei ab. Validieren Sie die Konfiguration in der Anwendung, bevor Sie sie verwenden.

Gepflegte Metadaten haben Vorrang vor aus der Extraktion abgeleiteten Werten. Eine manuelle Korrektur darf nicht automatisch durch ein Extraktionsergebnis ersetzt werden. In der Desktop-Anwendung können Änderungen auch bei unvollständigem Text als privater Entwurf gespeichert werden; nur eine gültige Anwendung aktualisiert die aktive Datei. Statusdateien und importierte Ausgaben werden erzeugt und können durch einen späteren Import überschrieben werden.

Um ein noch nicht konfiguriertes Wörterbuch zu erstellen, wählen Sie im Reiter «Konfiguration» einen Namen, der mit `dizionario-` beginnt und mit `.toml` endet, und drücken Sie «Leeres Wörterbuch erstellen». Die Datei wird nur angelegt, wenn dieser Name im Metadatenordner der Person noch nicht vorhanden ist. Kopieren Sie den angezeigten Pfad in das Wörterbuchfeld der Account-Datei, wenden Sie das Profil an und laden Sie es neu; wählen Sie danach das Wörterbuch zur Bearbeitung. Um Beobachtungspunkte hinzuzufügen, geben Sie unter «Neue Datei für Beobachtungspunkte» einen `.toml`-Namen ein, fügen Sie ihn hinzu und bearbeiten und wenden Sie den Entwurf an.

Unter «Beobachtungen» importiert «Beobachtungen importieren/aktualisieren» die Daten und prüft Konflikte mit gepflegten Punkten. Für die betroffene Person können Sie ausdrücklich «Punkt ausschließen» wählen und die Vorprüfung vor dem Build wiederholen. Die Auswahl gilt nur für die Sitzung: Der gewählte Punkt wird aus den erzeugten Beobachtungsserien ausgeschlossen, während die Messung in abgeleiteten Punkten, Originaldokumenten und Extraktionsberichten verbleiben kann. Gepflegte und importierte Dateien bleiben unverändert. Wenn sich Daten oder Kontext ändern, prüfen Sie die Konflikte erneut und wiederholen Sie die Auswahl.

Bei einem aus einer Tabelle importierten Punkt besteht die Kennung aus normalisiertem Seriennamen, Datum, Quellindex, Extraktionsindex und Zeilenindex. Quell- und Extraktionsindizes beginnen bei 1; der Zeilenindex ist der interne Index plus 2. Zum Beispiel bezeichnet `peso-2020-03-01-2-1-4` die Serie `peso`, das interpretierte Datum `2020-03-01`, die zweite Quelle, die erste Extraktion und Zeilenindex 4. Das Datum in der Kennung ist das beim Import interpretierte Datum: Wenn es unerwartet ist, prüfen Sie Zellwert und Format der Quelle sowie die Konfiguration, bevor Sie ihm eine klinische Bedeutung geben.

In `observation_imports.toml` können die optionalen Spalten `local_time` und `time_of_day` Quellspalten zugeordnet werden. Die lokale Zeit verwendet `HH:MM` oder `HH:MM:SS`; für den Zeitraum gelten `morning`, `midday`, `evening` oder die italienischen Begriffe `mattina`, `mezzogiorno`, `sera`. Eine explizite Zeit in der Datumzelle bleibt erhalten. Wenn dieselbe Zeile zwei verschiedene Zeiten angibt, meldet der Import einen Fehler. Diagramme zeigen Zeiträume an konventionellen Positionen, nicht als gemessene Zeiten; aus freien Notizen wird keine Zeit abgeleitet.

Die Korrektur der Zeitumwandlung für XLS- und XLSX-Zellen gilt für neue Importe: Um eine vor der Korrektur erzeugte Ausgabe zu ersetzen, importieren Sie die Beobachtungen erneut. Ein Import löscht frühere Ausschlussentscheidungen. Ein neuer Import kann erzeugte Ausgaben überschreiben und löst nicht automatisch jeden Konflikt."#,
    },
    Chapter {
        title: "4. Installationsanleitung",
        body: r#"## Voraussetzungen

Die erforderlichen Werkzeuge hängen von den zu verarbeitenden Formaten ab. Für Office-Konvertierungen wird je nach Format Pandoc oder LibreOffice benötigt; OCR gescannter PDFs benötigt PDFium und Tesseract mit dem vorgesehenen Sprachmodell. Die Anwendung kann ohne einzelne Konverter starten, katalogisiert dann aber das Dokument ohne abgeleitete Darstellung und meldet den fehlenden Konverter.

## Quellen und Vorbereitung

Der Scan besucht das Quellverzeichnis schreibgeschützt, wendet die konfigurierten Ein- und Ausschlussfilter an und registriert erkannte Dokumente. Duplikate bleiben zur Diagnose erhalten und werden anschließend in der für die Verarbeitung verwendeten Ansicht dedupliziert. Unterstützte Archive können in ein Staging-Verzeichnis gelegt werden; extrahierte Dateien sind abgeleitet und ersetzen den ursprünglichen Container nicht.

Drücken Sie nach der Vorprüfung im Reiter «AIFA» auf «AIFA-Referenzen prüfen», um die Medikamente der ausgewählten Personen zu laden. Suchen Sie nach Name und Wirkstoff oder mit freiem Text, wählen Sie einen genauen Kandidaten oder einen zu prüfenden Kandidaten und bestätigen Sie ihn: SaniKey-ng prüft FI und RCP, bevor die Referenz gespeichert wird. Wenn die Prüfung fehlschlägt, wird die Referenz nicht gespeichert und der Fehler erscheint beim Medikament und in der allgemeinen Meldung. Sie können auch ausdrücklich einen Nicht-AIFA-Status angeben.

Die unterstützten Formate hängen vom Dokumenttyp und den verfügbaren Werkzeugen ab. Der aktuelle Katalog verarbeitet Text, PDF, Markdown, HTML, JPEG/PNG-Bilder, einige Office-Formate und DICOM. Für die Office-Konvertierung wird je nach Format Pandoc oder LibreOffice benötigt; OCR für gescannte PDFs erfordert PDFium und Tesseract mit dem erwarteten Sprachmodell. Ein fehlender oder fehlschlagender Konverter kann eine Warnung erzeugen und das Originaldokument ohne abgeleitete Darstellung katalogisieren.

Quellbilder erhalten kein direktes OCR. Bei DICOM bleiben die Originale verfügbar; Vorschauen dienen der Ansicht und sind keine diagnostischen Bilder. Prüfen Sie vor der operativen Verwendung die Build-Warnungen und ob die erwarteten Dokumente vorhanden sind."#,
    },
    Chapter {
        title: "5. Build-Ausgabe",
        body: r#"Für jede Person schreibt der Build unter `local_build`. Die Namen der wichtigsten Verzeichnisse und Dateien entsprechen dem aktuellen Code:

    generated/                     # Beispiel: local_build
      cache/extracted_text.json    # abgeleiteter Extraktionscache
      database/medical_archive.db  # SQLite-Datenbank der Ansicht
      web/
        index.html                 # statischer Einstiegspunkt
        app.js
        style.css
        assets/
      rendered-documents/          # für einige Formate erstellte Darstellungen
      web/data/                    # für das Frontend exportiertes JSON
      manifests/manifest.json      # Build-Zusammenfassung
      reports/build_report.json    # Zählungen, Duplikate und Warnungen
      checksums.sha256             # Digest der lokalen Artefakte

Die konkrete Struktur kann zusätzliche Dateien aktiver Pipelines enthalten, etwa Parameterausgaben, DICOM-Material, gerenderte Dokumente und Beipackzettel. Der Cache ist abgeleitet und auf die Person begrenzt. Die Modi full, validation und erzwungenes OCR verwenden den Cache nicht erneut.

`manifest.json` enthält Schema-Version, Personen-ID, Modus, Dokumentanzahl, Warnungen und Erstellungsdatum. `build_report.json` enthält Zählungen, Duplikate und Warnmeldungen. `checksums.sha256` enthält Digests lokaler Artefakte. Diese Dateien dienen der Information, Inspektion und Prüfung; allein sind sie keine Quittung für eine USB-Kopie.

Synthetisches Beispiel für den Inhalt von `manifests/manifest.json` (Felder und Typen entsprechen dem erzeugten Format):

    {
      "schema_version": 1,
      "patient_id": "demo-person",
      "build_mode": "incremental",
      "documents": 2,
      "warnings": 1,
      "generated_at": "2026-01-15T10:30:00Z"
    }

Synthetisches Beispiel für `reports/build_report.json`; der Warntext ist erfunden:

    {
      "patient_id": "demo-person",
      "documents": 2,
      "derived_documents": 0,
      "dicom_instances": 0,
      "total_records": 2,
      "duplicates": 0,
      "warnings": 1,
      "warning_messages": ["Synthetische Warnung: Konvertierung nicht verfügbar"]
    }

IDs und Werte dienen nur der Veranschaulichung, identifizieren keine Personen und belegen keinen realen Build. Das Berichtsschema kann sich mit der Produktentwicklung um neue Felder erweitern.

Die Build-Fortschrittsanzeige kombiniert ausgewählte Personen und abgeschlossene Phasen mit Richtungsgewichten: Der Prozentsatz ist keine Schätzung der verbleibenden Zeit. Während des OCR eines einzelnen Dokuments kann er bis zum Abschluss des Dokuments unverändert bleiben. 100 % bedeutet, dass die Verarbeitung der ausgewählten Personen abgeschlossen ist; prüfen Sie trotzdem Ergebnis und Warnungen.

Das statische Frontend verwendet relative Verweise und muss offline über `file://` geöffnet werden können. Diese Eigenschaft der erzeugten Ausgabe beweist nicht allein, dass jeder Browser oder jedes Medium qualifiziert wurde."#,
    },
    Chapter {
        title: "6. Vom Build zum USB-Stick",
        body: r#"Prüfen Sie vor der Verteilung, dass Profil und Metadaten gültig sind, der Build beendet ist, der Bericht keine unerwarteten Warnungen enthält und das lokale Frontend ohne Netzwerkverbindung geöffnet werden kann. Bewahren Sie maßgebliche Originale getrennt auf und schützen Sie lokale Verzeichnisse, die Gesundheitsdaten enthalten können.

Das Linux-USB-Panel stellt die Build-Ergebnisse aktivierter Personen in einem neuen Image-Verzeichnis zusammen. Es weist unzulässige oder mit Eingaben überlappende Ziele zurück und validiert Manifest, Checksums, Links, Datenbank und Frontend. Das Image enthält:

    index.html                    # Index mit Links zu Personen
    assets/sanikey-logo.svg
    SANIKEY-MANIFEST.json         # Version, Personen und Checksums
    patients/<person-id>/
      medical_archive.db
      documents/                  # kopierte Quellen
      web/                        # statisches Frontend, Daten und Ressourcen
      medication-leaflets/        # falls im Build vorhanden
      rendered-documents/         # falls vorhanden
      technical/                  # falls vorhanden
      dicom-media/                # falls vorhanden
      dicom-previews/             # falls vorhanden
      dicom-viewers/              # falls vorhanden

Jede Person erhält außerdem `web/usb-info.js` mit Informationen zur Kopie, Version und Strategie. Die Prüfung kontrolliert Root-Index, Manifest und Checksums sowie erforderliche Artefakte und interne Links.

Das Linux-Kopieren aktualisiert den Ordner `SaniKey` auf dem ausgewählten Volume; Dateien darin können ersetzt oder entfernt werden. Das Volume muss eingehängt sein und das Ziel muss existieren. Vor dem Kopieren liest der Code Mount, Dateisystem, UUID und verfügbaren Speicherplatz und wendet dann konfigurierte UUIDs, die exFAT-Anforderung und den Mindestabstand an. Die Synchronisierung weist überlappende Bäume und symbolische Links zurück, ersetzt den vorherigen verwalteten Export vollständig, prüft geschriebene Dateien und lässt nicht verwaltete Dateien außerhalb der SaniKey-ng-Inhalte erhalten. Die Oberfläche verlangt eine ausdrückliche Bestätigung und zeigt das Prüfergebnis. Öffnen Sie `SaniKey/index.html` auf dem Datenträger; frühere Kopien im Stammverzeichnis werden nicht entfernt.

Das Image enthält Gesundheitsdokumente und -informationen. Das Manifest enthält IDs und Anzeigenamen der Personen, konfigurierte UUIDs und Checksums; `usb-info.js` enthält die UUID der Person und Details der Erstellung. Schützen Sie Medium und temporäres Image als private Daten, prüfen Sie das Ziel vor der Freigabe der Kopie und teilen Sie diese Dateien nicht in Logs oder öffentlichen Meldungen.

Anwendung und USB-Build dieser GUI sind Linux-spezifisch. Physische USB-Volumes sowie Windows und macOS müssen noch qualifiziert werden; Tests mit temporären Verzeichnissen sind kein Nachweis für reale Medien. Die statische Ansicht benötigt auf dem Computer, der den Index öffnet, keinen lokalen Dienst."#,
    },
    Chapter {
        title: "7. Warnungen, Fehler und Fortsetzung",
        body: r#"Der Build kann mit nicht blockierenden Warnungen enden, zum Beispiel wenn ein externer Konverter nicht verfügbar ist oder kein gültiges Derivat erzeugen kann. Lesen Sie `reports/build_report.json` und die von der Anwendung angezeigte Zusammenfassung; allein die Anzahl der Warnungen reicht nicht aus, um die Vollständigkeit des erwarteten Inhalts festzustellen.

Wenn eine Person während `build_all` fehlschlägt, bleiben die Ausgaben bereits fertiggestellter Personen für eine inkrementelle Fortsetzung erhalten. Löschen Sie Ausgaben nicht manuell, um „von null zu starten“, ohne zu wissen, welche Dateien erzeugt und welche maßgeblich sind. Der Cache kann je nach Build-Modus ungültig gemacht oder ausgeschlossen werden; Quellen bleiben getrennt.

Warten Sie beim Beenden der Desktop-App, bis ein laufender Vorgang abgeschlossen ist, bevor Sie «Sitzung speichern und schließen» wählen; solange ein Worker läuft, ist das Speichern nicht möglich. Speichern oder verwerfen Sie zuvor die Entwürfe im Bereich Konfiguration; ungespeicherter Entwurfstext wird nicht übernommen. Die App speichert überprüfbare Auswahlen, abgeschlossene Builds und das USB-Abbild für eine spätere Fortsetzung. Beim nächsten Start prüft sie Profil und Eingabe-Fingerabdrücke und fragt vor der Wiederherstellung. Geänderte Eingaben machen betroffene Build-Ergebnisse und das USB-Abbild ungültig; Beobachtungskonflikte werden neu ermittelt, und eine USB-Kopie muss immer erneut geprüft werden. Mit «Ohne Speichern beenden» schließen Sie ohne Sitzungsabbild. Speichern und Fortsetzen sind unter Windows deaktiviert, weil private ACLs des Verzeichnisses nicht überprüft werden.

Notieren Sie bei einem Fehler die ausgewählte Person, Phase, den Code und die Diagnosemeldung, ohne klinische Inhalte in geteilte Tickets oder Logs zu kopieren. Diagnose-Logging und Trace können private Daten enthalten und müssen bewusst aktiviert werden; beim Start sind sie deaktiviert. Verwenden Sie in öffentlichen Meldungen ausschließlich synthetische Fixtures."#,
    },
    Chapter {
        title: "8. Glossar und Grenzen",
        body: r#"Build: lokale Verarbeitung einer Person, die Datenbank, Export, Frontend und Berichte erzeugt.

Gepflegte Metadaten: vom Bediener bereitgestellte oder korrigierte Informationen, die gegenüber abgeleiteten Werten maßgeblich sind.

Derivat: eine durch Extraktion, Konvertierung, Vorschau oder Generierung erzeugte Datei. Sie kann neu erstellt werden und ersetzt das Original nicht.

Manifest: strukturierte Zusammenfassung eines Builds. Es ist kein Verteilungszertifikat.

Offline-Frontend: statische Seiten und lokale Ressourcen, die keinen SaniKey-ng-Dienst benötigen; die erwartete Ausgabe kann über file:// geöffnet werden.

USB: Das Endprodukt muss auf das erwartete Volume kopiert und dort geprüft werden. Der Ende-zu-Ende-Ablauf der Zusammenstellung und Nutzung physischer Medien ist in dieser Version noch nicht qualifiziert.

Diese Anleitung beschreibt implementierte Funktionen und bekannte Qualifizierungsgrenzen. Sie bescheinigt weder die Verfügbarkeit jedes Konverters noch die Qualifizierung von Windows, macOS oder realen USB-Medien."#,
    },
    Chapter {
        title: "9. Anleitung, Trace, Einstellungen und Informationen",
        body: r#"«Anleitung», «Trace», «Einstellungen» und «Informationen» sind getrennte Reiter in der Seitennavigation. «Anleitung» öffnet dieses Handbuch in einem unabhängigen Fenster mit navigierbarem Index. «Trace» enthält die Protokollierungssteuerung; «Informationen» zeigt Version und Lizenzen. «Einstellungen» öffnet persönliche, profilunabhängige Einstellungen: Sprache, Schrift, Größen von Oberfläche und Editor sowie Text- und Hintergrundfarben. Drücken Sie «Anwenden», um Einstellungen und Sprache sofort zu aktivieren, ohne sie zu speichern. Drücken Sie «GUI-Einstellungen speichern», um sie dauerhaft zu speichern. «Standard wiederherstellen» setzt die Standardwerte zurück und wendet sie sofort an, ohne sie zu speichern; zum Behalten anschließend Speichern drücken. Die Prüfung meldet einen niedrigen Kontrast.

Die Einstellung «Starteditor» bietet den geführten, den erweiterten TOML- und den externen Modus. Bei Auswahl des externen Editors können Sie das zu startende Programm angeben. Drücken Sie im Reiter Konfiguration «Externen Editor öffnen»: SaniKey-ng bereitet eine private temporäre Datei vor und übergibt sie dem Programm. Der Editor kann geöffnet bleiben. Speichern Sie die Änderungen dort und drücken Sie anschließend «Änderungen aus dem Editor importieren», um sie ausdrücklich in den SaniKey-ng-Entwurf zu laden. Dieser Schritt wendet den Entwurf nicht auf das Profil an. Prüfen und validieren Sie den importierten Text, bevor Sie «Anwenden» drücken. «Editorsitzung schließen» entfernt die temporäre Datei, beendet das externe Programm aber nicht.

Wählen Sie im Reiter «Trace» «Ereignisse», «Diagnose» oder «Vollständiger Trace» und anschließend «Aktivieren / Stufe anwenden». Diagnose und Vollständiger Trace können Gesundheitsdaten, Pfade und anderen privaten Text aus der GUI aufzeichnen: Setzen Sie zuerst die ausdrückliche Bestätigung für diese Sitzung. Ereignisse zeichnen keinen privaten GUI-Text auf. Zum Beenden drücken Sie «Deaktivieren»; die Einstellung kann während einer laufenden Aktivität nicht geändert werden.

Die Protokollierung ist beim Start deaktiviert, auf die Sitzung beschränkt und rekonstruiert keine früheren Aktionen. Trace und Diagnose haben eine schrittweise wachsende Abdeckung und können Informationen auslassen. Behandeln Sie Protokolldateien als private Daten und prüfen Sie ihren Inhalt vor dem Teilen."#,
    },
    Chapter {
        title: "10. Konfigurationsdateien und Fehler",
        body: concat!(
            r#"## Dateien und Formate

### `accounts.toml`
Enthält globale Einstellungen und Personen. Die Datei legt Pfade und Referenzen fest, von denen andere Dateien abhängen.

### Suchwörterbuch
Die durch `search.dictionary` angegebene TOML-Datei enthält kanonische Begriffe, Synonyme und Monatsnamen. Der Pfad kann global oder personenspezifisch sein; Parameterregeln verweisen auf Wörterbuchbegriffe.

### Gemeinsame Parameterregeln
Die gemeinsame Datei heißt `parameters.toml` neben dem Wörterbuch; ohne Wörterbuch ist `metadata/parameters.common.toml` vorgesehen. Sie bildet die Grundlage für Personen, die sie verwenden.

### Parameterregeln der Person — `parameters.toml`
Die Datei im Metadatenverzeichnis ergänzt gemeinsame Regeln oder ersetzt gleichnamige IDs. Begriffe müssen im konfigurierten Wörterbuch vorkommen.

### `problems.toml`
Enthält kuratierte Probleme der Person. IDs werden von verknüpften Metadaten verwendet.

### `medications.toml`
Enthält kuratierte Medikamente und die IDs für Therapien und Beipackzettel.

### `medication_leaflets.toml`
Verknüpft Medikamente mit lokalen FI/RCP-Dateien und hält ausdrücklich nicht verfügbare AIFA-Einträge fest; `medication_id` muss auf `medications.toml` verweisen.

### `therapies.toml`
Beschreibt Therapien und Medikamentenreferenzen; IDs und Daten mit `medications.toml` abgleichen.

### `procedures.toml`
Enthält kuratierte Eingriffe mit eindeutigen IDs und optionalen Daten.

### `observations.toml`
Enthält kuratierte Beobachtungen der Person. Nicht mit importierten Beobachtungen verwechseln.

### `observations/series.toml`
Definiert Reihen und Einheiten für Beobachtungspunkte. Punktdateien unter `observations/` müssen vorhandene Reihen-IDs verwenden.

### `observation_imports.toml`
Ordnet Quellen und Spalten den Reihen und importierten Punkten zu. Abhängigkeiten sind `accounts.toml`, Dokumentverzeichnis und Reihen; Importausgaben bleiben getrennt.

### `timeline_events.toml`
Enthält kuratierte Ereignisse und Dokumentreferenzen; IDs stabil halten.

### `document_tags.toml`
Ordnet Tags gefundenen Dokument-IDs zu; Referenzen nach Änderungen an Quellen oder Filtern erneut prüfen.

### `clinical_summary.toml`
Enthält die kuratierte klinische Zusammenfassung, getrennt von erzeugten Zusammenfassungen und Ausgaben.

### Beobachtungspunkte und Importstatus
Punktdateien unter `observations/` werden dynamisch erkannt. `observations/import_state.toml`, `observations/imported/import_state.toml`, `observations/imported/series.toml` und `observations/imported/points.toml` sind Importstatus oder Ausgaben; Quellen nicht durch manuelle Änderungen daran korrigieren.

## Abhängigkeiten und empfohlene Reihenfolge

    accounts.toml
        ↓ legt Pfade und Referenzen fest
    kuratierte Dateien und Personenparameter
        ↓ verwenden konfigurierte IDs und Verzeichnisse
    observation_imports.toml
        ↓ liest Quellen und erzeugt abgeleitete Ausgaben
    Vorprüfung → Import → Build → USB-Export validieren

`accounts.toml` ist das Hauptprofil mit Root `[global]` und Einträgen `[[person]]`. Die Schemaversion ist `global.config_version`; `global.repository_version` wird als kompatibler Alias akzeptiert. Personen behalten ihre Reihenfolge in der Datei. Jede Person definiert `id`, `display_name`, `source_documents`, `metadata_directory`, `local_build`, `enabled` und optional `usb_uuid`. IDs sind stabil und eindeutig. Relative Pfade werden zum Profilverzeichnis aufgelöst oder, wenn die Datei unter `config/` liegt, zur Repository-Wurzel; Quell-, Metadaten- und Ausgabepfade müssen getrennt bleiben.

Globale Abschnitte `[global.ui]`, `[global.search]`, `[global.ingestion]` und `[global.usb]` liefern Standardwerte. Die Abschnitte `ui` und `search` einer Person überschreiben globale Werte; die `ingestion.exclude_patterns` und `include_patterns` dieser Person werden zu den globalen Listen hinzugefügt. UI akzeptiert `accent_color` `#rrggbb`, Dichte `compact`/`comfortable`, `default_tab` `advanced`/`documents`/`timeline`/`summary`, `timeline_order` `asc`/`desc`, `document_link_mode` `usb-relative`, `subtitle`, `background_image` und `background_opacity` von 0 bis 1. Standardwerte sind Farbe `#2563eb`, Dichte `comfortable`, Reiter `documents`, Zeitachse `desc`, Links `usb-relative`, Untertitel «Persönliches Gesundheitsarchiv» und Deckkraft `0.1`. Search verwendet ein optionales `dictionary` und ein positives `advanced_index_warning_mb` (Standard 25). USB verwendet `usb_uuid`, `require_exfat` (Standard false), positives `min_free_space_mb` (Standard 256) und `copy_strategy` (`portable` oder `rsync-preferred`, Standard `rsync-preferred`). Unbekannte Schlüssel werden abgelehnt.

Das unter `search.dictionary` angegebene Wörterbuch ist TOML mit den Karten `terms` und `months`; jeder kanonische Schlüssel hat eine Liste von Erweiterungen. Es ist optional. Filter sind Pfadmuster, keine regulären Ausdrücke.

Gepflegte Metadatendateien sind TOML im Verzeichnis der Person. Zu den geladenen Schemata gehören `clinical_summary.toml`, `document_tags.toml`, `medication_leaflets.toml`, `medications.toml`, `observations.toml`, `procedures.toml`, `problems.toml`, `therapies.toml` und `timeline_events.toml`; `medication_leaflets.toml` kann sowohl `leaflet`- als auch `unavailable`-Einträge enthalten. Das Layout für Beobachtungsimporte ordnet Quellen und Spalten importierten Feldern zu, darunter `local_time` (`HH:MM` oder `HH:MM:SS`) und `time_of_day` (`morning`, `midday`, `evening` oder italienische Entsprechungen). Beobachtungsausgaben können `observations/series.toml`, Punkte unter `observations/` sowie `observations/imported/series.toml`, `points.toml` und `import_state.toml` enthalten: Das sind erzeugte Artefakte und keine gepflegten Daten, die zur Korrektur einer Quelle bearbeitet werden sollen. `parameters.toml` enthält gemeinsame Regeln und die Parameterdatei der Person kann lokale Regeln ergänzen; Wörterbücher und Aliase haben ein eigenes Schema. Erfinden Sie keine Schlüssel: Verwenden Sie den geführten Editor oder eine vom Programm erstellte leere Vorlage. Importierte Daten und Ausgabedateien sind abgeleitet; gepflegte Dateien sind maßgebliche Eingaben. JSON wird in exportierten Artefakten verwendet, nicht als Ersatz für TOML-Quelldateien.

Felder gepflegter Metadaten: `clinical_summary.toml` akzeptiert das optionale Textfeld `summary`. `document_tags.toml` verwendet `[tags]` mit Dokument-ID als Schlüssel und einer Liste von Text-Tags. Jedes `[[problem]]` erfordert `id` und `title` und kann `status` haben (Standard `unknown`). Jedes `[[medication]]` erfordert `id` und `name`; `active_ingredient`, `form` und `strength_per_unit` sind optional. Jedes `[[leaflet]]` erfordert `medication_id`, `codice_sis` und `aic6`; `downloaded_at` und `source_fingerprint` sind optional und geben Download-Datum und Quellfingerabdruck an. Jedes `[[unavailable]]` erfordert `medication_id`; `reason` akzeptiert nur `non_aifa` (Standard). Jedes `[[therapy]]` erfordert `medication_id`; `id` ist optional und wird bei Fehlen erzeugt; `start_date`, `end_date`, `dosage`, `role`, eine `schedule`-Liste und `instructions` sind optional. Jedes `[[procedure]]` erfordert `id` und `title`, mit optionalem `date` und dem Standardstatus `unknown`. Jedes `[[observation]]` erfordert `id`, `kind` und `value`, mit optionalem `date`. Jedes `[[event]]` erfordert `id` und `title`; `start_date`, `end_date` und eine `links`-Liste sind optional, `source` hat den Standardwert `manual`. Tags und andere Arrays sind Listen von Texten; Datumsangaben sind Text gemäß dem Anwendungsschema und müssen das dokumentierte Datumsformat verwenden, nicht aus freien Notizen abgeleitet werden.

Für `observations/series.toml` erfordert jedes `[[series]]` `id`, `name` und `value_type`; `unit`, `description` und `synonyms` sind optional, `warn_duplicate_same_day` ist standardmäßig true. Jeder Punkt erfordert `id`, `series_id`, `observation_date`, `source_type` und `source_reference`; enthalten sein können `local_time`, `time_of_day`, `numeric_value`, `text_value`, `systolic`, `diastolic`, `pulse` und `note`. Zeit und Zeitraum müssen die oben genannten Formen verwenden. Vermischen Sie Importausgabe und gepflegte Daten nicht: Der Importer legt Ergebnisse unter `observations/imported/` und den Status unter dem Verzeichnis `imported` ab.

`observation_imports.toml` erfordert ein `series`-Array; jedes `[[series]]` erfordert `id`, `name` und `value_type`, mit optionalem `unit`, `description` und `warn_duplicate_same_day` (Standard true). Außerdem ist `source` erforderlich; jedes `[[source]]` erfordert `path` und mindestens eine Extraktion mit `series_id` und `[source.columns]` (Rollen → Spaltennamen). `source_reference` ist optional und verwendet standardmäßig den Pfad; `extract` kann mehrere Extraktionen enthalten. Optionale Quellenoptionen sind `sheet`, `header_row` oder `header_rows`, `data_start_row`, `fill_down`, `layout` und `matrix`. Extraktionsoptionen sind `note_columns`, `note_join` (Standard `; `), `static_note`, `date_policy` (Standard `exact`) und `skip_invalid_dates`; `compound_value` kann `column` und einen regulären Ausdruck `pattern` angeben. Die Spaltenzuordnung unterstützt Rollen wie `date`, `numeric_value`, `text_value`, `systolic`, `diastolic`, `pulse`, `local_time` und `time_of_day`; zusätzliche Schlüssel oder Werte des falschen Typs werden abgelehnt. Relative Pfade werden gegen `source_documents` aufgelöst und müssen auf unterstützte CSV- oder Tabellendateien zeigen. Für `parameters.toml` sind `integer`, `decimal-comma`, `decimal-point`, `grouped-comma-decimal-point` und `grouped-point-decimal-comma` zulässige `number_formats`; `conversions` ist eine Liste von Tabellen mit `from_unit`, `to_unit`, `multiplier` und `offset`. Der Validator weist unbekannte Schlüssel, fehlende Pflichtfelder, nicht unterstützte Enums und umgekehrte Bereiche zurück.

Für `layout = "repeating_matrix"` müssen `matrix.year`, `matrix.start_month` und `matrix.date_column_start` Zahlen sein; Letzteres bezeichnet die erste Datumsspalte, nummeriert ab 1. `matrix.value_rows` ist eine nicht leere Liste von Bezeichnungen der Wertzeilen. `matrix.block_height` gibt die Blockhöhe an und ist standardmäßig eins größer als die Anzahl der Bezeichnungen. `matrix.date_column`, `matrix.label_column` und `matrix.value_column` benennen die virtuellen Spalten für Extraktionen und haben die Standardwerte `Data`, `label` und `value`. Der Monat wechselt, wenn der Tag in der Kopfzeile kleiner wird. Bei `date_policy = "year_start"` oder `"period_start"` sind zugewiesene Daten konventionelle Näherungen und kein Beleg für den Messtag; `exact` verlangt ein erkennbares Datum.

Das TOML der Parameterregeln (im Korpus `parameters.toml` genannt; der tatsächliche Name wird vom Profil gewählt) kann gemeinsam und personenspezifisch sein. Die gemeinsame Datei ist erforderlich, wenn die Kombination verwendet wird; die Personendatei ist optional und ersetzt Regeln mit denselben IDs. `[discovery]` der Person ersetzt den gemeinsamen Abschnitt nur, wenn er vorhanden ist. `discovery` akzeptiert die positiven Schwellen `min_label_length`, `max_label_length`, `max_label_words`, `min_occurrences`, `min_distinct_documents`, `min_distinct_dates` und `excluded_labels`. `[parameters.<id>]` erfordert `display_name`, `term`, `version`, `value_type` (`scalar`/`qualified-scalar`), `number_formats`, `unit_policy` (`required`, `allowed-but-unknown`, `assume-configured-unit`) und `enabled`. `term` muss im Suchwörterbuch vorhanden sein. Optionale Felder sind `series_id`, `units`, `canonical_unit`, `assumed_unit`, `minimum`, `maximum`, `document_categories`, `required_context`, `excluded_context`, `conversions`, `specimen` und `default_specimen_labels`; Bereiche müssen stimmig sein und `assumed_unit` wird von der entsprechenden Einheitspolitik verlangt. Zulässige Zahlenformate sind `integer`, `decimal-comma`, `decimal-point`, `grouped-comma-decimal-point` und `grouped-point-decimal-comma`; jede Konvertierung enthält `from_unit`, `to_unit`, `multiplier` und `offset`. Aliase und Wörterbücher erweitern erkannte Namen, ohne die Identität von Quellen zu ändern. Die wirksamen Metadatenverzeichnisse und Verweise kommen aus dem Profil; Korpusbeispiele sind illustrativ und keine Standardpfade.

Desktop-Einstellungen sind privat, vom Profil getrennt und für den Generator nicht erforderlich. Editorentwürfe sind Text-TOML: Speichern Sie bei Bedarf einen unvollständigen Entwurf, wenden Sie ihn aber erst nach der Validierung an. Prüfen Sie Überschriften, IDs und Verweise vor dem Anwenden; wenn sich die aktive Datei extern ändert, laden und vergleichen Sie sie, statt sie zu überschreiben.

## Meldungen und Fehler

Das Panel klassifiziert Ergebnisse als Konfiguration, Datenschutz oder USB. «Abgebrochen» bezeichnet eine kooperative Anforderung; das Ziel kann teilweise aktualisiert sein, daher prüfen Sie das Volume, bevor Sie denselben Vorgang wiederholen. Build-Warnungen sind keine blockierenden Fehler: Sehen Sie den Bericht der Person ein und prüfen Sie, welche Derivate fehlen.

Bei einem Profil- oder Metadaten-TOML verhindert ungültige Syntax, ein ungültiger Schlüssel, Wert oder ein ungültiges Feld das Parsen: Korrigieren Sie die angegebene Zeile und validieren Sie erneut. Eine doppelte ID oder ein fehlender Verweis erfordert eindeutige IDs und aktualisierte Verweise. Ein fehlender, nicht lesbarer oder überlappender Pfad oder ein bereits vorhandenes Ziel erfordert die Korrektur von Pfad und Berechtigungen, ohne Quellen zu verschieben. Prüfen Sie bei einem Import Spaltennamen, Datums-/Zeitformate und Konflikte mit gepflegten Punkten; geben Sie einem unerwartet interpretierten Datum keine klinische Bedeutung.

Bei einem Build weisen Lese-, Konvertierungs- oder Datenbankfehler auf eine nicht zugängliche Datei, einen fehlenden/fehlgeschlagenen Konverter oder ein ungültiges Artefakt hin; sehen Sie den technischen Bericht ein, prüfen Sie das Original und wiederholen Sie den Build nach der Korrektur. Bei USB erfordern eine ungültige Quelle oder ein ungültiges Manifest eine neue Validierung/Zusammenstellung; unzureichender Speicherplatz erfordert freien Platz über dem konfigurierten Rand; eine geänderte UUID, ein geändertes Dateisystem, Mount oder eine geänderte Identität erfordert das Stoppen und erneute Auswählen des Volumes; ein Kopier- oder Prüfungsfehler erfordert die Kontrolle der Zusammenfassung und eine Wiederholung auf demselben Volume. Entfernen Sie fremde Dateien nicht manuell: Das Kopieren in den Ordner `SaniKey` erhält die anderen Dateien auf dem Volume.

Die italienische Ergänzung `guide_error_reference_it.md` sammelt die erfassten Fehler mit stabiler ID und die geprüften Abhilfen sowie untersuchte Meldungen ohne ID und Kategorien dynamischer Details. Tests vergleichen bekannte wörtliche IDs in Quelltext und Anleitung; sie beweisen weder formale Vollständigkeit noch jede einzelne Abhilfe. Pfade, Betriebssystemursachen und Details von Diensten, UDisks/polkit, Konvertern und Bibliotheken bleiben variabel und sind nicht vollständig aufgezählt. Lesen Sie die vollständige Meldung im Kontext des Vorgangs; notieren Sie Phase, Code und den versuchten Lösungsweg. Teilen Sie keine persönlichen Pfade, Diagnoseprotokolle oder Gesundheitsdaten. Wenn eine externe Meldung unklar ist, prüfen Sie zuerst Berechtigungen, Speicherplatz und Quelldateien und bewahren Sie dann die vollständigen Details lokal für den Support auf."#,
            "\n\n",
            include_str!("guide_error_reference_it.md")
        ),
    },
];
