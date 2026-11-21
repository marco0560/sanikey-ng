# Campione di revisione log: volume Linux

Data: 2026-11-21. Riferimento: commit
`e5f77380715d71f57169a9736b92ce40a35f41cd`; sorgente
`crates/sanikey-core/src/linux_volume.rs`, SHA-256
`d51564bb6878684c0823e17fcf0a4eba225f11276503ba84463041bae95d44dc`.
Perimetro: solo il modulo di produzione Linux e i suoi test sintetici; non
sono state usate configurazioni private o supporti USB fisici.

Le osservazioni nella tabella descrivono il riferimento iniziale sopra
indicato; le prove aggiunte successivamente sono riportate nelle sezioni
seguenti.

Il censimento `cargo xtask log-inventory` riporta nel modulo 11 funzioni,
30 closure e 28 invocazioni macro. Il modulo è incluso dal crate solo su
Linux; le condizioni riportate per le singole voci non descrivono da sole
questa condizione del modulo padre. Tutte le voci del modulo risultano
`unreviewed` nel registro: questo campione non le promuove automaticamente.

| Funzione | Osservazione del campione |
| --- | --- |
| `inspect_linux_volume` | Test di lettura e logging su directory locale; errori `statvfs` non esercitati. |
| `trace_statvfs_result` | Test sulla proiezione sintetica dei campi; rami d'errore non dimostrati integralmente. |
| `calculate_available_bytes` | Test delle due dimensioni di blocco; overflow non esercitato. |
| `validate_linux_volume` | Il flusso wrapper completo resta da verificare. |
| `validate_volume_info` | Prove sintetiche di validazione e rifiuto; non qualifica un volume fisico. |
| `expected_uuid` | Prove sintetiche mirate; la copertura completa dei rami resta da valutare. |
| `is_likely_physical_target` | Prove sintetiche sui percorsi; non dimostrano hardware reale. |
| `find_mount_info` | Test degli argomenti, output, codici, errore di avvio e correlazione delle span; non osserva gli interni di `findmnt`. |
| `parse_findmnt_output` | Prove sintetiche di parsing e campi mancanti; copertura completa dei rami da verificare. |
| `trace_findmnt_payload` | I casi isolati e i payload non UTF-8 restano da verificare. |
| `usb_error` | Manca una prova individuale del risultato tracciato. |

`cargo test -p sanikey-core linux_volume::tests` ha restituito 10 test passati
e zero falliti. Il tempo trascorso del comando è stato 16 secondi, inclusa la
compilazione; Cargo ha riportato 0,05 secondi per l'esecuzione dei test. La
verifica è stata eseguita su Linux e non qualifica gli adattatori nativi di
altri sistemi.

Tempi misurati dall'esecutore con orologio UTC: 18 secondi di triage,
46 secondi di revisione statica e confronto con le prove esistenti, e
16 secondi per il comando mirato. Nessuna nuova fixture è stata preparata:
quel tempo, l'analisi completa delle eccezioni, le correzioni e il gate
completo **non sono misurati**. La revisione è parziale e non equivale a una
prova completa per funzione.

Il campione conferma che raggruppare gli elementi nel contesto delle funzioni
è fattibile, ma non fornisce ancora una velocità di verifica completa da
estrapolare. La stima preliminare 40–110 ore per Linux rimane a bassa
confidenza e non viene aggiornata numericamente sulla base di questi tempi
parziali. Il prossimo passo è completare le prove mancanti e misurare anche
preparazione, revisione delle eccezioni e correzioni, prima di ricalcolare
l'intervallo secondo il piano di verifica aggregata.

## Proseguimento del campione

Sul sorgente aggiornato, SHA-256
`84fbb34324853f286144feb0ccd14fc746901f9096fdf1a89a165ffd810cdd88`,
un nuovo test sintetico esercita l'overflow del calcolo dello spazio, un
payload `findmnt` non UTF-8 e `usb_error`. Controlla anche argomenti e
risultati registrati, correlazione tramite `call_id` e durata delle span.
Il comando mirato ha restituito 11 test passati e zero falliti, in circa
6 secondi complessivi; la preparazione e revisione del test hanno richiesto
150 secondi trascorsi. Questi tempi non comprendono la verifica completa del
modulo né il gate completo.

Restano da verificare, fra gli altri, il flusso completo di
`validate_linux_volume` e gli errori di `statvfs`; nessuna prova su USB
fisica è stata eseguita. Le voci del registro rimangono `unreviewed`: la nuova
prova non assegna automaticamente copertura e non basta a ricalcolare una
stima affidabile.

## Prove aggiuntive del wrapper

