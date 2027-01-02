# Distribuzione e dati locali

## Obiettivi

Il progetto prevede eseguibili separati per Windows, Linux e macOS. Le
combinazioni di sistema, architettura e dipendenze devono essere verificate
prima della distribuzione operativa. La compilazione di un eseguibile non
dimostra da sola il funzionamento su una piattaforma o una chiavetta reale.

## Eseguibili scaricabili

`.github/workflows/release.yml` costruisce gli eseguibili CLI e desktop su
runner GitHub nativi quando viene pubblicato un tag `v*`. Il tag deve
corrispondere esattamente alla versione workspace in `Cargo.toml`; un suffisso
prerelease deve quindi essere presente anche nella versione workspace. La
release contiene gli archivi portabili, un installer Windows, un'immagine DMG
per macOS e `SHA256SUMS`:

| Target | Download | Contenuto |
| --- | --- | --- |
| Linux x86_64 | `.tar.gz` | CLI e desktop |
| Windows x86_64 | `-setup.exe` oppure `.zip` | Installer per utente oppure CLI e desktop portabili |
| macOS Apple Silicon | `.dmg` oppure `.tar.gz` | App per Applicazioni oppure CLI e desktop portabili |

Gli archivi portabili contengono solo i due eseguibili. Non sono inclusi
configurazioni, dati o dipendenze di sistema. Non sono definiti sistemi minimi
né ABI qualificati; il runner Linux è Ubuntu 24.04 e macOS Intel non è incluso.

La ricerca dei dispositivi formattabili su Linux considera solo dischi interi
collegati al bus USB, anche se il kernel li segnala come non rimovibili: sono
quindi compresi eventuali SSD o dischi esterni USB. Identità e capacità sono
mostrate prima della conferma. I controlli dei mount e dei dispositivi che
sostengono root, boot ed EFI usano la vista della sessione: un mount presente
solo nel namespace di un altro processo potrebbe non essere rilevato. Le
operazioni di formattazione passano tramite UDisks2 e le regole polkit locali.

L'export si apre da `SaniKey/index.html` nel volume. La cartella `SaniKey` è
dedicata al programma: durante la sincronizzazione i file al suo interno che
non appartengono alla nuova immagine possono essere eliminati. Gli altri file
del volume non sono modificati. Una precedente copia nella radice del volume
non viene rimossa automaticamente e può contenere dati sanitari; dopo aver
verificato la nuova copia, il proprietario può gestirla separatamente.

### Installazione su Windows

