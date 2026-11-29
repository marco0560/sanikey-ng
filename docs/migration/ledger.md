# Registro di avanzamento

## Ripresa del Trace e prova manuale — 2026-11-29

Il lotto in corso aggiunge span ai confini CLI, DICOM, estrattori esterni e
copia USB, e riduce alcune riclassificazioni del testo GUI e degli argomenti
CLI. I test sintetici relativi sono distinti dalla qualifica operativa. La
[procedura manuale del Trace](verification/2026-11-29-procedura-trace-manuale.md)
descrive la prova GUI e CLI con dati sintetici: la parte GUI resta da eseguire.
Il comando CLI `info` della procedura è stato eseguito con un log sintetico;
non qualifica gli altri flussi. La prova GUI/USB fisica resta separata e non
è stata eseguita. La tracciatura e la verifica per tutte le funzioni non sono
ancora dimostrate; restano esplicite le omissioni quando la provenienza delle
celle non è disponibile e le qualifiche Windows/macOS.
La propagazione dei tag è migliorata nei punti indicati, ma non è ancora
generale: alcune proiezioni continuano a redigere testo o strutture ai confini
delle funzioni. I precedenti tempi di Trace non misurano questo lotto.
L'inventario dopo il lotto conta 134 `covered`, 15 `exception` e 4.191
`unreviewed`: include macro, closure e piattaforme non Linux e non è una
percentuale di copertura. Otto revisioni CLI sono collegate al test aggregato
che confronta esplicitamente i rispettivi ingressi e risultati; gli altri
interventi non sono stati promossi automaticamente a `covered`.
Le prove mirate comprendono 61 test CLI, i casi sintetici di generazione DICOM,
le prove di estrattori simulati e copia USB su directory temporanee, e i test
del modulo osservazioni. Non dimostrano il comportamento dei programmi
esterni reali, di una chiavetta fisica o dei flussi non esercitati. La prova
di interoperabilità DICOM con pydicom è stata saltata perché il relativo
interprete di test non era configurato.
`cargo xtask check` è passato dopo una correzione Clippy e il ripristino del
conteggio di righe nella proiezione SQLite, verificato dal test mirato. Il
superamento del gate non equivale a copertura completa del Trace.
L'audit Codira ha individuato dieci elementi senza documentazione, corretti
in un lotto; dopo la reindicizzazione l'audit restituisce `no_matches` per
305 file supportati. La completezza sull'intero repository non è stabilita:
12 asset non hanno un analyzer e gli embedding sono stati lasciati pendenti.

## Identificatori opachi dell'inventario Trace — 2026-11-29

Su richiesta del manutentore, l'inventario non usa più impronte dei file per
identificare le voci o invalidare le prove. Il registro degli ID e le modalità
di aggiornamento sono descritti nel [piano di verifica](../process/piano-verifica-log-aggregata.md).
La conversione ha mantenuto i 4.241 elementi e gli stati precedenti: 126
`covered`, 15 `exception` e 4.100 `unreviewed`; i 630 record storici restano
separati. Una seconda esecuzione dello script non assegna ID aggiuntivi. Questi
stati non attestano una nuova esecuzione dei test citati né completano il Trace.
Il goal resta sospeso e le prove operative GUI e USB restano da eseguire.
`cargo test -p xtask --offline` passa con 20 test; `cargo xtask check` passa
dopo la correzione di una segnalazione Clippy nel primo tentativo.

## Sospensione del goal e commit parziale — 2026-11-29

Su richiesta del manutentore il goal è sospeso e lo stato corrente è salvato
nel commit che contiene questa voce. Il Trace resta incompleto: l'inventario
valido riporta 126 `covered`, 15 `exception` e 4.100 `unreviewed`, incluse
macro, closure e piattaforme non Linux. Non sono percentuali. Non è stata
completata la verifica individuale né un audit Codira finale dopo le ultime
modifiche. Il più recente `cargo xtask check` superato precede queste ultime
modifiche e non le qualifica; i test pertinenti eseguiti successivamente sono
registrati nel lotto sottostante. Il commit è parziale e non chiude il piano.

Il quarto commit funzionale Linux è `7aae6e2`. Le prove con GUI nativa e USB
fisica restano **da eseguire** secondo la [procedura operativa](verification/2026-11-29-procedura-gui-usb-linux.md):
averla documentata non equivale a eseguirla. Non è stato fatto push. Il
contatore del goal alla sospensione indicava 9.766.956 token; il consumo non
dimostra avanzamento funzionale o copertura. Alla ripresa: verificare lo stato
del worktree e dell'inventario, proseguire soltanto su richiesta, completare le
prove mancanti e poi eseguire gate e audit finali.

## Lotto trace Linux in corso — 2026-11-29