Sul sorgente SHA-256
`9f1d68faa40ba59ab1056650c02bde2f5703aeedc3257c3440a6342f0a0b4475`
tre test verificano la proiezione sintetica di un errore `statvfs`, il
fallimento del wrapper con directory inesistente e il successo in sola lettura
su una directory temporanea del filesystem locale. Quest'ultimo usa il
filesystem dell'host e non qualifica una USB. La suite mirata ha superato 14
test; preparazione e revisione hanno richiesto 106 secondi trascorsi e il
comando finale circa 6 secondi. Resta non verificata la conversione di un
errore reale della syscall `statvfs` dentro `inspect_linux_volume`.

Il registro individuale associa ora prove a `calculate_available_bytes`,
`find_mount_info` e `usb_error`, limitatamente ai casi descritti nei record;
non attribuisce copertura agli interni del programma esterno `findmnt`. Le
altre voci del modulo restano pendenti, incluse le closure e le macro.

## Span dei proiettori

Sul sorgente SHA-256
`603ebc7c674687938f25b9d3722c477c312e75022abc7d4f9852a1fe6726edf9`
`trace_statvfs_result` e `trace_findmnt_payload` hanno proprie span. I test
verificano ingresso, risultato, correlazione e durata per successo ed errore
`statvfs` sintetici e per payload JSON, testuale e non UTF-8; per `findmnt`
verificano anche l'annidamento sotto il wrapper. La suite mirata passa con
16 test. I tre record precedenti sono stati rivalidati e ricollegati al nuovo
hash; i due proiettori hanno record individuali propri. La proiezione di
errore sintetica non dimostra un errore reale della syscall.

## Span della validazione

Sul sorgente SHA-256
`3aec8cc8930d80f8cacb237e328497fc2e6a8cd1ac4ab7d081f2ea140e7eb21f`
un test batch controlla argomenti, risultati, `call_id` e durata per
`expected_uuid`, `is_likely_physical_target` e `validate_volume_info`.
Le fixture comprendono UUID discordanti, percorsi sintetici e una directory
locale canonicalizzata, successo e rifiuti per spazio, UUID e filesystem.
La suite mirata passa con 17 test. Il registro collega le tre funzioni alle
prove specifiche e riallinea i cinque record precedenti al nuovo hash. Le
fixture non qualificano mount o USB fisiche.

La prima preparazione del test ha richiesto 84 secondi trascorsi; il
completamento degli assert richiesti dalla revisione ne ha richiesti altri 226.
Il comando finale è durato circa 6,5 secondi. Non sono tempi separati per ogni
fase del piano né includono il completamento dell'intero modulo: da soli non
sono una base sufficiente per ricalcolare la stima complessiva.

## Wrapper, ispezione e parsing

Sul sorgente SHA-256
`d8efd878ef1d60a2489027b0bab04579df9a49698a25561e46f0a6990f8fd7c8`
le prove sono state ampliate per `inspect_linux_volume`,
`validate_linux_volume` e `parse_findmnt_output`: verificano argomenti,
risultati e correlazione delle span con input sintetici o filesystem locale
temporaneo. I 17 test mirati passano. Gli otto record precedenti sono stati
ricollegati al nuovo hash e i tre simboli hanno record individuali; questo
non qualifica un errore reale di `statvfs` né un supporto USB fisico.

Preparazione e modifica hanno richiesto 156 secondi trascorsi; il comando
mirato circa 14 secondi, compilazione inclusa. Il modulo ha ora prove
individuali per le 11 funzioni censite; restano da esaminare nel loro contesto
closure, macro, rami non esercitati e limitazioni operative. I tempi non sono
ancora separati per tutte le fasi richieste dal piano e non sostengono da soli
una nuova stima numerica.

## Revisione contestuale delle closure e delle macro

Sul medesimo hash, due revisioni indipendenti hanno esaminato 37 closure e
30 invocazioni macro nei rispettivi proprietari. Gli ordinali sotto sono
riferiti all'hash della sezione precedente. Gli stati individuali rimangono
`unreviewed`: la revisione non li promuove per semplice appartenenza a una
funzione con prove.

Le macro `vec!` e `json!` preparano prevalentemente campi e risultati delle
span; le prove associate ai proprietari ne osservano i valori nei casi
esercitati. Il `format!` ordinale 5 dipende dall'errore reale di `statvfs`,
non riprodotto. L'assemblaggio del risultato `findmnt` ordinale 60 è osservato
solo in parte. Il visitor non espande i token delle macro, quindi non censisce
separatamente eventuali invocazioni annidate al loro interno.

Per le closure, restano senza prova deterministica il mapping dell'errore
`statvfs` (ordinale 4) e alcuni rami dipendenti dai metadati restituiti
dall'host (7–9). Nel validatore sono da provare i casi di conversione della
riserva e overflow (36–38); nel parser rimane da verificare una fixture con
chiavi mancanti. Per l'UUID condiviso il ramo positivo ha una prova funzionale
precedente, ma manca una verifica esplicita della relativa span. Il comando
`findmnt` reale e l'USB fisica rimangono confini distinti dalle fixture.