1. Aprire la pagina [Releases](https://github.com/marco0560/sanikey-ng/releases)
   e scaricare l'asset `sanikey-ng-vVERSIONE-windows-x86_64-setup.exe` della
   versione desiderata.
2. Aprire il file scaricato e seguire la procedura. L'installazione è per
   l'utente corrente; è possibile selezionare un collegamento sul desktop.
3. Avviare **SaniKey NG** dal menu Start o dal collegamento scelto. La CLI
   `sanikey.exe` si trova nella cartella di installazione.
4. Per aggiornare, chiudere il programma ed eseguire l'installer della nuova
   versione. Per rimuoverlo, usare le impostazioni delle app di Windows; la
   disinstallazione non elimina intenzionalmente configurazioni o dati utente.

### Installazione su macOS Apple Silicon

1. Dalla pagina [Releases](https://github.com/marco0560/sanikey-ng/releases),
   scaricare `sanikey-ng-vVERSIONE-macos-aarch64.dmg`.
2. Aprire il DMG e trascinare **SaniKey NG** sul collegamento **Applications**.
   Espellere quindi il volume SaniKey NG nel Finder.
3. Aprire **Applicazioni** nel Finder e avviare SaniKey NG. Per aggiungerlo al
   Dock, trascinare l'app dalla cartella Applicazioni al Dock; in alternativa,
   mentre l'app è aperta, usare il menu dell'icona nel Dock per mantenerla lì.
4. Per aggiornare, chiudere l'app e sostituirla in Applicazioni con quella del
   nuovo DMG. Per rimuoverla, trascinare l'app nel Cestino: i dati e le
   configurazioni utente restano separati. La CLI portabile è disponibile anche
   nel `.tar.gz` della release.

Gli installer e gli eseguibili non sono firmati; macOS non viene notarizzato.
Windows SmartScreen e macOS Gatekeeper possono impedirne o richiedere conferma
all'apertura: verificare sempre provenienza e versione prima di autorizzarla.
Per il blocco macOS consultare le [istruzioni Apple per aprire un'app non
notarizzata](https://support.apple.com/it-it/102445); la disponibilità
dell'eccezione dipende dalle impostazioni e dalle politiche del dispositivo.
Le checksum SHA-256 rilevano differenze accidentali, ma non attestano provenienza
o autenticità. Non è previsto aggiornamento automatico.

Il workflow controlla struttura del DMG e installazione/disinstallazione
silenziosa su runner nativi, ma non sostituisce le prove interattive su sistemi
Windows e macOS puliti, né quelle con supporti USB reali. La creazione dei
pacchetti e il loro funzionamento restano da qualificare alla prima release.
I tag con trattino creano una prerelease, gli altri una release stabile.
Dettagli sui [runner GitHub](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)
e sulla [distribuzione macOS](https://developer.apple.com/documentation/xcode/packaging-mac-software-for-distribution).

## Integrazione desktop KDE su Wayland

Il desktop assegna alla finestra l'application ID `org.sanikey.SaniKeyNG` e
incorpora `crates/sanikey-desktop/assets/sanikey-icon.png`. Il file
`packaging/linux/org.sanikey.SaniKeyNG.desktop` usa lo stesso ID come nome file
e dichiara l'icona `org.sanikey.SaniKeyNG`. Su Wayland, Plasma associa
l'application ID al file `.desktop` per raggruppare la finestra e mostrare
l'icona. L'icona della finestra da sola non basta.

Lo script installa binario, voce desktop e icona in `/usr/local`, sostituendo
eventuali versioni SaniKey-ng già presenti in quei percorsi. Le vecchie voci
`org.sanikey.SaniKey` non sono rimosse automaticamente; verificarne l'uso
prima di rimuoverle manualmente. Richiede Cargo e la
toolchain del progetto, le librerie runtime della distribuzione e `sudo` per
l'installazione di sistema. Dal checkout:

```bash
./scripts/install_desktop_icon.sh --help
./scripts/install_desktop_icon.sh --dry-run
./scripts/install_desktop_icon.sh
./scripts/install_desktop_icon.sh --check
```

`--dry-run` non compila e non modifica file. Con `--binary PERCORSO` si può
usare un eseguibile già compilato; `--check` verifica file e corrispondenza
con il checkout, ma non può verificare l'aspetto della finestra.
La voce `Exec` usa il percorso assoluto installato sopra. Dopo l'installazione,
avviare SaniKey-ng dal menu applicazioni di
Plasma, verificare l'icona e il raggruppamento nella taskbar e, se desiderato,
fissare l'applicazione. Chiudere prima eventuali istanze avviate dal checkout:
un processo già aperto non acquisisce retroattivamente l'application ID.
`desktop-file-validate packaging/linux/org.sanikey.SaniKeyNG.desktop` controlla
la sintassi della voce prima dell'installazione. Questi passaggi non sono
ancora stati provati su una sessione KDE Wayland pulita e non qualificano il
binario come pacchetto autonomo; le dipendenze runtime restano soggette alla
valutazione P04.

## Classificazione delle dipendenze

Per ogni funzione registrare: dipendenza di compilazione, libreria incorporata,
asset vendorizzato, eseguibile incluso oppure requisito runtime esterno.
Misurare dimensioni, avvio e comportamento senza rete su sistemi puliti.
Non dedurre l'autonomia del pacchetto dal solo successo sul computer di sviluppo.

P04 valuterà PDF/OCR, Office, archivi, DICOM e accesso ai volumi.
I casi non coperti devono mantenere stato pendente o aprire G2;
non diventano facoltativi senza una decisione esplicita.

L'adattatore volumi Linux usa `rustix` incluso nel binario e il comando
`findmnt` fornito da util-linux per leggere mount, filesystem e UUID. `findmnt`
può mancare solo se non sono richiesti UUID globale ed exFAT; la misura dello
spazio continua a usare l'API filesystem. L'adattatore è in sola lettura e
richiede una directory target esistente. La verifica su questo host non
qualifica supporti USB reali; la matrice Windows/macOS è ancora da realizzare.

L'adattatore Windows usa `windows-sys` per le API di `kernel32.dll`, senza
eseguibili esterni; le chiamate FFI sono isolate in `sanikey-windows-volume`.
Legge il Volume GUID path, il filesystem e lo spazio disponibile senza scrivere
sul target. L'adattatore non è stato compilato o eseguito su Windows in questa
sessione e richiede qualifica su un host reale o VM Windows.

## Aree locali del checkout per lo sviluppo

Questa sezione riguarda chi sviluppa dal repository. Le directory
local-data, patients, generated, config, exports, logs,
.artifacts, target e dist sono ignorate. Nessun dato sanitario va inserito
nei contenuti pubblici.
Usare dati sintetici anche in screenshot, documenti dimostrativi e CI.

- local-data/reference/: checkout di controllo e dati privati di sviluppo.
- .artifacts/migration/: evidenze durevoli locali, escluse da Git.
- docs/migration/verification/: sole ricevute pubblicabili e prive di dati privati.
- config/: impostazioni locali; nessun percorso personale negli esempi pubblici.

## Modificare configurazione e metadati dal desktop

### Percorso GUI

La build calcola al primo utilizzo un limite di worker pari all'80% dei
processori logici disponibili al processo, arrotondato per difetto; con un
solo processore usa un worker. Il limite viene riutilizzato per la durata del
processo e non riserva una CPU in modo esclusivo. Alcuni strumenti esterni
possono gestire autonomamente altri thread. Gli archivi ZIP e TAR.XZ possono
riutilizzare lo staging locale dopo la verifica delle impronte; gli altri
formati vengono estratti nuovamente. La cache è locale e le impronte rilevano
modifiche accidentali, ma non autenticano dati e metadati modificati insieme.

La navigazione separa preparazione dei dati e configurazione dagli interventi
che producono risultati. Il percorso è:

1. **Configurazione** — aprire o creare il profilo, scegliere le persone e
   selezionare, creare o modificare i file di configurazione e i metadati.
   Questa sezione prepara gli input senza avviare l'elaborazione.
2. **Elaborazione** — aggiornare le osservazioni e rilevare i conflitti,
   registrare le eventuali esclusioni, completare il preflight obbligatorio,
   rivedere facoltativamente i riferimenti AIFA e avviare la build incrementale.
   La schermata evidenzia il preflight come prerequisito della build e indica
   i prerequisiti non soddisfatti.
3. **Chiavetta** — preparare e validare l'immagine, scegliere la strategia di
   copia, selezionare il volume e copiare/verificare il risultato.
4. **Aiuto** — usare le schede separate **Guida**, **Traccia**,
   **Preferenze** e **Informazioni**.

Le sezioni costituiscono un percorso riconoscibile dall'impostazione degli
input alla copia verificata; le azioni successive indicano i prerequisiti
mancanti e permettono di tornare alla sezione che li soddisfa. La verifica
visiva nativa resta da completare.

## Comportamento GUI attuale

La scheda **Preferenze** permette di scegliere lingua,
colori, carattere, dimensioni e editor iniziale. Le preferenze sono personali e
separate dai profili; su Linux sono salvate in `sanikey/settings.toml` sotto
`XDG_CONFIG_HOME`, oppure sotto la directory di configurazione dell'utente.
Su Windows si trovano in `%APPDATA%\sanikey\settings.toml` (oppure sotto
`%USERPROFILE%\AppData\Roaming` se `APPDATA` non è disponibile); su macOS in
`~/Library/Application Support/sanikey/settings.toml`.
Colori e caratteri sono visibili in anteprima; «Applica» attiva anche la lingua
senza salvare, mentre «Salva impostazioni GUI» conserva le preferenze.
«Ripristino default» ripristina i valori predefiniti senza salvarli.
I colori degli sfondi delle schermate e dei campi sono indipendenti. Il
supporto bidirezionale per arabo e testo misto include la modifica e la
selezione; le verifiche automatiche coprono anche IME e accessibilità in
memoria. Le prove con IME e lettori di schermo nativi restano da eseguire.
Il selettore dei caratteri identifica ogni faccia con famiglia, file e indice;
salva il percorso e l'indice, così distingue più facce nella stessa raccolta
TTC/OTC. Con fontconfig, `fc-list` fornisce l'elenco delle facce installate.
Se non è disponibile, SaniKey-ng esamina a profondità limitata le directory
convenzionali e propone la prima faccia dei file TTF, OTF, TTC e OTC regolari,
senza seguire link simbolici. Il selettore dell'editor esterno elenca gli
eseguibili nelle directory di sistema e permette anche l'inserimento manuale.
La guida completa si apre dalla scheda **Guida** in una finestra indipendente e
non richiede una connessione.

L'editor esterno riceve una bozza temporanea privata, non il file attivo.
Dopo aver salvato nell'editor, usare «Importa modifiche dall'editor», quindi
verificare la bozza e usare «Applica» per aggiornare il file attivo. Chiudere
la sessione esterna elimina la bozza temporanea senza chiudere l'editor.

La strategia USB `copy_strategy` accetta `portable` (copia portabile dei file)
oppure `rsync-preferred` (usa rsync quando disponibile). Un profilo che usa
un valore diverso deve essere aggiornato esplicitamente dall'utilizzatore;
il programma non modifica automaticamente il profilo.

Per rivedere i riferimenti AIFA, selezionare le persone, completare il
preflight e aprire la scheda «AIFA». «Rivedi riferimenti AIFA» carica i
farmaci; per ciascuno si può cercare per nome e principio attivo o inserire
una ricerca manuale. Selezionare un candidato esatto o da rivedere e premere
«Conferma candidato e verifica FI/RCP». SaniKey-ng interroga il servizio AIFA e
verifica entrambi i documenti prima di salvare il riferimento. È disponibile
anche la scelta esplicita di stato non AIFA. La ricerca manuale del desktop
mostra i candidati classificati esatti o plausibili, non tutti i risultati
grezzi restituiti dal servizio. Se la verifica FI/RCP fallisce, il riferimento
non viene salvato: l'errore è mostrato presso il farmaco interessato e nel
messaggio generale dell'interfaccia. Se solo alcune richieste della ricerca
riescono, i risultati disponibili restano consultabili e l'interfaccia segnala
che sono parziali, con i dettagli degli errori ricevuti.

Se la build segnala un conflitto fra un punto curato e quello importato,
aprire «Osservazioni» e premere «Rileva conflitti osservazioni». Per procedere
escludendo un punto, selezionare esplicitamente «Escludi il punto» per la
persona interessata e ripetere il preflight prima della build. La scelta vale
solo nella sessione corrente: il punto scelto viene escluso dalle serie di
osservazioni della build, ma la stessa misura può essere presente in punti
derivati, documenti originali e report di estrazione. La scelta non modifica i
file curati o importati; cambiare selezione o contesto invalida i risultati
precedenti. Se i dati cambiano, riesaminare i conflitti e ripetere la scelta.

La correzione della conversione delle celle temporali XLS e XLSX agisce sulle nuove
importazioni: per sostituire un output generato prima della correzione occorre
importare di nuovo le osservazioni. L'importazione può sovrascrivere gli
output generati e richiede un preflight riuscito nella GUI; le scelte di
esclusione vengono azzerate. Se il conflitto persiste, confrontare le due
versioni e risolverlo o scegliere nuovamente l'esclusione: la nuova
importazione non garantisce da sola che la build riesca.

Aprire un profilo e la scheda «Configurazione», scegliere la persona o «Tutti»
per i file condivisi, selezionare il file e aprirlo. Il selettore distingue profilo, dizionari e alias,
regole dei parametri, metadati della persona, punti delle osservazioni e file
d'importazione. Per correggere un profilo non caricabile, aprire comunque la
scheda e usare l'editor del profilo.

Il modulo guidato e «TOML avanzato» mostrano la validazione durante la
modifica. «Salva bozza privata» conserva anche testo incompleto o non valido
senza modificare il file attivo; «Ripristina bozza» lo riapre. «Applica»
richiede sintassi e controlli validi, verifica il contesto dei file collegati
e ricarica il profilo. Se un file è cambiato esternamente, ricaricare la base
conserva la bozza ma non unisce automaticamente le modifiche: confrontarle
prima di applicare. Le bozze salvate restano finché non vengono scartate.

I file di stato e gli output importati sono generati: una successiva
importazione può sovrascriverli. Il controllo leggero durante la modifica non
rilegge né ricalcola tutte le sorgenti; «Applica» esegue anche le verifiche di
attualità richieste. Se mancano cartelle, il pannello offre la creazione delle
directory necessarie. Le protezioni dei permessi e i limiti di concorrenza
sono descritti nel registro di migrazione.

La ripresa della seduta conserva uno snapshot locale privato solo su sistemi
Unix, con directory e file riservati all'utente. Su Windows il salvataggio e la
ripresa della seduta sono disabilitati finché non sarà verificata una ACL
privata: la protezione Unix non si applica su Windows. La funzione non è stata
qualificata su sistemi operativi diversi da Linux.

La copia USB richiede accesso cooperativo: durante l'operazione nessun altro
processo deve modificare il volume. I controlli e la sostituzione atomica non
garantiscono la conservazione dei file estranei contro sostituzioni concorrenti
non cooperative. Interrompere l'uso del volume da parte di altri programmi
prima di avviare la copia.

Anche la build richiede accesso cooperativo ai propri input. Durante
l'operazione non modificare il profilo, i documenti, i dizionari, i parametri o
l'immagine di sfondo configurata. SaniKey-ng controlla le impronte prima e dopo
ogni build e scarta il risultato quando rileva una modifica; questi controlli
non rilevano una modifica ripristinata prima del controllo finale.

## Log diagnostici in corso di implementazione

Il logging è disattivato per default. La CLI accetta opzioni prima del
comando, per esempio `sanikey --log-level events info`. I livelli `diagnostic`
e `trace` richiedono anche `--confirm-sensitive-logging`: possono contenere
dati sanitari, percorsi e altri dati privati, incluso testo non classificabile.
I segreti identificati sono esclusi; un segreto inserito in un campo generico
non è distinguibile con certezza da altri dati.

In Traccia, gli argomenti CLI sono redatti quando il nome dell'opzione o della
chiave identifica un segreto noto; sono gestite sia le assegnazioni
(`--api-key=...`) sia il valore nel token successivo (`--api-key ...`). Gli
eventuali output o errori che ripetono questi valori vengono redatti usando gli
argomenti della chiamata. Un valore senza un indicatore riconoscibile, o non
collegabile agli argomenti osservati, non può essere identificato
automaticamente: il consenso richiesto per Traccia si applica anche a tale
limite.

Quando il valore di un'assegnazione testuale redatta contiene spazi o una
sequenza `\\n`, non è sempre
possibile distinguere il contenuto del segreto dal contesto successivo o da
una riga escapata. La redazione può quindi omettere anche contesto e aggiunge
`[context_may_be_omitted]` nel log; questa segnalazione non indica che il
contesto sia sicuramente stato perso.

Nel testo e nei percorsi tracciati, l'userinfo di URL riconoscibili, per
esempio `https://utente:password@host`, viene omesso; la stessa regola copre
gli slash escapati nel testo JSON e l'userinfo percent-encoded. Il valore usato
dall'applicazione e il testo mostrato restano invariati. Non sono identificabili
automaticamente credenziali prive di una struttura o chiave riconoscibile.
Le chiavi dei parametri URL riconosciute come segrete vengono classificate
anche quando contengono percent-encoding; il loro valore viene oscurato.

Nella CLI, parsing delle opzioni di registrazione, verifica del consenso e
apertura della sessione sono bootstrap precedenti al contesto di log. Gli
errori di sintassi delle opzioni terminano senza creare un log; se la directory
o la sessione non possono essere aperte, il comando prosegue senza registrazione
e segnala su stderr che il log è incompleto. Queste operazioni iniziali non
hanno span autonome e non possono essere ricostruite dal log della sessione.

Nella scheda «Traccia», la sezione «Registrazione log per questa sessione» permette di
selezionare il livello, visualizzare cartella e file attivo e disattivare il
log. Diagnostica e Traccia richiedono la conferma della registrazione di
contenuti privati. L'attivazione riguarda solo la sessione corrente; le azioni
precedenti non possono essere ricostruite. Durante un'operazione in corso non
è possibile cambiare o disattivare la registrazione.

Il desktop può anche iniziare la registrazione all'avvio, per esempio con
`sanikey-desktop --log-level trace --confirm-sensitive-logging`. L'opzione
`--log-dir <directory>` sceglie la cartella e `--help` elenca le opzioni.
Le stesse opzioni sono disponibili con `cargo run -p sanikey-desktop --` dal
checkout di sviluppo. Se le opzioni non sono valide, o manca il consenso,
il processo termina senza aprire la finestra; se la sessione richiesta non
può essere creata, segnala l'errore e termina. Il parsing e la creazione della
sessione avvengono prima che la sessione stessa sia attiva e non producono
span autonome nel log appena creato. Dalla finestra si può poi modificare o
disattivare il livello nella sezione «Registrazione».

La diagnostica registra un record `content_omitted` per ogni apertura di un
picker nativo del sistema (profilo, destinazione USB o campo cartella), perché
il testo interno di queste finestre non è osservabile dalla GUI SaniKey-ng. Il
record indica solo la categoria del picker e il motivo tecnico, senza percorso
selezionato o altri dati privati. Il livello `events` non registra questo
dettaglio. Un errore di scrittura attiva l'avviso di registrazione incompleta.

Le tracce e gli eventi sono **incompleti** durante l'implementazione. Ogni
sessione scrive un record `coverage` con questo stato; l'inventario sintattico
è ottenibile con `cargo xtask log-inventory` dal checkout di sviluppo. Le
invocazioni di macro e le chiamate esterne richiedono verifiche separate.

La registrazione usa un writer dedicato e una coda limitata a 256 record.
Quando la coda è piena il produttore attende, senza scartare silenziosamente
record. Il writer scarica il buffer periodicamente e durante la chiusura;
gli errori di scrittura vengono segnalati come registrazione incompleta.
La chiusura esplicita attende il drenaggio e restituisce gli errori; l'abbandono
senza chiusura non può garantire la segnalazione del flush finale. Un arresto
improvviso può perdere record in coda o nella cache del sistema operativo:
il flush non equivale a una sincronizzazione fisica del supporto.

Non è ancora dimostrato che il writer risolva il problema di reattività né che
il costo dipenda soltanto dall'I/O: latenza della GUI, produzione dei record e
rendering richiedono misure comparative con dati sintetici.

Ogni riga JSON contiene un numero `sequence` crescente assegnato alla scrittura;
con thread concorrenti i timestamp di creazione possono risultare fuori ordine.
Un `parent_call_id` propagato a un worker indica causalità: la chiamata padre
può essere terminata prima dell'inizio della chiamata nel worker. Il log non
può chiudersi finché i collegamenti ai worker restano attivi.

La directory predefinita non dipende dalla directory corrente: su Linux è
`$XDG_STATE_HOME/sanikey/logs`, oppure `.local/state/sanikey/logs` sotto la
directory home dell'utente se
`XDG_STATE_HOME` è assente, vuota o relativa; su macOS è
`Library/Logs/sanikey/logs` sotto la directory home; su Windows è
`%LOCALAPPDATA%\sanikey\logs`.
La CLI consente una directory diversa con `--log-dir`: sceglierla fuori dalle
aree esportate e dalle directory versionate. Ogni sessione crea un file nuovo
`*.sanikey-log.jsonl`, che il repository ignora anche fuori da `logs/`.
La Traccia può crescere molto con testi e dati binari rappresentabili: verificare
lo spazio disponibile nella directory scelta prima di sessioni estese. La
[misura sintetica](migration/verification/2026-11-29-log-build-measure.md)
mostra un solo caso e non predice la dimensione delle altre sessioni.

Su Unix la creazione richiede permessi 0700 per nuove directory e 0600 per
nuovi file, ulteriormente limitati dalla umask. Una directory finale già
esistente viene rifiutata se è un link simbolico o è scrivibile da gruppo o
altri; i suoi permessi non vengono modificati. Le directory più aperte in sola
lettura possono comunque rendere visibili i nomi dei file. Il file viene creato
rispetto alla directory aperta e verificata, anche se il percorso viene sostituito
in seguito. Su Windows valgono le ACL
ereditate e la loro protezione deve essere verificata separatamente. Non è
prevista cancellazione automatica: conservare, condividere ed eliminare i log
come dati privati. Errori di creazione e scrittura sono segnalati; un log
interrotto non deve essere considerato completo. Le prove su Windows e macOS
restano da eseguire.
Se si chiude la GUI con un worker ancora attivo, viene richiesto l'annullamento
e il log riceve `shutdown_pending`. Dopo dieci secondi si può continuare ad
attendere oppure chiudere comunque: in quest'ultimo caso il log riceve
`shutdown_incomplete` e non riceve `finished`. Se la scrittura del marker
fallisce, la GUI mostra l'errore e richiede una seconda conferma per uscire
senza aggiornare il file. La chiusura forzata non garantisce che il worker
abbia completato i propri artefatti.

Le directory temporanee della sessione non sono adatte a conservare report o
altre informazioni che devono essere mantenute nel tempo.

## Qualificazione dei pacchetti per la distribuzione

Verificare fuori dal checkout: assenza di Git e Python, PATH ridotto,
percorsi Unicode, cartelle senza permessi di scrittura, rete assente,
convertitori assenti e rimozione del supporto USB.
Verificare installazione, aggiornamento e ritorno alla versione precedente.
Firma e notarizzazione richiedono credenziali dedicate e non possono essere
dichiarate completate senza evidenze.