La GUI usa lo stesso testo classificato per cattura e barra di progresso; una
prova sintetica confronta testo renderizzato e log su più frame, inclusi
cambiamenti e rimozione di un avviso. I confini dei comandi CLI tracciano
argomenti e risultati rappresentabili, con omissioni esplicite delle callback;
una prova batch verifica i percorsi descritti nella
[ricevuta CLI e GUI](verification/2026-11-29-log-cli-gui.md). Il modulo degli
snapshot di integrità registra le span di funzione e dichiara le omissioni dei
byte: [ricevuta e limiti](verification/2026-11-29-log-integrity.md).
La traversata delle esclusioni dell'inventario registra filtri e risultati;
11 test mirati passano, inclusi percorsi annidati e isolamento di Eventi.
La riconciliazione dei layout delle osservazioni e i merge di serie e punti
hanno ora span Trace con errori redatti; `cargo test -p sanikey-core
metadata::tests::tracing` è passato con sette test sintetici, incluse
divergenze e conflitto di punti. Non prova tutte le combinazioni dei layout.
Un batch desktop verifica anche i payload di eventi worker sintetici; non
dimostra le operazioni interne dei worker o dei servizi esterni.
L'estrazione testuale è descritta nella
[ricevuta dedicata](verification/2026-11-29-log-text-extraction.md): un batch
aggiuntivo verifica rotte HTML, Office e XLSX su fixture sintetiche.
Una [misura su build sintetica](verification/2026-11-29-log-build-measure.md)
registra tempi e dimensioni per i quattro livelli; con la stessa sorgente,
il confronto SQLite tra logging spento e Trace non rileva differenze
significative. È una sola esecuzione per livello, non un benchmark statistico.
Il test di integrazione `trace_parameter_discovery` è passato con due prove:
la seconda verifica cinque parser su fixture sintetiche, le span correlate e
un errore di validazione; non estende la copertura ad altri input.
Codira index e audit non hanno segnalato documentazione mancante nei file
supportati; 12 asset non hanno analyzer. L'indicizzazione ha emesso un
`ResourceWarning` relativo a una connessione SQLite, senza errori di analisi.
La [riconciliazione dell'inventario](../process/verification/2026-11-29-log-inventory-reconciliation.md)
conserva separatamente 158 revisioni storiche invalidate dagli hash correnti;
lo snapshot conta 3.402 voci `unreviewed`, comprese closure e macro, e non
costituisce una percentuale di copertura. Le funzioni dei cinque file di
produzione modificati restano da rivalutare individualmente.
Una successiva [riconciliazione](../process/verification/2026-11-29-log-inventory-reconciliation-final.md)
ha conservato una nuova revisione storica con evidenza cambiata; la prova ZIP
è stata rieseguita e associata all'hash aggiornato. Le attestazioni CLI e
parametri successive descrivono solo i casi osservati. La copertura complessiva
del piano Trace rimane da verificare.
Una rilevazione intermedia di `cargo xtask log-inventory` riporta 3.923 voci: 468 `covered`, 19
`exception` e 3.436 `unreviewed`, incluse macro e closure. La
[proposta per il bootstrap del logger](../process/verification/2026-11-29-log-inventory-logger-bootstrap-proposal.md)
individua dodici possibili eccezioni, ancora da valutare: non sono state
applicate al manifest. Proseguire dai flussi e dalle voci non revisionati,
senza dedurre copertura dai conteggi o dalle sole span presenti.
La [rilevazione successiva](../process/verification/2026-11-29-log-inventory-reconciliation-post-cli.md),
dopo gli ultimi cambiamenti sorgente, conta 4.000 voci: 448 `covered`, 19
`exception` e 3.533 `unreviewed`. I conteggi restano sintattici e includono
closure e macro; gli stati descrivono esclusivamente le prove collegate.
Un'ulteriore [riconciliazione](../process/verification/2026-11-29-log-inventory-reconciliation-final.md)
conta 4.068 voci, di cui 431 `covered`, 19 `exception` e 3.618 `unreviewed`;
196 record storici sono conservati. La ricevuta finale ha sostituito un testo
precedente non committato senza conservarne una copia: i record e i metadati
dei batch restano nell'archivio, mentre il testo sostituito non è disponibile.

Il primo tentativo di gate di questo lotto si è fermato su un test sintetico
di integrity con un'asserzione errata; corretto, il test mirato passa. Un
successivo tentativo si è fermato su una closure ridondante segnalata da
Clippy nella CLI, poi corretta. Il test esistente LibreOffice simulato ha
fallito una volta nella suite di estrazione; isolato e nella successiva suite
mirata è passato, causa non accertata. La procedura operativa GUI è stata
corretta: il pulsante importazione è disponibile dopo il preflight.
Un ulteriore gate ha rilevato `serde_json` disponibile solo nei test desktop e
un'inizializzazione della fixture respinta da Clippy; corrette le proiezioni e
la fixture, `cargo check` desktop, Clippy mirato e test mirato sono passati.
La successiva esecuzione di `cargo xtask check` con Rust 1.99.1 è passata:
457 test core, tre ignorati, 49 CLI e 75 desktop, oltre agli altri controlli
previsti dal gate. Questo esito non chiude le revisioni Trace pendenti.

Nella continuazione una revisione ha riprodotto con fixture sintetica una
fuga nel Trace di valori segreti passati come `--api-key VALORE`: i token
venivano redatti separatamente. La redazione CLI ora riconosce anche coppie
opzione-valore e valori ripetuti negli errori; `cargo test --offline -p
sanikey-cli` è passato con 53 test. Un segreto senza indicatore riconoscibile
non è identificabile con certezza. Le span CLI includono anche interazione
AIFA e decisioni sui percorsi USB; la suite usa pseudo-terminale e directory
sintetici, non servizio AIFA o USB fisica. La misura e la revisione hanno
inoltre individuato copie e proiezioni eseguite senza Trace in integrità,
estrazione e desktop: le copie ora sono limitate al percorso Trace, con test
mirati passati. Queste modifiche successive al gate richiedono un nuovo gate
al termine del lotto.
Il gate successivo ha superato formattazione, Clippy, test e smoke test ma si
è fermato sul controllo di pubblicabilità per un percorso personale nella
ricevuta di riconciliazione; il percorso è stato sostituito e il controllo
specifico è passato prima della riesecuzione del gate.
La riesecuzione di `cargo xtask check` è passata: 458 test core, tre ignorati,
53 CLI, 75 desktop, build, Clippy, doctest e controlli documentali. Le prove
di integrazione mirate e il gate non sostituiscono le revisioni Trace pendenti.
Prossimo lavoro: verificare per flusso i confini e i casi non ancora provati,
incluso il bootstrap del logger, e associare evidenze individuali solo dopo
revisione. Il commit unico Trace non è stato ancora creato.

Una nuova build sintetica Trace ha prodotto 1.073 coppie di ingressi/uscite
senza errori di correlazione rilevati; il confronto SQLite sulla stessa sorgente
è passato. La [misura](verification/2026-11-29-log-build-measure.md) precisa
che si tratta di una sola fixture e non certifica la copertura delle chiamate.
Una revisione privacy ha poi riprodotto una fuga di credenziali sintetiche nel
testo e nei percorsi contenenti URL con userinfo; la redazione centrale è stata
corretta e la riproduzione CLI→core non mostra più il marker sintetico. I test
mirati includono URL con percent-encoding, slash escapati e percorsi Unix non
UTF-8; [evidenza e limiti](verification/2026-11-29-log-url-userinfo.md).
Sono stati strumentati apertura, transazione, schema, commit e le operazioni
SQL parametrizzate di documenti, testo, FTS, metadata e DICOM, inclusi i
binding rappresentabili. La [ricevuta SQLite](verification/2026-11-29-log-sqlite-boundary.md)
descrive la prova batch e i limiti; `cargo test -p sanikey-core --lib
database::tests -- --quiet` è passato con sei test. Il runtime interno SQLite
non è osservato e gli errori di apertura/transazione/commit non sono stati
forzati dalla fixture.
La freshness delle osservazioni registra anche il percorso dei documenti
sorgente, verificato con una fixture separata ai livelli Trace ed Eventi. Le
operazioni CLI di estrazione e preflight, la cache e il ciclo della directory
temporanea hanno span proprie: il batch `build::tests` è passato con 19 test,
inclusi errori di operazione e cleanup. Non sono simulati errore dell'orologio,
creazione della directory fallita o panic della callback.
Le chiamate esterne per listing delle immagini disco e per validazione/listing
7z e RAR sono osservate con argv, esiti e stream disponibili. I batch usano
processi sintetici, verificano anche il fallback e preservano le redirezioni
originali; non qualificano i programmi reali. Dettagli e omissioni nelle
ricevute [immagini disco](verification/2026-11-29-log-disk-image-listing.md)
e [7z/RAR](verification/2026-11-29-log-7z-rar-processes.md).
Il gate `cargo xtask check` dopo queste modifiche è passato con Rust 1.99.1:
464 test core, tre ignorati, 54 CLI, 75 desktop e controlli di build, Clippy,
doctest e documentazione. La verifica resta circoscritta ai casi eseguiti.

Un'ulteriore revisione ha riprodotto un valore segreto sintetico in una query
URL con chiave percent-encoded; la classificazione centrale ora decodifica la
chiave prima di redigere il valore. Il test mirato e la riproduzione CLI→core
sono passati; la [ricevuta](verification/2026-11-29-log-url-userinfo.md)
delimita i casi coperti. Il nuovo test aggregato CLI confronta build e log dei
quattro livelli. La [riconciliazione successiva](../process/verification/2026-11-29-log-inventory-after-rsync.md)
mantiene 196 revisioni storiche e riporta 4.073 voci, di cui 3.623
`unreviewed`, incluse macro e closure. Nessuna copertura è stata trasferita ai
nuovi hash. Il commit Trace e la verifica aggregata completa restano pendenti.
Il successivo `cargo xtask check` è passato con Rust 1.99.1: 466 test core,
tre ignorati, 55 CLI, 75 desktop e controlli di build, Clippy, doctest e
documentazione. Il gate dimostra soltanto i casi effettivamente eseguiti.

Una successiva prova sintetica ha riprodotto una fuga nelle proiezioni della
mappa `findmnt` e nei risultati di ispezione: i valori restituiti al prodotto
sono rimasti invariati, mentre il Trace ora redige i segreti riconoscibili.
Il test iniziale ha riprodotto il difetto e la suite Linux volume è poi passata
con 22 test; [dettagli e tentativi](verification/2026-11-29-log-findmnt-secrets.md).
Sono state corrette anche due proiezioni DICOM per warning di copia e valori
dei tag: 34 test DICOM e l'integrazione Trace media sono passati con fixture
sintetiche, senza dati clinici né hardware. Questi cambiamenti successivi al
gate richiedono un nuovo gate al confine del lotto.

La classificazione delle colonne delle osservazioni è ora mantenuta durante
trasformazione dei punti e propagazione degli errori fino a CLI e GUI. I dati
ordinari restano registrabili; i segreti identificati sono esclusi anche da
ID e warning derivati e dal testo diagnostico, senza cambiare quello mostrato.
I test sintetici core, CLI e GUI coprono anche il cambio di stato e i livelli
Eventi, Diagnostica e Trace: [dettagli e limiti](verification/2026-11-29-log-observation-classification.md).
La suite CLI è passata con 56 test e quella desktop con 77; un primo `cargo
check` non-test ha rilevato la dipendenza `serde_json` dichiarata solo per
sviluppo, poi promossa a dipendenza ordinaria già presente nel lockfile e
verificata con `cargo check --locked`. Un primo test mirato della revisione
indipendente con `--exact` non qualificato ha selezionato zero casi; le tre
prove sono state poi rieseguite con successo.
L'audit Codira ha individuato 11 descrizioni Rust mancanti, aggiunte in un
unico lotto; dopo la reindicizzazione l'audit non rileva problemi nei file
analizzati. Restano 12 asset senza analyzer e un `ResourceWarning` SQLite
durante l'indicizzazione, senza errori di analisi. Il primo gate successivo si
è fermato su due segnalazioni Clippy in codice e test; entrambe corrette, il
controllo Clippy del workspace è passato prima della riesecuzione del gate.
La riesecuzione ha superato Clippy e i test, ma i doctest si sono fermati
perché `ring` non era disponibile in formato rlib; il comando isolato
`cargo test --doc -p sanikey-core --locked` è poi passato con due doctest.
La causa del fallimento precedente non è accertata.
La [riconciliazione aggiornata](../process/verification/2026-11-29-log-inventory-after-classified-errors.md)
archivia altre 168 revisioni invalidate senza trasferirne la copertura: lo
snapshot di quel momento conta 4.173 voci, di cui 281 `covered`, una `exception` e
3.891 `unreviewed`, incluse closure e macro. I conteggi non rappresentano una
percentuale; la verifica individuale e il commit Trace restano incompleti.
Una successiva riesecuzione del gate ha superato doctest e build ma si è
fermata sul percorso locale nella nuova ricevuta; sostituito con un percorso
relativo alla home, `python3 scripts/check_publishable.py` è passato.
Il successivo `cargo xtask check` è passato con Rust 1.99.1: 477 test core,
tre ignorati, 56 CLI, 77 desktop, doctest, build e controlli documentali.
Il gate non dimostra le voci Trace ancora non revisionate.
Una prova successiva ha rilevato che il testo diagnostico di alcuni errori GUI
era registrato come proiezione JSON anziché come frase visualizzata. La
ricostruzione conserva ora anche i prefissi e sostituisce i segmenti segreti;
la suite desktop è passata con 78 test, inclusa la verifica dei record
effettivi e del livello Eventi. [Riproduzione e limiti](verification/2026-11-29-log-gui-status-text.md).
Il test del writer dei report parametri esercita ora il ramo annidato con
risultato presente e verifica il collegamento tra span; il test di
integrazione mirato è passato con una fixture sintetica. La revisione statica
di dodici possibili eccezioni del bootstrap è nella
[ricevuta dedicata](../process/verification/2026-11-29-log-inventory-logger-bootstrap-review.md):
non è stata ancora applicata al manifest. Le modifiche successive a GUI e CLI
richiedono una nuova riconciliazione degli hash prima del commit Trace.
Il tentativo di applicare le dodici eccezioni si è fermato al controllo
preventivo perché la modifica alla prova dei report parametri ha reso obsoleta
una sua evidenza esistente; nessun record è stato modificato. La riconciliazione
resta da svolgere insieme alle altre revisioni invalidate al termine del lotto.
La successiva correzione nel logger ha cambiato anche gli hash citati dalla
proposta di bootstrap: gli ID vanno verificati di nuovo prima dell'integrazione.
Il comando CLI `validate-usb` conserva ora la causa classificata degli errori
in Trace insieme allo stdout effettivo, senza cambiare output o status per
l'operatore. Tre manifest sintetici verificano cause distinte e isolamento di
Eventi; la suite CLI è passata con 57 test. [Prova e limiti](verification/2026-11-29-log-validate-usb.md).
Una proiezione GUI non ricostruibile è ora dichiarata come omissione tecnica
distinta da un segreto, anche al cambio successivo del controllo; la prova
mirata passa sui tre livelli. La ricevuta GUI descrive il limite residuo.
La suite desktop successiva è passata con 79 test e i 38 test del modulo di
logging sono passati. Una prova dei parametri ha evidenziato che la redazione
può includere contesto non segreto: quando il valore redatto contiene spazi o
una sequenza `\\n`, il log ora segnala `[context_may_be_omitted]`, senza
presumere che il contesto sia effettivamente stato perso. La prova iniziale
che richiedeva la conservazione del testo è fallita; la prova aggiornata
verifica il limite e la protezione del segreto. Due test di integrazione
coprono discovery, regole, decisioni e materializzazione con dati sintetici.
Un test aggregato della configurazione verifica anche l'errore filesystem di
importazione per sorgente mancante. L'accessor `accounts()` resta `const`.
Clippy per core e desktop, con tutti i target e warning bloccanti, è passato;
il gate completo e il nuovo audit Codira restano da eseguire al confine del
lotto, dopo la riconciliazione delle prove.
La prova AIFA aggregata include inoltre chiamate dirette al client con schema
non supportato, senza rete, e controlla errore e redazione dell'URL in Trace e
isolamento di Eventi; il test mirato è passato.
Una prova successiva ha riprodotto una fuga di due marker segreti sintetici
nelle proiezioni del controllo privacy runtime. Le assegnazioni riconoscibili
in identificativo e messaggio sono ora redatte, senza cambiare l'errore
restituito; nove test privacy sono passati. La [ricevuta](verification/2026-11-29-log-runtime-privacy.md)
descrive anche il contesto che può essere omesso. L'errore è stato poi
proiettato per segmenti, conservando il contesto ordinario tra i campi; il
test CLI sintetico verifica l'output originale e l'assenza del segreto in
Trace. Un tentativo precedente non è compilato durante una modifica
concorrente ai container; corretto il bound dell'helper, il test è passato.
Nel conteggio pagine PDF il
Trace conserva ora l'errore di caricamento `lopdf` redatto, mentre l'API resta
`Option<usize>`: dieci test PDF sono passati, con byte del PDF esplicitamente
omessi. La prova dei segni vitali controlla inoltre i collegamenti tra le span
effettivamente esercitate; sette test sono passati.
Le proiezioni degli errori di configurazione includono ora codice e messaggio
classificato. Una fixture diretta con `OperationError::new_secret` ha mostrato
la perdita della classificazione nel proiettore; corretta la propagazione, sono
passati 20 test Trace della configurazione e il test aggregato di caricamento.
La fixture diretta verifica il contratto del proiettore, non dimostra che il
caso sintetico sia raggiungibile nel flusso di produzione corrente.
I flussi ZIP e 7z osservano ora il confine di copia dello stream: registrano
il numero di byte a successo e l'errore redatto, dichiarando omesso il payload
binario e il conteggio parziale non disponibile in caso di errore. La suite
container è passata con 22 test; una prima esecuzione ha rilevato una vecchia
aspettativa sul motivo dell'omissione, aggiornata a `unsupported_type`.
La suite metadata è passata con 21 test dopo la correzione concorrente del
bound `Read` nell'helper dei container.
La successiva suite core completa è passata con 482 test e tre ignorati;
la suite CLI con 58 test. Clippy per core e CLI con tutti i target è passato.
Questi controlli non sostituiscono `cargo xtask check` al termine del lotto.
Una revisione successiva ha corretto in gruppo i proiettori tipizzati che
perdevano la classificazione di `OperationError`; prove dirette con segreti
sintetici e i relativi limiti sono nella [ricevuta](verification/2026-11-29-log-error-projections.md).
Le macro generiche con risultati `Debug` restano da revisionare separatamente.
Un tentativo della suite core ha segnalato due aspettative Trace da aggiornare
e un errore di pulizia di una directory temporanea: il test di pulizia è poi
passato isolato, senza causa accertata. Dopo l'aggiornamento delle aspettative,
la suite core è passata con 492 test e tre ignorati usando `TMPDIR` di progetto.
Clippy inizialmente ha segnalato un `unwrap_err` superfluo in un test USB;
corretto, il controllo del core è passato.
I risultati `OperationError` nelle macro di build, configurazione, inventario,
regole parametri e immagine USB preservano ora la proiezione classificata,
inclusi segmenti segreti annidati. Alcuni tentativi intermedi di compilazione
si sono sovrapposti alle modifiche concorrenti; integrate le varianti mancanti
e aggiornate le aspettative dei test, `cargo test -p sanikey-core --tests`
è passato con 497 test unitari, tre ignorati e tutte le integrazioni core.
Clippy core con tutti i target è passato. Le altre macro e le voci non
verificate richiedono ancora revisione individuale.
Le proiezioni di configurazione e risultati build e USB riportavano alcuni
identificativi JSON senza redazione. Fixture sintetiche hanno riprodotto la
fuga; le proiezioni ora redigono le assegnazioni riconoscibili, lasciando
inalterati i dati operativi. Il test USB copre anche il percorso pubblico di
assemblaggio prima della validazione; quello build controlla le proiezioni di
persona, risultato e documento. La copia USB e la pipeline TXT sono state
corrette e verificate separatamente con fixture per identificativi e campi
testuali ordinari e contenenti assegnazioni segrete; gli output operativi non
sono stati modificati. Il successivo `cargo test -p sanikey-core --tests` è
passato con 501 test unitari, tre ignorati e tutte le integrazioni core;
Clippy core con tutti i target è passato. Non sostituiscono il gate del lotto.
Le ricevute di revisione individuale per [volume Linux](../process/verification/2026-11-29-linux-volume-individual-review.md),
[operazioni](../process/verification/2026-11-29-operation-individual-review.md)
e [GUI sintetica](../process/verification/2026-11-29-desktop-individual-review.md)
distinguono le prove collegate alle funzioni dalle revisioni ancora pendenti;
non hanno modificato il manifest né qualificato hardware o GUI nativa.
La [riconciliazione successiva](../process/verification/2026-11-29-inventory-after-secret-fixes.md)
ha archiviato 266 record invalidati dagli hash e mantenuto 16 review valide;
lo snapshot conta 4.199 voci `unreviewed`, incluse macro e closure. Non è una
percentuale di copertura. Nel confronto con gli ID generati, la ricevuta del
volume aveva stimato erroneamente tre ordinali: sono stati corretti prima di
eventuali associazioni al manifest, senza trasferire automaticamente review.
Successivamente le 13 funzioni del volume Linux sono state associate
individualmente alle sole prove sintetiche descritte nella ricevuta; gli ID
sono stati confrontati con il generatore e macro e closure non sono state
promosse. Non qualifica una USB fisica né gli interni delle dipendenze.
Una successiva verifica individuale ha collegato 47 voci [AIFA](../process/verification/2026-11-29-aifa-individual-review.md),
12 [frontend](../process/verification/2026-11-29-frontend-individual-review.md)
e due del ciclo operazioni alle rispettive prove e ai loro hash; l'inventario
corrente riporta 90 `covered` e 4.125 `unreviewed`. Tra queste ultime vi sono
1.311 closure e 1.552 invocazioni macro, oltre a funzioni, metodi e casi
speciali; includono piattaforme diverse da Linux e non sono una percentuale di
copertura. I casi esterni e le prove operative restano distinti.
La [revisione del bootstrap](../process/verification/2026-11-29-logger-bootstrap-current-ids.md)
ha inoltre registrato 15 eccezioni individuali per ricorsione del tracer,
chiusura o vincoli `const`, con ID e criteri di riapertura verificati. Dopo
questa associazione lo snapshot contiene 90 `covered`, 15 `exception` e
4.110 `unreviewed`; i conteggi restano sintattici e non sono percentuali.
Un successivo esame delle ricevute [build](../process/verification/2026-11-29-build-individual-review.md)
e [DICOM](../process/verification/2026-11-29-dicom-individual-review.md) ha
associato 36 voci con prove individuali complete; i casi con asserzioni solo
parziali restano pendenti. Lo snapshot risultante contiene 126 `covered`, 15
`exception` e 4.074 `unreviewed`, incluse macro, closure e altre piattaforme.
Una successiva fixture ha riprodotto la fuga di un'assegnazione segreta nel
`document_id` della proiezione dell'inventario; la redazione è stata corretta
e il test mirato è passato. Anche le proiezioni degli identificativi build e
immagine USB sono state corrette e provate. Inizialmente era stata segnalata
per errore l'invalidazione delle sei review build; il successivo confronto ha
confermato che gli hash del sorgente e del test coincidono con la ricevuta e
che le review restano valide. Nessun trasferimento di copertura è stato fatto.
Nel percorso Tesseract i reader ora ricevono collegamenti Trace espliciti,
con parent e rilascio verificati da processo sintetico; sono state aggiunte
span per binding PDFium e pipe. Il confine Office dichiara l'omissione degli
stream rediretti a `null`. Sono passati 11 test PDF e 10 Office, con un test
Office ignorato: [prove e limiti](verification/2026-11-29-log-pdf-workers.md).
Il successivo `cargo test -p sanikey-core --tests` è passato con 503 test
unitari, tre ignorati e tutte le integrazioni core; Clippy core con tutti i
target è passato. Non sostituiscono il gate completo del lotto.
La [successiva verifica dell'inventario](../process/verification/2026-11-29-inventory-after-pdf-workers.md)
è passata: nessun record attivo risultava obsoleto e l'archivio è rimasto
invariato. Lo snapshot registra 4.241 voci, di cui 126 `covered`, 15
`exception` e 4.100 `unreviewed`; non rappresentano una percentuale.

Una build sintetica ai quattro livelli ha mantenuto database byte-identici e
non ha registrato due marker segreti controllati anche negli array JSON di
byte; il test CLI ripetibile copre questa fixture, non tutti i dati. Una
successiva revisione ha riprodotto la fuga di un valore con chiave di query
URL percent-encoded: la redazione centrale ora la classifica dopo decodifica
mirata e la riproduzione CLI→core non mostra più il marker. La
[ricevuta](verification/2026-11-29-log-url-userinfo.md) descrive i limiti.
Il confine rsync registra argv ed esito del processo, inclusi cancellazione e
codici/segnali; un batch con eseguibile sintetico verifica successo, errore,
annullamento e isolamento di Eventi. La [ricevuta](verification/2026-11-29-log-rsync-boundary.md)
non qualifica rsync reale o USB fisica.

## Quarto lotto funzionale Linux — 2026-11-29

Commit funzionale: `7aae6e2`.

`scan-documents --verbose` visualizza la data nel formato italiano e il
percorso relativo alla radice dei documenti, come nel sorgente Python fissato;
il fallback usa il percorso completo. `cargo test -p sanikey-cli` è passato
(47 test). Non è un confronto esaustivo di tutte le opzioni CLI.
`cargo test -p sanikey-core --lib observation_imports::tests` è passato
(25 test), inclusi fonte modificata, output Python, conflitti e conservazione
dei metadati curati. Due test mirati su invalidazione e merge sono passati
anche separatamente con Rust 1.99.1. La compatibilità delle osservazioni nel
verso Rust verso Python non è richiesta dal manutentore.

La [procedura GUI e USB Linux](verification/2026-11-29-procedura-gui-usb-linux.md)
è pronta per l'operatore: le prove native e fisiche **non sono state eseguite**.
Una copia temporanea della fixture ha completato importazione e build tramite
CLI; un primo tentativo di importazione con il percorso di configurazione
come argomento posizionale è fallito, poi corretto usando `-c`. Questa prova
non qualifica la GUI né la USB. Le eccezioni G2 su NaN e ordine USB sono
riportate anche nella matrice di parità. Restano i limiti della ricevuta del
28 novembre e le qualifiche non Linux sospese.

Il primo `cargo xtask check` si è fermato al controllo di pubblicabilità per
percorsi personali assoluti nella procedura; sostituiti con percorsi nella
home, `python3 scripts/check_publishable.py` è passato. La riesecuzione di
`cargo xtask check` con Rust 1.99.1 è passata: 450 test core, tre ignorati,
47 CLI, 73 desktop e gli altri controlli previsti dal gate.

Il prossimo lotto riguarda il piano trace: l'inventario corrente rifiuta ID
obsoleti dopo le modifiche ai sorgenti e richiede riconciliazione senza
attribuire automaticamente copertura alle nuove versioni.

## Verifiche Linux successive — 2026-11-28

Il frontend offline ha superato un test Chrome host su dati sintetici; un
documento DOC legacy sintetico ha prodotto lo stesso testo nelle build Python e
Rust. Il riepilogo CLI DICOM coincide con Python sulla fixture descritta nella
[ricevuta](verification/2026-11-28-linux-parity-comparison.md). L'importazione
osservazioni è stata allineata per la rappresentazione testuale di numeri e
booleani XLSX e per casi di virgolette CSV. La GUI invalida la precedente
conferma USB all'avvio di una nuova build. La verifica fisica USB e la prova
interattiva nativa della GUI restano aperte.
Il primo gate si è fermato su rilievi Clippy della CLI; corretti i rilievi,
`cargo xtask check` con Rust 1.98.1 è passato (450 test core passati e tre
ignorati, 46 CLI, 73 desktop; ulteriori test e doctest del workspace passati).

## Ripresa Linux — 2026-11-28

La CLI riporta i contatori di staging della baseline ed espone una revisione
AIFA interattiva con selezione, ricerca manuale, esclusione e uscita senza
salvare le modifiche pendenti. Il ciclo di selezione e uscita è stato provato
su pseudo-terminale con candidati e verifica FI/RCP sintetici; non qualifica
un'interazione reale con il servizio. L'interfaccia testuale non riproduce la
navigazione a frecce della schermata Python.

L'estrazione diretta copre HTML, Office, fogli di calcolo e inventari di
archivi. I confronti sintetici e i formati ancora da qualificare sono
documentati nella [ricevuta](verification/2026-11-28-linux-parity-comparison.md).
Python continua a ignorare gli output di osservazioni creati nel layout Rust
isolato: questo layout preserva le serie e i punti curati, ma non è
interoperabile nel verso Rust verso Python. La qualifica della GUI nativa,
della USB fisica e il completamento del trace restano da eseguire.

Con Rust 1.98.1, `cargo xtask check` è passato. L'audit Codira dopo
indicizzazione non ha rilevato documentazione mancante nei 267 file supportati;
12 asset non dispongono di analyzer. La cache di estrazione è invalidata
selettivamente per i formati modificati, preservando le entry PDF/OCR.

## Lotto Linux del 2026-11-28

La GUI mostra e consente di selezionare contemporaneamente i candidati AIFA
esatti e quelli da rivedere, con conferma esplicita. Sono stati ampliati i
comandi CLI, il caricamento delle osservazioni importate dalla baseline, la
generazione di DICOMDIR e le strategie di copia USB. La ricevuta di
[confronto Linux](verification/2026-11-28-linux-parity-comparison.md) riporta
prove, differenze residue e limiti: non è una dichiarazione di parità completa.
I test sintetici includono confronto diretto con Python e lettura indipendente
dei media DICOM; una ricerca AIFA reale ha coperto un solo campione. Non era
disponibile una USB fisica e manca la prova interattiva nativa della GUI.
Con la toolchain Rust 1.98.1, `cargo xtask check` è passato, inclusi test,
Clippy, documentazione e controllo dei contenuti pubblicabili; tre test core
sono stati ignorati dalla suite ordinaria. Il test separato che usa `rsync`
installato è stato eseguito esplicitamente con esito positivo.
Codira, dopo l'indicizzazione anche dei nuovi file e un aggiornamento
documentale in batch, non ha segnalato documentazione mancante nei 265 file
supportati; questa copertura non include i tipi di file non supportati.

Restano da completare le differenze CLI e di estrazione elencate nella
ricevuta, le verifiche su frontend e supporto fisico, e il sistema di trace.
Decisioni G2 approvate dal manutentore il 2026-11-28: Rust rifiuta
`background_opacity = NaN`, pur essendo accettato dalla baseline; nella
strategia USB `python`, Rust copia e verifica i file prima di eliminare gli
obsoleti, anziché svuotare prima la destinazione come Python. In caso di
errore o annullamento la destinazione può contenere file vecchi e nuovi: la
copia non è atomica. Queste sono eccezioni deliberate alla compatibilità
stretta, non equivalenze con Python. Il lavoro prosegue in lotti sostanziali:
al massimo quattro commit per la parità Linux e uno successivo per completare
il trace.

## Stato della preparazione

Data: 2026-10-26. Il piano è approvato con la modifica preliminare P01.
La sessione di bootstrap si è fermata dopo repository e documentazione;
l'implementazione approvata è ripresa in seguito con P03.01.

Baseline Python: `fdad1d93e56496cc6cb9933b3089729175d5b5b3`.
Stato Rust: P08.01, P08.02, P08.03, P09.01, P09.02, P09.03, P09.04, P10.01 e P10.02 completate. P08.03 ha
portato ricerca, classificazione, conferma e persistenza esplicite, download in
coppia con diagnostiche e lookup filesystem-only dei PDF locali; P09.02 collega
FI/RCP locali ed URL AIFA agli export. Ricevute P08.03:
[ricerca](verification/2026-10-28-aifa-search.md),
[persistenza](verification/2026-10-28-aifa-persistence.md),
[download](verification/2026-10-28-aifa-download.md),
[uso offline](verification/2026-10-28-aifa-offline.md). La capability AIFA resta
pending per la qualifica del servizio reale. P08.02a-i: discovery,
layout tabellari, caricamento/applicazione regole, punti, serie e report); importazioni osservazioni implementate e
verificate con fixture sintetiche Linux. Staging contenitori, catalogazione DICOM,
media e anteprime sono implementati e verificati con fixture sintetiche Linux. Le
capability containers e DICOM restano pending per media mancanti/non standard,
integrazione frontend e qualifica di codec, viewer e Windows/macOS. P09.03 ha
portato il generatore offline e i suoi asset, con test Chromium `file://` su
Linux. P09.04 ha aggiunto build core complete e incrementali per singoli e
multi-persona, cache derivata, report e ripresa dopo un errore parziale; la
baseline Python `tests/test_build.py` passa 25/25 e il gate Rust/documentale
passa. I comandi CLI di build restano da collegare. P10.01 ha aggiunto la
sincronizzazione portabile di un'immagine esistente, con controllo del
manifest, riuso SHA-256, rimozione obsoleti, progresso e ripresa. Export USB
completo resta pending; gli adattatori Windows/macOS sono implementati, ma
attendono la compilazione e qualifica runtime sui rispettivi sistemi. La suite Python
`tests/test_usb.py` passa 20/20 con uno skip; il gate Rust/documentale passa.
P10.02 aggiunge l'adattatore Linux read-only per spazio, mount, UUID ed exFAT;
nessun supporto USB fisico è stato qualificato. P10.03 ha implementato
l'adattatore Windows con Volume GUID approvato il 2026-11-03; la scheda resta
aperta perché il target Windows non è installato e manca una VM/host Windows.
Il 2026-11-03 il manutentore ha chiesto di completare prima le verifiche
disponibili su Linux e fare i test Windows solo dopo; la sequenza non dichiara
superate le qualifiche Windows o macOS.
Stato GUI: G1 approvato il 2026-10-27 per egui/eframe 0.37.0; P11.01–P11.02
implementano importazione profilo, selezione session-only, preflight,
revisione duplicati, build su thread, progressione tra persone, annullamento
ai confini di persona e ripresa incrementale. P11.03 collega l'export; la
qualifica manuale resta pendente perché l'ambiente non espone compositor o
display.

| Scheda | Stato | Evidenza |
| --- | --- | --- |
| P01.01 | completata | Commit preliminare con tutti i dodici file; working tree pulito |
| P00.01 | completata | Destinazione locale disponibile; GitHub 404 e account marco0560 verificati |
| P00.02 | completata | 53 schede; TOML, link locali, grafo e invarianti verificati |
| P01.02 | completata | Manifest e ricevuta confrontati con lo SHA reale |
| P00.03 | completata | Repository pubblico creato; primo commit pubblicato e SHA remoto verificato |
| P01.03 | completata | 2026-10-26; checkout isolato sul commit fissato, sync locked e gate exit 0; fetch remoto diretto dello SHA riuscito; commit `cb5d088`; [ricevuta](verification/2026-10-26-python-clean-checkout.md) |
| P02.01 | completata | 2026-10-26; inventario di 20 capability, CLI, formati, persistenza, default, errori e ADR; TOML/link/diff check superati; nessuna ambiguità materiale; commit `d70e743`; [ricevuta](verification/2026-10-26-contract-inventory.md) |
| P02.02 | completata | 2026-10-26; 17 fixture sintetici con hash, 11 generatori/adattatori referenziati con hash; baseline positiva e due negativi eseguiti; expected normalizzati; commit `b1bf5c0`; [ricevuta](verification/2026-10-26-synthetic-corpus.md) |
| P02.03 | completata | 2026-10-28; comparatori per originali, SQLite, JSON, testo e frontend; 8 test xtask, mutazione JSON exit 1, gate Rust/documentale, Codira e smoke comparatori exit 0 su Linux; commit `b59cae1`, refactoring Codira `a7012e2`, docstring audit `7e1d174`; [ricevuta](verification/2026-10-28-comparators.md) |
| P03.01 | completata | 2026-10-26; workspace di tre crate, toolchain 1.98.1, CLI info/versione, xtask e doctest; build, Clippy, rustdoc, unit test e doctest superati; commit `597bdf7`; [ricevuta](verification/2026-10-26-rust-foundation.md) |
| P03.02 | completata | 2026-10-26; errori codificati, eventi ordinati, progresso e annullamento cooperativo; info passa dal runner; 9 unit test, doctest, Clippy e rustdoc superati; commit `1ed6545`; [ricevuta](verification/2026-10-26-operation-contract.md) |
| P03.03 | completata | 2026-10-26; `cargo xtask check` exit 0; run 40404493580 completato su Ubuntu/Windows/macOS; commit `6a671e1`; [ricevuta](verification/2026-10-26-rust-gate-ci.md) |
| P03.04 | completata | 2026-10-26; installazione CLI release fuori checkout, `PATH` vuoto senza Git/Python; info/versione exit 0, comando sconosciuto exit 2; ELF 474.392 byte con linkage dinamico Linux registrato; commit `4b25bc0`; [ricevuta](verification/2026-10-26-cli-minimum-linux.md) |
| P04.01 | completata | 2026-10-26; PyMuPDF baseline e `lopdf 0.40.0` concordano sulla fixture PDF digitale; OCRmyPDF su fixture solo immagine restituisce il testo atteso; gate e limiti Linux registrati; commit `e8b1db8`; [ricevuta](verification/2026-10-26-pdf-ocr-feasibility.md) |
| P04.02 | completata | 2026-10-26; 12 test baseline e XLSX separato superati; conversioni Office e prototipi Calamine/ZIP/7z su fixture sintetiche; gate Rust e pubblicabilità exit 0; commit `d49d05b`; [ricevuta](verification/2026-10-26-office-container-feasibility.md) |
| P04.03 | completata | 2026-10-26; suite baseline DICOM 20/20; baseline e DICOM-rs decodificano tre sintassi sintetiche; media DICOMDIR e preservazione byte verificate; gate completo superato; scrittura DICOMDIR Rust non ancora prototipata; commit `ccc4a20`; [ricevuta](verification/2026-10-26-dicom-codec-feasibility.md) |
| P04.04 | completata con limiti | 2026-10-26; suite USB baseline 20 passed, 1 skipped; lettura Linux di mount, filesystem e spazio su directory `.Temp`; Win/macOS documentati ma non provati; la semantica `usb_uuid` è stata poi risolta da G2, gli adattatori multiOS restano da qualificare; commit `32a5e45`; [ricevuta](verification/2026-10-26-volume-identity-feasibility.md) |
| P04.05 | completata | 2026-10-26; candidati fissati a egui/eframe 0.37.0 e Slint 1.18.1; protocollo identico per P04.06; desktop resta pending e G1 non deciso; gate `cargo xtask check` superato; commit `02b2fc1`; [ricevuta](verification/2026-10-26-gui-toolkit-candidates.md) |
| P04.06 | completata; G1 approvato | 2026-10-26; prototipi egui e Slint con eventi sintetici condivisi; check, test, Clippy e build release superati su Linux; binari 29.263.024/30.923.256 byte e grafo normale 366/443 nodi; gate `cargo xtask check` superato; accessibilità manuale, DPI, dialoghi e Windows/macOS non provati; commit `96ddfab`; approvazione egui/eframe 0.37.0 il 2026-10-27; [ricevuta](verification/2026-10-26-gui-toolkit-prototypes.md), [ADR](../decisions/0002-confronto-toolkit-gui.md) |
| P05.01 | completata | 2026-10-28; parser TOML e validazione account con 22 corrispondenze dirette ai test baseline, ulteriori casi per chiavi chiuse e conflitti UUID; gate `cargo xtask check`, hook di commit e Codira index/cov/audit superati su Linux; Codira ha richiesto moduli più piccoli dopo SIGSEGV sui file grandi; commit `d783429`; la capability `configuration` resta pending fino a P05.03; [ricevuta](verification/2026-10-28-configuration.md) |
| P05.02 | completata | 2026-10-28; modelli e loader metadata con validazione atomica; preflight privacy filesystem-only e guardia Git dev-only; originali invariati su fixture sintetica; `cargo xtask check`, hook di commit e Codira index/cov/audit superati su Linux; capability `metadata` e `privacy` implementate ma non ancora verificate; commit `da07e04`; [ricevuta](verification/2026-10-28-metadata-privacy.md) |
| P05.03 | completata | 2026-10-28; importazione account legacy da percorso assoluto; copia TOML byte-per-byte in nuova destinazione sotto la stessa base, con no-overwrite, riapertura e verifica semantica; test con cwd cambiata, spazi, Unicode e riferimenti relativi; gate `cargo xtask check` e hook superati su Linux; Codira coverage completa, audit exit 0 con quattro rilievi rustdoc preesistenti fuori ambito; Windows/macOS non provati; capability `configuration` implementata, non ancora verificata multipiattaforma; commit `fbe1f33` e documentazione test `f3f5684`; [ricevuta](verification/2026-10-28-account-profiles.md) |
| P06.01 | completata | 2026-10-28; inventario canonico, categorie, filtri include/exclude, SHA-256 e duplicati; corpus sintetico coincide con baseline e originali invariati; `cargo xtask check`, Codira index/cov/audit e hook pre-commit superati su Linux; Codira audit exit 0 con quattro rilievi rustdoc preesistenti; primo hook rileva lockfile obsoleti nei workspace GUI isolati, aggiornati offline e poi validati; Windows/macOS non provati; capability `inventory` implementata, non ancora verificata multipiattaforma; commit `913284d`; [ricevuta](verification/2026-10-28-inventory.md) |
| P06.02 | completata | 2026-10-28; pipeline `.txt` con lettura compatibile con baseline, metadati documento, SQLite/FTS5, JSON, pagina offline e originali linkati; corpus expected, FTS, link e byte originali verificati; `cargo xtask check`, pubblicabilità, hook e test dei tre workspace GUI superati su Linux; Codira index non disponibile per SIGBUS/BrokenProcessPool/SIGSEGV anche con output pulito; capability complete `sqlite`, `exports` e `frontend` restano pending; commit `471d54e`; [ricevuta](verification/2026-10-28-txt-pipeline.md) |
| P06.03 | completata | 2026-10-28; export TXT su directory simulata con manifest/checksum, link verificati, due manifest byte-identici e mutazione rilevata; originali immutati; `cargo xtask check`, pubblicabilità, hook, 66 test core e prototipi GUI superati su Linux; nessun target fisico; capability USB completa pending; commit `f238bf7`; [ricevuta](verification/2026-10-28-simulated-export.md) |
| P07.01 | completata; parità PDF pending | 2026-10-28; estrazione PDF digitale con `lopdf 0.40.0`, warning e intervalli Unicode per pagina; testo verificato in JSON, FTS5 e HTML, copie originali identiche; PDF malformato e senza testo verificati senza OCR; `cargo xtask check`, hook e tre workspace GUI superati su Linux; OCR e qualifica multipiattaforma restano pending; commit `c2b2f2f`; [ricevuta](verification/2026-10-28-pdf-digital.md) |
| P07.02 | completata; parità PDF pending | 2026-10-28; OCR PDF via PDFium e Tesseract, soglia baseline, forzatura su scansioni e glossario; OCR sintetico, fallback digitale, errori e provenienza verificati; `cargo xtask check` exit 0; pre-commit superato con 73 test core e i tre workspace GUI; Windows/macOS e distribuzione nativa pending; commit `a4e15a5`; [ricevuta](verification/2026-10-28-pdf-ocr.md) |
| P07.03 | completata; parità frontend/export pending | 2026-10-28; consultazione PDF, TXT, Markdown, HTML, JPEG e PNG; copie byte-identiche e href verificati; immagini con testo/warning vuoti e test passato con PDFium/Tesseract non disponibili; `cargo xtask check` exit 0 dopo correzione fmt; hook pre-commit superato (74 core, 8 xtask, 1 protocollo GUI; test egui/Slint e formattazione superati); browser e Windows/macOS non qualificati; commit `a82e47c`; [ricevuta](verification/2026-10-28-simple-consultation.md) |
| P07.04 | completata; parità Office pending | 2026-10-28; Pandoc per DOCX/ODT/RTF, LibreOffice per DOC e fogli; originali conservati/linkati, PDF derivati verificati; conversione reale RTF e DOCX, warning DOCX corrotto, assenza convertitore e timeout verificati; `cargo xtask check` exit 0 (82 core, 1 ignored, 8 xtask, 3 CLI, doctest); hook superati (82 core, 1 ignored, 8 xtask, 3 CLI, GUI); XLSB/XLSM, browser e Windows/macOS pending; commit `e2e9586`; [ricevuta](verification/2026-10-28-office-conversion.md) |
| P07.05 | completata; parità containers pending | 2026-10-28; staging confinato, manifest v1, filtri, ricorsione e deduplica; ZIP Stored/DEFLATE/BZIP2/LZMA, 7z, RAR e TAR.XZ provati; fixture `.iso` con payload 7z per il flusso disco, ISO/IMG reali pending; baseline `tests/test_containers.py` 20/20; `cargo xtask check` exit 0 (96 core, 1 ignored, 8 xtask, 3 CLI, doctest); pre-commit e GUI superati dopo aggiornamento offline dei lockfile isolati; Codira index SIGSEGV; commit `13ac794`, lockfile GUI `a8d287c`; [ricevuta](verification/2026-10-28-container-staging.md) |
| P07.06 | completata; parità DICOM pending | 2026-10-28; baseline `tests/test_dicom.py` 20/20; catalogo Rust raggruppa UID, legge DICOMDIR, coalesca record e conserva provenienza staged/danneggiata; 5 test DICOM, `cargo xtask check` exit 0 (101 core, 1 ignored, 8 xtask, 3 CLI, doctest, pubblicabilità, rustdoc); pre-commit e tre GUI superati; Codira index SIGSEGV; commit `418baa3`; [ricevuta](verification/2026-10-28-dicom-catalog.md) |
| P07.07 | completata; parità DICOM pending | 2026-10-28; baseline DICOM 20/20; media conserva istanze byte-identiche, DICOMDIR valido e viewer HTML relativo senza launcher nativi; anteprima 2×2 decodificata, errore isolato e originali integri; 11 test DICOM, `cargo xtask check` exit 0 (107 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 221 file, rustdoc); Codira index SIGSEGV; pre-commit e tre GUI superati; commit `7d24597`; [ricevuta](verification/2026-10-28-dicom-media.md) |
| P08.01 | completata; parità osservazioni pending | 2026-10-28; baseline fissata 7/7; Rust 8 test inclusi CSV, XLSX sintetico, layout matrice, estrazioni multiple, staleness e protezione metadati curati; `cargo xtask check` exit 0 (115 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest); hook pre-commit superato con i tre prototipi GUI; lockfile GUI aggiornati per le nuove dipendenze core; commit funzionale `bda9293`; [ricevuta](verification/2026-10-28-observation-imports.md) |
| P08.02 | completata | 2026-10-28; P08.02a: candidati per righe generiche, baseline mirata 6/6, Rust 7 test e Clippy superati, commit `6c11b88`; P08.02b: celle verticali e layout unità/intervallo/valore, riga `valore` annotata, baseline 7/7, Rust 12 test mirati e Clippy superati; commit `51c0900`; P08.02c: loader TOML, alias, override paziente, digest compatibile con baseline (`853a7b…`) e numeri configurati `Decimal`; 3 test Rust e Clippy superati; `cargo xtask check` exit 0 (130 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità, rustdoc); hook pre-commit superato con i tre prototipi GUI; commit `d18e7b2`, correzione Decimal `03821b1`; P08.02d: decisioni esplicite per sinonimi, campione, formato numerico, qualificatore, data, categoria, contesto e corrispondenze multiple; baseline `tests/test_parameter_rules.py` 7/7, Rust mirato 6/6, Clippy e formattazione superati; `cargo xtask check` exit 0 (133 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 230 file, rustdoc); hook pre-commit superato con 133 core e i tre prototipi GUI; commit funzionale `ba88e05`; P08.02e: commit funzionale `e89cb86`; politiche unità, conversioni affini `Decimal`, limiti post-conversione e serie/punti con provenienza; baseline 7/7, Rust mirato 8/8, Clippy e formattazione superati; `cargo xtask check` exit 0 (135 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 232 file, rustdoc); P08.02f: report candidati, TOML disabilitato di proposta, JSON candidati/slice e export JavaScript statico; baseline `tests/test_parameter_reports.py` 1/1, Rust mirato 2/2, Clippy e formattazione superati; gate `cargo xtask check` exit 0 (137 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 235 file, rustdoc); hook pre-commit superato con 137 core e i tre prototipi GUI; commit funzionale `8eda1f6`; P08.02g: report JSON/testo di accettati e rifiutati con dettagli di provenienza e diagnostiche aggiuntive; baseline build 1/1, Rust mirato 3/3, Clippy e formattazione superati; `cargo xtask check` exit 0 (138 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 236 file, rustdoc); hook pre-commit superato con 138 core e i tre prototipi GUI; commit funzionale `1778faa`; P08.02h: regex strette per peso e pressione, provenienza delle osservazioni, rifiuti out-of-range e merge con precedenza curated same-day; baseline `tests/test_vital_signs.py` 2/2, Rust mirato 4/4, Clippy e formattazione superati; `cargo xtask check` exit 0 (142 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 238 file, rustdoc); hook pre-commit superato con 142 core e i tre prototipi GUI; commit funzionale `bd340e1`; P08.02i: celle annotate per descrizioni “valore in massa/percentuale” dell'emoglobina glicata, con preferenza deterministica per la misura in massa; baseline `tests/test_parameter_slices.py` 14/14, Rust mirato 13/13, Clippy e formattazione superati; `cargo xtask check` exit 0 (143 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 240 file, rustdoc); hook pre-commit superato con 143 core e i tre prototipi GUI; commit funzionale `933c9d6`; ricevute: [P08.02a](verification/2026-10-28-parameter-candidates-lines.md), [P08.02b](verification/2026-10-28-parameter-table-layouts.md), [P08.02c](verification/2026-10-28-parameter-rules-load.md), [P08.02d](verification/2026-10-28-parameter-rule-decisions.md), [P08.02e](verification/2026-10-28-parameter-rules-build.md), [P08.02f](verification/2026-10-28-parameter-reports.md), [P08.02g](verification/2026-10-28-parameter-rejections.md), [P08.02h](verification/2026-10-28-vital-signs.md), [P08.02i](verification/2026-10-28-parameter-value-descriptions.md).

| P08.03 | completata; capability AIFA pending | P08.03a: client HTTP AIFA `ureq 2.12.1`/TLS rustls, ricerca e classificazione; fixture sintetiche, baseline `tests/test_leaflets.py` 12/12, Rust 6/6, gate (149 core), hook superato; commit `2afbe8d`. P08.03b: conferma esplicita, fingerprint e writer TOML ricaricabile; baseline 12/12, Rust 8/8, gate (151 core), hook superato; commit `6f8752c`, doc `83cbbbc`. P08.03c: download FI/RCP in coppia, validazione firma, errori e cache; baseline 12/12, Rust 11/11, gate (154 core), hook superato; nessuna richiesta reale; commit `ac5c03d`, doc `bfb1ace`. P08.03d: percorsi filesystem-only dei PDF locali e fallback vuoto se assenti; baseline export 8/8, Rust AIFA 12/12, gate (155 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 245 file, rustdoc); hook superato; commit `973023e`. P09.02 collega FI/RCP e URL AIFA negli export; la qualifica del servizio reale resta pending. [ricevuta ricerca](verification/2026-10-28-aifa-search.md), [ricevuta persistenza](verification/2026-10-28-aifa-persistence.md), [ricevuta download](verification/2026-10-28-aifa-download.md), [ricevuta uso offline](verification/2026-10-28-aifa-offline.md) |
| P09.01 | completata; capability SQLite implemented | Baseline `tests/test_database.py` 4/4; builder Rust con schema equivalente, FTS5, 12 tabelle, metadati clinici, provenienza, DICOM e sostituzione transazionale; test mirati 2/2, confronto SQLite cross-language exit 0 su fixture sintetica (`Blood`, `hemoglobin`); `cargo xtask check` exit 0 (157 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 248 file, rustdoc); primo gate fallito per Clippy `cloned_ref_to_slice_refs`, corretto e gate ripetuto con successo; commit `ec0b1e4`; [ricevuta](verification/2026-10-28-sqlite-database.md) |
| P09.02 | completata; capability exports implemented | Baseline fissata `fdad1d9` 8/8; Rust export 10/10; confronto frontend cross-language exit 0 con Markdown, raw HTML, link sicuri/non sicuri, data image, FI/RCP, AIFA, DICOM e dati clinici; `cargo xtask check` exit 0 (167 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 252 file, rustdoc); hook superati; Codira index exit 0; commit `28b53ca`, `fe8f578`, `5d75ac8`, `69d8ba7`; [checkpoint](verification/2026-10-28-exports-checkpoint.md) |
| P09.03 | completata; capability frontend implemented | Asset statici fissati agli hash della baseline Python; generazione offline, escape HTML, USB info, sfondo e licenza coperti da test Rust; Chromium 151.0.7922.34 Linux ha aperto index e grafico esteso da `file://` con ricerca, link documenti, valori mancanti, polso/asse secondario, intervallo vuoto, filtri senza dati e smontaggio; `cargo xtask check` exit 0 (171 core, 2 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 268 file, rustdoc); hook pre-commit superati; commit `9f580da`; [ricevuta](verification/2026-11-03-offline-frontend.md) |
| P09.04 | completata; API core implemented | Build singola e multi-persona, cache identità SHA-256, modalità full/incremental/validation, report, duplicati, preflight iniziale e ripresa dopo errore; test baseline Python 25/25; `cargo xtask check` exit 0 (177 core, 2 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 270 file, rustdoc); hook commit funzionale superato con i tre prototipi GUI; i comandi CLI di build restano da collegare; commit funzionale `b88d3bc`; [ricevuta](verification/2026-11-03-build-cache.md) |
| P10.01 | completata; capability USB ancora pending | `usb_copy::mirror_directory` sincronizza immagini esistenti senza rsync, riusa file SHA-256 invariati, rimuove obsoleti dopo copie verificate, rifiuta overlap, link e collisioni, emette progresso e si può rieseguire dopo errori; baseline `tests/test_usb.py` 20 passed, 1 skipped; `cargo xtask check` exit 0 (182 core, 2 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 273 file, rustdoc); hook pre-commit superato con tre prototipi GUI; assemblaggio dell'immagine, validazione completa e adattatori volume restano pending; commit funzionale `4e3127e`; [ricevuta](verification/2026-11-03-portable-usb-copy.md) |
| P10.02 | completata; qualifica USB pending | Adattatore Linux read-only con `rustix::statvfs` e `findmnt`; 7 test mirati passano, fixture sintetiche per policy UUID/filesystem/spazio e lettura metadata sul filesystem checkout; i tre lockfile GUI aggiornati e `cargo check --locked` passati; `cargo xtask check` exit 0 (189 core, 2 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 276 file, rustdoc); hook pre-commit superati con workspace e tre prototipi GUI; nessuna USB fisica; commit funzionale `ccdadba`; [ricevuta](verification/2026-11-03-linux-volume-adapter.md) |
| P10.03 | implementazione presente; qualificazione Windows pending | Aggiunto crate Win32 con FFI isolato e validator core; GUID globale/per-persona, mismatch, exFAT e spazio hanno 3 test sintetici Linux; conversione UTF-16 1 test; Codira index e gate `cargo xtask check` passano (192 core, 2 ignored, 8 xtask, 3 CLI, 1 crate Windows, 2 doctest, pubblicabilità 281 file); hook pre-commit superati con i tre prototipi GUI; target check Windows non disponibile (`can't find crate for core`), nessun runtime Windows/VM; scheda non completata; commit funzionale `12d8f27`; [ricevuta](verification/2026-11-03-windows-volume-adapter.md) |
| P10.04 | implementazione presente; qualificazione macOS pending | Crate `sanikey-macos-volume` isola `statfs`, usa `diskutil info -plist` per VolumeUUID e mantiene esplicito il caso senza UUID; test sintetici: 2 parser + 4 policy; `cargo xtask check` exit 0 (196 core, 2 ignored, 8 xtask, 3 CLI, 2 crate volume, 2 doctest, pubblicabilità 286 file); tre prototipi GUI controllati e lockfile aggiornati; Codira index 1 indicizzato, 219 riusati, 0 errori; target Apple non installato (`can't find crate for core`), nessun runtime macOS; [ricevuta](verification/2026-11-03-macos-volume-adapter.md) |
| P10.05 | sottoinsieme TXT implementato; parità USB e prove fisiche pending | `mirror_validated_txt_image` valida sorgente e target con manifest/checksum/link; flusso Linux esegue preflight e confronto mount/filesystem/UUID dopo copia; 8 test `usb_copy` superati, incluso target tamper repair e sorgente invalida senza scritture; `cargo xtask check` exit 0 (199 core, 2 ignored, 8 xtask, 3 CLI, 2 crate macOS-volume, 1 Windows-volume, 2 doctest, pubblicabilità 287 file, rustdoc); Codira 4 indicizzati, 220 riusati, 0 errori; nessun hardware; baseline Python solo letta; [ricevuta](verification/2026-11-03-usb-validated-copy.md) |
| P11.01 | implementata su Linux; prova grafica e altri OS pending | `sanikey-desktop` usa egui/eframe 0.37.0 e `rfd` già usato dal prototipo; importa `AccountsProfile` nel core, abilita selezione persone e cartelle per sessione senza modificare il profilo; Ctrl+O, label accessibili e stati profilo/persona invalidi; test sintetici import valido e TOML invalido 2/2; `cargo xtask check` superato (199 core, 2 ignored, 3 CLI, 2 desktop, 1 Windows-volume, 2 macOS-volume, 8 xtask, 2 doctest, pubblicabilità 290 file, rustdoc); Codira 2 indicizzati, 223 riusati, 0 errori; avvio GUI non possibile nell'ambiente: Wayland senza compositor, X11 senza display; [ricevuta](verification/2026-11-03-desktop-profile-ui.md) |
| P11.02 | implementata su Linux; interazione grafica manuale pending | Preflight core per privacy/metadati e scansione duplicati con revisione esplicita; build core per persona su thread, progresso indeterminato durante la persona e contatore tra persone, annullamento al confine della persona e rerun incrementale; 9 test desktop; `cargo xtask check` exit 0 (199 core, 2 ignored, 3 CLI, 9 desktop, 1 Windows-volume, 2 macOS-volume, 8 xtask, 2 doctest, pubblicabilità 291 file, rustdoc); Codira 1 indicizzato, 226 riusati, 0 fallimenti, nessun rilievo desktop; [ricevuta](verification/2026-11-03-desktop-build-flow.md) |
| P11.03 | implementata su Linux; prova grafica, USB fisica e parità completa pending | Immagine USB multi-persona con manifest, SHA-256, link e file-tree validati; UI desktop collega build, volume Linux, conferma e report della cartella dedicata `SaniKey`; test sintetici core 203 totali (2 ignorati), desktop 9, USB immagine 2, copia 8; `cargo xtask check` exit 0, pubblicabilità 294 file, rustdoc; Codira 3 indicizzati, 225 riusati, 0 fallimenti; volume sintetico verificato, nessuna USB fisica; avvio Plasma host riuscito per 6 s, interazione GUI non eseguita; [ricevuta](verification/2026-11-03-desktop-usb-flow.md) |
| P11.04 | qualifica Linux headless parziale; prove native interattive e altre piattaforme pending | GUI Plasma avviata e ridimensionata a 460×360; rilevato taglio del pulsante profilo e corretto il layout; avvisi adattati al tema per contrasto; test headless egui verifica Tab/Shift+Tab verso controlli distinti, temi, scaling, viewport stretto senza clip, tree AccessKit e click preflight; due avvii nativi isolati sul desktop 4 hanno mantenuto attivi i desktop utente; KWin ha negato la cattura mirata e l'AT-SPI non ha elencato la finestra inattiva, esito inconclusivo; test mirato focus superato (1/1); gate completo exit 0 al commit `30d111a`; screen reader, input fisico, Windows/macOS e USB fisica pending; [ricevuta](verification/2026-11-03-desktop-usability-linux.md) |

Le schede non registrate sopra sono da eseguire; l'indice completo è in
[tasks/README.md](tasks/README.md). La parità per capability è mantenuta in
[parity.toml](parity.toml); lo stato `implemented` richiede ancora verifiche
sui sistemi non provati prima di dichiarare la parità completa.

## Risultati del campione

- Gate Python: exit 0, 359 passed, 1 skipped, copertura complessiva 92%.
- Documentazione MkDocs strict: exit 0.
- Hook pre-commit e commit-msg: superati.
- Nessuna prova USB fisica e nessuna qualifica Python Windows/macOS.
- Nessuna push del Python effettuata.
- Dettagli e limiti nella [ricevuta](verification/2026-10-26-python-baseline.md).

## Recuperabilità remota della baseline

P01.03 ha verificato il fetch diretto dello SHA dal repository Python remoto.
La baseline è recuperabile senza pubblicare una nuova ref. La CI remota potrà
usare il commit esistente; ogni push futuro del Python resta soggetto ad
autorizzazione specifica.

## Checkpoint

| Checkpoint | Stato |
| --- | --- |
| G1 — toolkit GUI | Approvato il 2026-10-27: egui/eframe 0.37.0; [ADR](../decisions/0002-confronto-toolkit-gui.md) |
| G2 — cambiamenti materiali | Approvato il 2026-10-28: `usb_uuid` identifica filesystem/volume secondo la baseline, non un ID di deploy; eventuale `deployment_id` resta distinto. Approvato anche `pulldown-cmark 0.13.5` per CommonMark in P09.02. Adattatori USB e qualifica multiOS restano da fare; [ADR-0003](../decisions/0003-identita-usb.md), [P04.04](verification/2026-10-26-volume-identity-feasibility.md), [P09.02](verification/2026-10-28-exports-checkpoint.md) |
| G3 — transizione operativa | Non raggiunto |
| G4 — phase-out Python | Non raggiunto |

## Prossima sessione

Lavoro in corso sul [piano log multilivello](../process/piano-log-multilivello.md):
GUI, CLI, core e adattatori usano sessioni correlate e livelli attivati
esplicitamente. La diagnostica acquisisce il testo della presentazione; il testo
non classificabile è registrabile come privato, mentre i segreti identificati
sono esclusi. Una password inserita in un campo generico non è distinguibile
con certezza da altri dati. Le fixture sintetiche verificano anche redazione,
propagazione tra thread, chiusura e segnalazione di registrazione incompleta.

Il log dichiara la copertura incompleta e segnala omissioni ai confini non
osservabili. `cargo xtask log-inventory` produce un inventario sintattico con
hash sorgente; macro, codice generato e condizioni di piattaforma richiedono
verifiche separate. L'albero di accessibilità egui non dimostra tutto il testo
visibile e le finestre native non sono integralmente osservabili. Le prove
sintetiche Linux degli adattatori non qualificano esecuzioni native Windows o
macOS. La [misura sintetica](verification/2026-11-14-log-benchmark.md) riporta
dimensioni e tempi del logger, senza stimare le prestazioni delle build reali.
Il 2026-11-16 `cargo xtask check`, con directory temporanea del workspace, ha superato Clippy, test, doctest,
build e controlli di pubblicabilità su Linux: 355 test core passati e 2
ignorati, 72 desktop e 20 CLI passati, oltre ai test degli adattatori. Codira
ha indicizzato 258 file supportati senza errori e l'audit Rustdoc, ripetuto
dopo la documentazione dei simboli rilevati, non ha prodotto ulteriori rilievi;
12 asset senza analyzer restano fuori dalla copertura. L'implementazione e le
modifiche preesistenti sono nel commit `ed96e00`; `e86b8dc` aggiunge la
[ricognizione delle span e delle eccezioni](verification/2026-11-14-log-inventory.md)
e `c892a05` protegge anche le sequenze non UTF-8 con segreti riconoscibili.
Il gate completo è stato ripetuto dopo questi interventi. Restano da dimostrare
la copertura funzione per funzione e le qualifiche native separate. Il registro
di revisione associa le prove agli hash del sorgente e del file di evidenza:
nello snapshot corrente 161 voci sono segnate coperte, sei sono eccezioni
motivate e 3.126 elementi,
incluse macro e closure, restano da revisionare. I picker nativi ora registrano in Diagnostica e Traccia
un'omissione esplicita del testo di sistema non osservabile.
Le operazioni di produzione proiettano in Traccia il risultato rappresentabile
e la sequenza di eventi; il wrapper compatibile senza proiettore dichiara
esplicitamente l'omissione del valore riuscito. Le prove coprono successo,
errore e annullamento del wrapper. La GUI attende l'annullamento del worker
alla chiusura e consente l'uscita forzata con marker di log incompleto; i test
di questa interazione sono sintetici e non qualificano una finestra nativa.
La proiezione dei warning DICOM redige i segreti identificati nei percorsi.
Le azioni di attesa e chiusura forzata sono registrate come eventi; in Trace
i confini Linux `findmnt` e `statvfs` espongono esiti e dati disponibili.
La richiesta di annullamento build è un evento distinto dal suo esito; Trace
registra anche gli stream e lo stato di Tesseract, inclusi gli errori. Il test
di integrazione TXT è stato eseguito separatamente dal gate standard.
Il click per ripetere il preflight è registrato come azione; Trace conserva
lo stato di uscita degli estrattori di archivi e dichiara le omissioni. Il test
di integrazione della configurazione è stato eseguito separatamente.
La selezione del volume USB è registrata anche quando il picker viene annullato;
Trace conserva gli esiti dei tentativi di caricamento di PDFium. La prova del
loader usa sostituti sintetici e non qualifica la libreria reale.
I picker dei percorsi per-persona registrano la richiesta anche se annullata;
Trace distingue i segnali Unix nei processi Office. Il test di integrazione
della copia USB è stato eseguito separatamente.
Il click iniziale del preflight è registrato anche se la validazione si arresta.
Il dettaglio HTTP/trasporto AIFA è previsto in Trace; il test verifica il
record del client mediante risposte sintetiche, senza richiesta reale. Il click
di conferma dello stato non AIFA è registrato come azione distinta. Il test
di integrazione DICOM è stato eseguito separatamente dal gate standard.
Trace distingue gli esiti di lettura DICOMDIR; il conteggio indica studi
distinti. L’attivazione del log è registrata nella sessione appena creata.
Le voci DICOM rivalidate puntano alle funzioni, non alle macro adiacenti;
il test di integrazione di scoperta parametri è stato eseguito separatamente.
La verifica dei riferimenti dell’inventario ha confrontato simboli, tipi, hash
e presenza dei test; non sostituisce un’analisi semantica esaustiva. Trace
registra il foglio XLSX selezionato e la modalità di selezione; il test
sintetico non verifica ancora i casi di workbook o foglio mancanti.

Il manutentore ha approvato l'aggregazione della verifica: la proposta, il
campione di misura e le fasi operative sono nel
[piano di verifica aggregata](../process/piano-verifica-log-aggregata.md).
Il piano è documentato e il primo campione è avviato; resta da completare la
misurazione delle prove e delle eccezioni sui moduli selezionati.
Rimangono validi gli ID e le evidenze individuali; nessuna voce è promossa a
coperta per la sola appartenenza a un gruppo.

Il 2026-11-21 è iniziato un campione sul modulo dei volumi Linux:
[censimento, tempi e limiti](verification/2026-11-21-log-campione-linux-volume.md).
Il triage e i test esistenti sono stati misurati; le prove mancanti e le
eccezioni non sono ancora completate, quindi la stima non è stata ricalcolata.
Successivamente una prova sintetica aggiunge i casi overflow, payload non
UTF-8 e `usb_error` (11 test mirati superati); la ricevuta conserva tempi e
limiti. La vista `compact_view` dell'inventario raggruppa closure e macro per
proprietario lessicale, conserva ID e stati e non assegna copertura: sul
censimento corrente 3.293 voci sono ripartite in 1.115 gruppi. Il confronto
con il censimento precedente non rileva variazioni nelle voci salvo l'hash
del file contenente il nuovo test. Test xtask 17/17 e `cargo xtask check`
superati su Linux. `codira index` e `audit` non hanno rilevato documentazione
mancante nei file supportati; 12 asset non sono supportati. La revisione ha
individuato un limite preesistente sulle esclusioni `cfg(test)`, documentato
nel piano. Rimangono da completare le verifiche del campione e le prove fisiche.
Un successivo lotto del campione aggiunge tre test: 14 test mirati superati,
inclusi il fallimento del wrapper e un flusso in sola lettura sul filesystem
locale, che non qualifica una USB. Tre funzioni hanno ora un record individuale
con prove circoscritte; le altre voci restano pendenti. La proiezione di errore
`statvfs` è verificata sinteticamente, non la propagazione di un errore reale
della syscall. Tempi e hash sono nella ricevuta del campione.
Anche per questo lotto `cargo xtask check` è superato e l'audit Codira, dopo
reindicizzazione, non riporta documentazione mancante nei file supportati.
I proiettori `trace_statvfs_result` e `trace_findmnt_payload` dispongono ora
di span proprie e prove sintetiche individuali; 16 test mirati e
`cargo xtask check` sono superati. I tre record già associati al modulo sono
stati rivalidati sul nuovo hash e sono stati aggiunti i due record dei
proiettori. L'audit Codira non ha rilevato documentazione mancante nei file
supportati; la ricevuta del campione conserva i limiti della verifica.
Una prova batch aggiunge verifiche individuali per UUID, classificazione del
percorso e validazione dei metadati del volume; 17 test mirati superati. I
record precedenti sono rivalidati sul nuovo hash e le tre funzioni hanno prove
associate. I rami non esercitati, l'errore reale di `statvfs` e la USB fisica
restano da verificare. `cargo xtask check` e audit Codira sui file supportati
sono superati. Il secondo campione previsto è il frontend condiviso,
con esecuzione Linux; è stata individuata una proiezione dell'errore di build
che richiede una riproduzione mirata e un'eventuale correzione.
Il difetto è stato riprodotto: la propagazione anticipata dell'errore lasciava
incompleta la span. La macro conclude ora la span e il frontend registra codice
e messaggio dell'errore; il [campione frontend](verification/2026-11-21-log-frontend-errors.md)
riporta prove, hash e limiti. Sono stati rivalidati gli otto record esistenti.
Il primo gate ha rilevato un lint sulla chiamata immediata della closure; dopo
la correzione, `cargo xtask check` è superato. Audit Codira senza risultati
sui file supportati; il test browser Chromium rimane ignorato.
Le prove di ispezione, wrapper e parsing completano i record individuali per
le 11 funzioni del campione volume, con claim limitate alle fixture provate.
Closure, macro, rami non esercitati, errore reale `statvfs` e USB fisica
restano da valutare. I 17 test mirati, `cargo xtask check` e audit Codira sui
file supportati sono superati; dettagli e tempi nella ricevuta del campione.
La revisione contestuale delle 37 closure e 30 macro del volume, con ordinali,
tempi e casi ancora non dimostrati, è riportata nella stessa ricevuta; gli
stati individuali non sono stati promossi automaticamente.
Nel frontend i quattro proiettori ora hanno span proprie, con prove per input,
risultati, omissioni e gerarchia; i 13 test mirati eseguiti, l'integrazione
Trace e `cargo xtask check` sono superati. La ricevuta frontend documenta gli
hash e il costo delle proiezioni duplicate a livello Trace. Audit Codira senza
rilievi sui file supportati; il test Chromium rimane ignorato.
Un nuovo test sintetico del volume verifica limiti numerici, UUID condiviso e
chiavi `findmnt` mancanti; 18 test mirati e `cargo xtask check` superati. La
revisione contestuale ha associato prove a 32 closure e 28 macro; sette voci
restano pendenti, senza span autonome o eccezioni automatiche. Il dettaglio è
nella ricevuta del campione volume.
Una prova sintetica successiva verifica l'assemblaggio dell'esito `findmnt`
correlato per successo, exit non zero e avvio fallito: 18 test volume superati,
macro ordinale 60 associata alla prova; rimangono pendenti gli ordinali 4–9.
`cargo xtask check` e audit Codira sui file supportati sono superati.
Un punto di iniezione privato consente prove deterministiche dell'errore
`statvfs` e dei metadati `findmnt`; il wrapper conserva lo schema della span.
La suite core e Clippy mirato sono passati; i record del campione sono stati
riconciliati e resta pendente la closure che avvia il comando reale. La
ricevuta distingue gli esiti sintetici dalla span pubblica e dalla USB fisica.
Anche il gate completo `cargo xtask check` e l'audit Codira sui file
supportati sono passati.
Il builder del comando `findmnt` è verificato su programma e argomenti e nel
percorso wrapper locale; tutte le 94 voci del campione hanno ora record con
prove circoscritte, senza qualificare ogni ramo, l'esito esterno o una USB
fisica. La ricevuta registra anche un primo fallimento `Text file busy` nel
test Tesseract, seguito da test isolato e suite core riusciti.
Il gate completo `cargo xtask check` e l'audit Codira sui file supportati
sono passati anche sul lotto del builder.
La revisione frontend distingue ora esplicitamente le otto funzioni dai
precedenti record delle macro adiacenti; le prove sono state rafforzate e le
13 eccezioni di compilazione motivate. Il censimento aggiornato e i limiti
della stima sono riportati nel piano di verifica aggregata: 1.117 gruppi,
1.086 con almeno una voce pendente, inclusi macOS e Windows.
La suite frontend ha 13 test passati e uno ignorato; `cargo xtask check` e
audit Codira sui file supportati sono passati per questo lotto.
Un lotto sui sottosistemi prioritari rafforza le prove Trace dei parser di
configurazione ingestion/USB, registra gli errori dei due wrapper DICOM e
distingue le span del wrapper e della seam JSON AIFA. La
[ricevuta AIFA, DICOM e configurazione](verification/2026-11-21-log-aifa-dicom-config.md)
documenta le fixture e i limiti: niente servizio AIFA, dati clinici o dispositivi
reali; il successo del wrapper AIFA tramite trasporto reale non è dimostrato.
Un successivo lotto verifica la cache FI/RCP e il riconoscimento di file DICOM
con fixture sintetiche, registrando nel censimento 13 elementi nel rispettivo
contesto; la ricevuta precisa i rami non esercitati. `cargo xtask check` e
l'audit Codira sui file supportati sono passati; 12 asset non sono indicizzati.
Un ulteriore lotto verifica parser AIFA, digest e anteprima DICOM e span CLI
di generazione con fixture sintetiche. La ricevuta documenta i limiti degli
oracoli e dei rami osservati; il gate completo e l'audit Codira sui file
supportati sono passati anche per questo lotto.
Il lotto successivo verifica il ritorno anticipato AIFA e i validatori persona,
e classifica le stringhe d'errore DICOM nella proiezione Trace. La ricevuta
riporta i rami non provati e il primo gate fallito durante la modifica del test;
dopo la correzione `cargo xtask check` e l'audit Codira sono passati.
Il lotto successivo verifica la proiezione candidati AIFA, il parser UI e la
span del decoder DICOM con fixture sintetiche; la ricevuta descrive i limiti.
`cargo xtask check` e audit Codira sui file supportati sono passati.
Il lotto successivo conserva nel Trace status e dettaglio di lettura del body
AIFA fallita e verifica percorso opzionale e wrapper immagine USB Linux con
fixture sintetiche. La ricevuta riporta i limiti; `cargo xtask check` e audit
Codira sui file supportati sono passati.
Un ulteriore lotto verifica selezione delle sezioni TOML e controllo della
radice immagine USB con directory e symlink temporanei. La ricevuta riporta i
limiti; `cargo xtask check` e audit Codira sui file supportati sono passati.
Un ulteriore lotto verifica i percorsi predefiniti di configurazione e USB con
fixture sintetiche; la ricevuta precisa i casi non coperti. Gate completo e
audit Codira sui file supportati sono passati.
Un ulteriore lotto verifica il rifiuto di una root TOML non tabellare e il
conteggio di byte di una sorgente USB sintetica. La ricevuta documenta i limiti;
gate completo e audit Codira sui file supportati sono passati.
La fixture del percorso USB è stata resa indipendente da una root temporanea
relativa; test mirato con `TMPDIR` relativa, gate completo e audit Codira sui
file supportati sono passati. Un primo percorso relativo errato nella fixture
si è arrestato nel setup ed è stato corretto prima della prova riuscita.
Un lotto successivo verifica i resolver dei percorsi configurazione e il
fallimento iniziale del wrapper USB Linux senza dispositivi fisici. Restano
fuori preflight, copia e postflight USB, come precisato nella ricevuta;
`cargo xtask check` e audit Codira sui file supportati sono passati.
Un ulteriore lotto rafforza le prove della persistenza AIFA, dei validatori
TOML e della copia DICOM fallita. La ricevuta distingue i rami non esercitati;
`cargo xtask check` e audit Codira sui file supportati sono passati.
Un lotto successivo integra l'input della fingerprint AIFA, il viewer DICOM
assente e i messaggi CLI di paziente assente o disabilitato e avanzamento;
la ricevuta distingue i casi ancora non provati. `cargo xtask check` e audit
Codira sui file supportati sono passati anche per queste fixture sintetiche.
Un ulteriore lotto completa la proiezione Trace del risultato di build CLI e
verifica query AIFA codificate e successo dei wrapper media DICOM sintetici;
la ricevuta riporta i limiti. `cargo xtask check` e audit Codira sui file
supportati sono passati anche per questo lotto.
Il gate `cargo xtask check` è passato con 374 test core e due ignorati;
l'audit Codira non rileva documentazione mancante nei file supportati.
Il lotto successivo aggiunge prove di span per ricerca/dizionario, catalogo
DICOM sintetico e rami JSON AIFA invalidi o non oggetto; le evidenze sono
collegate nel registro. Restano distinti il fallimento di lettura del body
AIFA, le prestazioni del log DICOM su cataloghi grandi e le prove reali.
`cargo xtask check` e audit Codira sui file supportati sono passati per questo
lotto; il registro mantiene i limiti di ciascuna prova.
Un successivo batch verifica nove primitive di validazione a Trace e una
ricerca AIFA sintetica con dati rappresentabili; una span AIFA è stata
rinominata per corrispondere alla funzione effettiva. Sette invocazioni macro
DICOM sono state revisionate nel contesto. La ricevuta conserva i limiti e un
fallimento di pulizia temporanea seguito da riesecuzione isolata riuscita.
`cargo xtask check` con `TMPDIR` dedicato e audit Codira globale sono passati;
le prove rimangono limitate ai casi sintetici riportati nella ricevuta.
Un successivo batch verifica profili di configurazione, viewer e filtri
DICOM, conferma e persistenza locale AIFA; le prove nel registro indicano i
soli casi esercitati. Restano separati gli errori filesystem e i servizi o
dispositivi reali non provati.
Il gate `cargo xtask check` con temporanei isolati e l'audit Codira globale
sono passati sul lotto profilo, viewer e persistenza.
Il proiettore del profilo ha ora una span propria; test sintetici verificano
anche i tag del DICOMDIR e il conflitto di aggiornamento AIFA senza scrittura.
La ricevuta distingue tag ed errori non provati e assenza di servizio reale.
Il gate completo `cargo xtask check` con temporanei isolati e l'audit Codira
globale sono passati anche su questo lotto.
Un batch successivo verifica scoring AIFA e riferimenti IMAGE DICOMDIR con
fixture sintetiche; i parser CLI registrano ora anche argomenti ed errori
rappresentabili. La ricevuta documenta le prove e i rami non esercitati.
Il gate completo `cargo xtask check` e l'audit Codira globale sono passati
sui file supportati anche per questo lotto.
Un lotto successivo verifica le span della persistenza atomica AIFA, del
merge DICOM e del dispatch CLI nei casi sintetici descritti nella ricevuta.
Il merge DICOM registra i vettori rappresentabili in formato Debug a Trace;
gli errori filesystem e gli altri rami rimangono distinti dalle prove riuscite.
Il gate completo `cargo xtask check` e l'audit Codira globale sono passati
per il lotto; gli stati restano riferiti alle sole prove documentate.
Un nuovo batch verifica dettagli di errore AIFA, reset/manifest DICOM e
risoluzione dei percorsi configurazione con fixture; la ricevuta indica i
rami e i messaggi non esercitati.
Il gate completo `cargo xtask check` con temporanei isolati e l'audit Codira
globale sono passati anche per questo batch.
Un successivo lotto verifica download AIFA con callback sintetiche, errore
`read_dir` DICOM e helper CLI di parsing; questi ultimi registrano anche stato
precedente e messaggi di errore rappresentabili. La ricevuta conserva i limiti
di rete e filesystem dei casi provati.
Il gate completo `cargo xtask check` con temporanei isolati e l'audit Codira
globale sono passati; la review dei 30 record non ha rilevato attribuzioni
false nei casi documentati.
La conferma del candidato AIFA ha un evento GUI distinto; Trace registra
l’esito e il percorso selezionato dal picker USB, senza attribuire una causa
a `None`. Il test di integrazione database è stato eseguito separatamente.
Il click di importazione osservazioni è registrato come azione distinta; il
test di integrazione dei report parametri è stato eseguito separatamente.
Il click di revisione riferimenti AIFA è un evento distinto dall’esito del
caricamento; il test sintetico copre il caso riuscito. Anche il click di
avvio della build incrementale è registrato come azione distinta.

Decisione G2 del 2026-11-10: applicare `--repo-root` al preflight privacy
dei comandi CLI `build-patient` e `build-all`, come descritto nella
[ricevuta CLI](verification/2026-11-10-cli-build.md). Entrambi i comandi sono
collegati al core e il gate Linux è passato; la CLI nel complesso rimane
pending per i comandi e le qualifiche mancanti. Prossimo lavoro nel perimetro
approvato: DICOMDIR sintetico e confronto con un lettore indipendente.

Aggiornamento 2026-11-10: il manutentore sospende per ora la qualifica sulle
altre piattaforme e dà priorità ad AIFA, USB, DICOM e configurazione/CLI.
Sottoscheda P08.03 desktop: revisione dei riferimenti AIFA nella GUI,
conferma esplicita, probe FI/RCP, persistenza con lock advisory e controlli
di conflitto; gate `cargo xtask check` exit 0 su Linux. Una prova diretta del
servizio pubblico ha risposto per ricerca e coppia FI/RCP su un campione;
non costituisce qualifica end-to-end. Restano pending GUI interattiva e
servizio tramite il programma. Dettagli e limiti nella
[ricevuta](verification/2026-11-10-aifa-desktop.md). Le prove USB fisiche richiedono un supporto identificato;
per DICOM resta da affrontare l'indice DICOMDIR assente. La differenza sulla
validazione di `background_opacity = NaN` richiede una decisione G2 prima di
dichiarare completa la parità della configurazione.

Aggiornamento 2026-11-15: il manutentore richiede, per la parità operativa
AIFA, che la GUI mostri e consenta di selezionare anche i candidati da rivedere
quando esistono candidati esatti. La GUI attuale mostra solo gli esatti in
quel caso. Lavoro e verifiche restano da eseguire in
[P08.03](tasks/P08.03-portare-riferimenti-e-fogli-aifa.md); la capability AIFA
rimane pending. La CLI Python della baseline fissata usa anch'essa il fallback
`search.exact or search.review`, quindi il requisito richiesto non è una
equivalenza già accertata con quella specifica interfaccia.

Leggere [START-HERE.md](START-HERE.md). P11.01–P11.03 sono implementate e
verificate automaticamente su Linux. P11.04 ha una qualifica Linux parziale,
con un difetto di layout corretto e coperto da un test di clip headless; il
manutentore eseguirà ora i test Windows. Restano pending le prove interattive
native Linux, macOS, tecnologie assistive e USB fisica.
G1 approvato per egui/eframe 0.37.0. P08.03 è completata al livello
core; la capability AIFA resta pending finché il servizio reale non viene
qualificato. P09.01 fornisce il builder completo; P09.02 esporta i dati e i
report richiesti; P09.03 genera il frontend offline e P09.04 aggiunge
l'orchestrazione incrementale nel core.
P08.02 è completata, incluse estrazione dei segni
vitali, merge e celle descritte per tipo di valore.
Le pipeline PDF e Office sono implementate e verificate su Linux; la qualifica
browser P09.03 è stata eseguita su Linux. La parità Office completa, la parità
containers completa e il confezionamento multipiattaforma restano da verificare. Il crate desktop di
prodotto resta pianificato per P11. P07.06 ha portato la catalogazione DICOM;
P07.07 ha portato media, viewer HTML statici e anteprime non diagnostiche. La
capability DICOM rimane pending per i limiti indicati nella ricevuta.
P08.01 ha portato l'importazione di osservazioni tabellari; la capability
resta pending per fogli di calcolo non qualificati, sistemi operativi non
provati e integrazione frontend/database.

A ogni scheda aggiungere data, commit, comandi ed esiti effettivi, eventuali
skip con motivazione, evidenze, blocchi e successiva attività.
Non modificare retroattivamente questa cronologia per nascondere tentativi falliti.

## Consegna della preparazione

- Repository pubblico: https://github.com/marco0560/sanikey-ng.
- Primo commit: `9eeafcc4ff3d31271cae3bf72bc1d4d773d23bfd`.
- Pubblicazione iniziale su main verificata con lettura della ref GitHub.
- 73 file di bootstrap; 53 schede; 20 capacità con parità ancora pending.
- Controlli documentali e git diff --cached --check: superati.
- SaniKey Python: commit preliminare presente e working tree pulito.
- Al bootstrap Rust, corpus e comparatori non erano avviati; P03.01 ha creato
  il workspace minimo e P02.02 ha fissato il corpus. GUI e comparatori restano
  da realizzare.
- Il toolkit rimane da scegliere in G1.
- Ripresa iniziale prevista: P01.03; completata il 2026-10-26. La scheda
  successiva è P02.01, come registrato sopra.
