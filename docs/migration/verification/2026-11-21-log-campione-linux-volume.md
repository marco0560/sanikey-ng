# Campione di revisione log: volume Linux

Data: 2026-11-21. Riferimento: commit
`e5f77380715d71f57169a9736b92ce40a35f41cd`; sorgente
`crates/sanikey-core/src/linux_volume.rs`, SHA-256
`d51564bb6878684c0823e17fcf0a4eba225f11276503ba84463041bae95d44dc`.
Perimetro: solo il modulo di produzione Linux e i suoi test sintetici; non
sono state usate configurazioni private o supporti USB fisici.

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
