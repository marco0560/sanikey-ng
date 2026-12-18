# Distribuzione e dati locali

## Obiettivi

Pacchetti separati per Windows, Linux e macOS, costruiti e provati su ciascuna
piattaforma. OS minimi e architetture saranno fissati con le prove P04 e P12.
P03.04 ha provato la sola CLI minima su Linux in un'installazione temporanea;
nessun pacchetto di prodotto è disponibile.

## Proposta per versioni scaricabili

Un workflow GitHub Actions potrebbe compilare su runner ospitati Linux,
Windows e macOS, raccogliere i pacchetti e le rispettive impronte SHA-256 e
allegarli a una release associata a un tag. La compilazione userebbe la
toolchain installata sui runner, senza richiederla sui computer degli utenti.
Le release preliminari potrebbero essere distinte dalle versioni stabili.
Prima dell'attivazione occorre scegliere architetture e sistemi minimi,
contenuto e dipendenze dei pacchetti, firma e notarizzazione, e verificare
installazione e funzionamento su sistemi puliti. Una build riuscita non
qualifica le funzionalità sulle piattaforme interessate. Questa è una
proposta: il workflow di pubblicazione non è ancora implementato né attivato.
GitHub documenta i [runner ospitati](https://docs.github.com/en/actions/reference/runners/github-hosted-runners).

## Integrazione desktop KDE su Wayland

Il desktop assegna alla finestra l'application ID `org.sanikey.SaniKey` e
incorpora `crates/sanikey-desktop/assets/sanikey-icon.png`. Il file
`packaging/linux/org.sanikey.SaniKey.desktop` usa lo stesso ID come nome file
e dichiara l'icona `org.sanikey.SaniKey`. Su Wayland, Plasma associa
l'application ID al file `.desktop` per raggruppare la finestra e mostrare
l'icona. L'icona della finestra da sola non basta.

Lo script installa binario, voce desktop e icona in `/usr/local`, sostituendo
eventuali versioni SaniKey già presenti in quei percorsi. Richiede Cargo e la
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
avviare SaniKey dal menu applicazioni di
Plasma, verificare l'icona e il raggruppamento nella taskbar e, se desiderato,
fissare l'applicazione. Chiudere prima eventuali istanze avviate dal checkout:
un processo già aperto non acquisisce retroattivamente l'application ID.
`desktop-file-validate packaging/linux/org.sanikey.SaniKey.desktop` controlla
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

## Aree locali

Le directory local-data, patients, generated, config, exports, logs,
.artifacts, target e dist sono ignorate. Nessun dato sanitario va inserito
nei contenuti pubblici.
Usare dati sintetici anche in screenshot, documenti dimostrativi e CI.

- local-data/reference/: checkout di controllo e dati privati di sviluppo.
- .artifacts/migration/: evidenze durevoli locali, escluse da Git.
- docs/migration/verification/: sole ricevute pubblicabili e prive di dati privati.
- config/: impostazioni locali; nessun percorso personale negli esempi pubblici.

## Modificare configurazione e metadati dal desktop

Nella scheda Aiuto, la configurazione della GUI permette di scegliere lingua,
colori, carattere, dimensioni e editor iniziale. Le preferenze sono personali e
separate dai profili; su Linux sono salvate in `sanikey/settings.toml` sotto
`XDG_CONFIG_HOME`, oppure sotto la directory di configurazione dell'utente.
«Configurazione» apre una finestra dedicata: colori e caratteri sono visibili
in anteprima mentre è aperta; «Salva impostazioni GUI» li conserva e applica
la lingua. I colori degli sfondi delle schermate e dei campi sono indipendenti.
Il selettore dei caratteri identifica ogni faccia con famiglia, file e indice;
salva il percorso e l'indice, così distingue più facce nella stessa raccolta
TTC/OTC. Con fontconfig, `fc-list` fornisce l'elenco delle facce installate.
Se non è disponibile, SaniKey esamina a profondità limitata le directory
convenzionali e propone la prima faccia dei file TTF, OTF, TTC e OTC regolari,
senza seguire link simbolici. Il selettore dell'editor esterno elenca gli
eseguibili nelle directory di sistema e permette anche l'inserimento manuale.
La guida completa si apre dalla stessa scheda in una finestra indipendente e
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
«Conferma candidato e verifica FI/RCP». SaniKey interroga il servizio AIFA e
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

Aprire un profilo, scegliere la persona e la scheda «Configurazione», poi
selezionare il file. Il selettore distingue profilo, dizionari e alias,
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

Nella GUI la sezione «Registrazione log per questa sessione» permette di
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
il testo interno di queste finestre non è osservabile dalla GUI SaniKey. Il
record indica solo la categoria del picker e il motivo tecnico, senza percorso
selezionato o altri dati privati. Il livello `events` non registra questo
dettaglio. Un errore di scrittura attiva l'avviso di registrazione incompleta.

Le tracce e gli eventi sono **incompleti** durante l'implementazione. Ogni
sessione scrive un record `coverage` con questo stato; l'inventario sintattico
è ottenibile con `cargo xtask log-inventory` dal checkout di sviluppo. Le
invocazioni di macro e le chiamate esterne richiedono verifiche separate.

Per migliorare la reattività con Traccia completa si propone prima una misura
con dati sintetici, confrontando latenza della GUI, volume di record e tempo
di scrittura con registrazione disattivata, diagnostica e traccia. La scrittura
attuale serializza e scarica ogni record sotto un lock; un possibile intervento
è un writer dedicato con buffer limitato, mantenendo ordine, protezione dei
dati, rilevazione degli errori e chiusura esplicita. Saturazione del buffer,
arresto improvviso e perdita di record richiedono una politica esplicita e
test prima dell'adozione. Non è ancora dimostrato che questa modifica risolva
il problema né che il costo dipenda soltanto dall'I/O: anche la produzione dei
record e il rendering devono essere misurati.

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

Le directory temporanee della sessione sono quelle previste dalle istruzioni
globali del manutentore. Non usarle per baseline, report o evidenze da conservare.

## Qualificazione dei pacchetti

Verificare fuori dal checkout: assenza di Git e Python, PATH ridotto,
percorsi Unicode, cartelle senza permessi di scrittura, rete assente,
convertitori assenti e rimozione del supporto USB.
Verificare installazione, aggiornamento e ritorno alla versione precedente.
Firma e notarizzazione richiedono credenziali dedicate e non possono essere
dichiarate completate senza evidenze.

## Stato della baseline Python

Il commit di riferimento è locale al momento del bootstrap.
La sua pubblicazione sul repository Python non è stata eseguita né autorizzata
implicitamente dalla pubblicazione di sanikey-ng.
P01.03 deve verificare la recuperabilità e registrare l'eventuale richiesta
specifica per pubblicare una ref immutabile prima di usarla nella CI remota.
