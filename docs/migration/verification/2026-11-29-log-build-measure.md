# Misura del logging su build sintetica Linux — 2026-11-29

Una build debug di `target/debug/sanikey` è stata eseguita con Rust 1.99.1 e il
corpus sintetico minimo `docs/migration/corpus/minimal`: una persona, due
record documentali, un duplicato e una serie di osservazioni importata. Sono
stati misurati con `time.perf_counter()` il processo `build-patient patient-a
-c <config> -m full -q`, inclusa l'apertura e chiusura della sessione log; ogni
livello ha usato un profilo e un output temporanei separati. Diagnostica e
Trace erano esplicitamente confermati. Un'unica esecuzione per livello:

Il binario misurato precedeva le successive modifiche di redazione CLI e
strumentazione delle osservazioni; i valori non qualificano quelle modifiche.

Una successiva esecuzione con il binario debug aggiornato e la stessa sorgente
sintetica ha completato la build in 1,533 s e prodotto 2.210.437 B. Un controllo
automatico dei record JSONL ha contato 1.073 ingressi e 1.073 uscite, senza
identificativi duplicati o orfani, con durata presente, ordine ingresso/uscita
e riferimenti ai genitori precedentemente registrati. La sessione dichiara
`coverage: incomplete`. Il confronto SQLite con la build senza log, sempre
sulla stessa sorgente, è passato. Il controllo riguarda i record prodotti da
questa sola build, eseguita prima delle successive modifiche alla redazione URL
e ai confini SQLite: non prova che tutte le chiamate previste siano strumentate,
né esamina la correttezza semantica di ogni argomento o risultato.

| Livello | Tempo osservato | Dimensione log |
| --- | ---: | ---: |
| Disattivato | 0,096 s | 0 B |
| Eventi | 0,129 s | 1.000 B |
| Diagnostica | 0,097 s | 1.002 B |
| Trace | 1,510 s | 2.200.911 B |

Il log Trace conteneva 1.071 ingressi e altrettante uscite di funzione. I tempi
non sono una stima affidabile di prestazioni: una singola sequenza, in ordine
fisso e con cache del sistema non controllata, non permette confronti statistici.
Diagnostica qui è CLI e non contiene testo GUI. La misura non rappresenta file
clinici grandi, USB, prestazioni release o consumi di memoria.

Nei log della prima sequenza le stringhe sintetiche `patient-a`,
`peso-sintetico.csv` e `laboratory` non compaiono nei livelli Eventi e
Diagnostica CLI, mentre compaiono in Trace. Questo controllo riguarda soltanto
tre marcatori noti e non dimostra l'assenza di ogni possibile dato privato.

Un primo confronto esatto SQLite fra build con sorgenti copiate in directory
diverse ha segnalato differenze nella tabella `documents`: i percorsi sorgente
erano diversi. Entrambe le build sono state ripetute con la stessa directory di
sorgenti e metadati sintetici, output separati e modalità full: disattivato
0,097 s, Trace 1,533 s e 2.205.279 B. `cargo xtask compare sqlite <db-off>
<db-trace> --query sintetico` ha restituito exit 0, senza differenze
significative. Questo confronta una sola fixture e non dimostra l'equivalenza
di ogni risultato o l'assenza di impatto temporale in tutti gli ambienti.
I log e i database temporanei non sono tracciati; non sono stati usati dati
reali o servizi di rete.

La successiva revisione di `write_source_snapshot` ha individuato la copia
incondizionata delle stringhe di snapshot introdotta dalla proiezione Trace.
La copia è ora condizionata a una sessione con Trace abilitato; la suite
`cargo test -p sanikey-core --lib integrity::tests -- --quiet` è passata con
tre test. La misura sopra precede questa modifica e non ne quantifica il
risparmio; la build misurata non eseguiva quel comando di integrità.

Una seconda fixture sintetica ha aggiunto a un documento testuale due marker
segreti: uno in assegnazione `api_key` e uno nell'userinfo di un URL. Quattro
build separate, con sorgenti e metadati identici, sono terminate con exit 0.
Il confronto SQLite di Eventi, Diagnostica e Trace rispetto alla build senza
log è passato in tutti e tre i casi. Nei log nessuno dei due marker è stato
rilevato né come stringa JSON decodificata né negli array JSON di byte
ricostruiti. La prova riguarda solo questi due tipi di segreto nella fixture;
non certifica ogni serializzazione o ogni dato privato possibile. La
Diagnostica misurata è quella CLI, non il testo della GUI.