La revisione macro ha richiesto 101 secondi trascorsi, quella delle closure
130 secondi; includono lettura e classificazione, non la correzione dei casi
residui né l'aggiornamento del registro. Le attività sono state indipendenti e
i tempi non costituiscono una misura completa del lavoro dell'intero modulo.

## Prove sintetiche dei casi limite

Sul sorgente SHA-256
`0634aa3856bef34ac6dccf09e40f059bbc9be212b54fc113bf705afde49cfcec`
il test `volume_validation_boundaries_and_missing_findmnt_keys_are_traced`
verifica riserva negativa, overflow della riserva e della somma con la
dimensione dell'immagine, UUID condiviso e risposta `findmnt` con chiavi
mancanti. Controlla risultati e span correlate; la suite mirata passa con
18 test. L'errore reale della syscall e la USB fisica restano fuori prova.
La preparazione iniziale ha richiesto 113 secondi e un successivo affinamento
non misurato separatamente; il test mirato finale circa 13 secondi.

La successiva revisione manuale ha collegato al registro le prove contestuali
di 32 closure e 28 macro, per i soli casi indicati nei rispettivi record.
Gli ordinali 4–9 e 60 rimangono `unreviewed`: riguardano la propagazione e
formattazione dell'errore `statvfs`, il comando `findmnt` e la proiezione dei
suoi metadati o dell'esito finale. L'ordinale 60 ha evidenza parziale, ma il
campo `mount_info` non è ancora verificato nell'uscita correlata. Nessuna
closure o macro è stata registrata come dotata di span autonoma.

## Composizione dell'esito findmnt

Sul sorgente SHA-256
`371223ae2de3251e77601e7cc7e3d7fafff554f4ab608f3d06d8cbdba1e307d6`,
`findmnt_trace_records_exit_streams_and_spawn_errors` controlla
`process_result` e `mount_info` nell'uscita correlata per successo, exit non
zero ed errore di avvio sintetici. La suite volume passa con 18 test. La
macro ordinale 60 ha ora un record di prova contestuale; restano pendenti gli
ordinali 4–9, relativi a `statvfs` e al collegamento con il comando reale.
Preparazione iniziale circa 71 secondi, test mirato finale circa 10 secondi.

## Iniezione sintetica per l'ispezione

Sul sorgente SHA-256
`bce36037b092ec1d70139a32ebaa0428515b6864bec9008d6cd259e2f54fea03`
una funzione privata permette di iniettare gli esiti delle chiamate a
`statvfs` e `findmnt`; il wrapper pubblico mantiene la propria span e lo schema
del risultato. La nuova span interna registra i callback come non
rappresentabili e mantiene la proiezione `statvfs_result` anche quando è
attiva soltanto la span pubblica.

Le fixture verificano `Err(PERM)` e arresto prima di `findmnt`, target e
conteggio delle chiamate, metadati completi e assenti. La suite core è passata
con 370 test unitari, due ignorati, nove test di integrazione e due doctest;
Clippy mirato e formattazione sono passati. I 72 record precedenti sono stati
riconciliati per simbolo e contesto; 14 nuove voci hanno prove individuali o
contestuali. Rimane pendente la closure ordinale 4 che avvia il comando reale:
la fixture non ne verifica direttamente programma e argomenti. L'errore
`statvfs` sintetico è verificato nella span interna, non in quella pubblica;
nessuna prova qualifica una USB fisica o gli interni di `findmnt`.

## Costruzione del comando findmnt

Sul sorgente SHA-256
`4b277ef8812fb94db2d97343b17ff92a9554246c339961c73e5d44769c75ecfc`,
il wrapper usa un builder privato tracciato. Il test sintetico verifica il
programma e gli argomenti effettivi, incluso un target con spazi e apici,
senza avviare processi. Una prova separata su filesystem locale verifica la
span del builder nel wrapper, l'esito registrato del processo e la coerenza
dei metadati osservati; accetta sia l'esecuzione sia l'errore di avvio.

Le 94 voci del modulo hanno ora record riferiti alle prove individuali o
contestuali descritte. Questo stato non dimostra tutti i rami, l'errore
`statvfs` sintetico attraverso la span pubblica, la disponibilità o la
correttezza di `findmnt` su altri host, né l'uso di USB fisiche.

Un primo avvio della suite core ha riportato `Text file busy` nel test
Tesseract; il test isolato e un successivo avvio della suite sono passati. La
causa del primo errore non è stata accertata. Il builder è stato poi adattato
per non costruire la proiezione JSON quando Trace è spento.
