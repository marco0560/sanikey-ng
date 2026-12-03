# Piano di verifica della traccia aggregata

## Scopo e autorità

Questo documento organizza la verifica della traccia completa descritta nel
[piano approvato dei log multilivello](piano-log-multilivello.md). Quel piano
resta la fonte del contratto funzionale, dei livelli, della gestione dei dati e
dell'ambito GUI, core e CLI. Qui si definiscono unità di revisione, raccolta
delle prove, viste derivate e criteri per stimare il lavoro. Il documento non
attesta che una funzione sia già strumentata o coperta.

Le prove usano soltanto fixture e valori sintetici. La priorità iniziale è
Linux; i risultati non si estendono automaticamente a macOS o Windows.

## Proposta approvata e punto di partenza

Il 2026-11-17 il manutentore ha approvato di raggruppare la revisione per
funzioni e metodi e le prove per flusso, esaminando nel contesto closure e
macro ordinarie. La vista compatta è derivata: le voci originarie e il loro
stato restano consultabili. Questa organizzazione riduce duplicazioni e lavoro
amministrativo senza attribuire copertura per appartenenza a un gruppo.

Il 2026-11-21, su `c9b0ef0`, `cargo xtask log-inventory` riporta 3.126 voci
`unreviewed`: 764 funzioni, 146 metodi, 930 closure, 1.243 invocazioni e 25
definizioni di macro, 15 metodi `const` e 3 dichiarazioni di trait. Il numero
non è una misura di funzioni mancanti né di copertura. La stima preliminare
per analisi e prove Linux è 40–110 ore di lavoro, con confidenza bassa; esclude
l'entità delle correzioni ancora sconosciute e le qualifiche native non Linux.
Il campione della fase 3 deve sostituirla con una stima fondata su tempi
misurati, mantenendo espliciti limiti e lavoro escluso.

Nel censimento successivo del 2026-11-21, con le revisioni dei campioni
volume e frontend, le 3.326 voci si raggruppano in 1.117 gruppi; 1.086
contengono almeno una voce `unreviewed`. Le voci individuali sono 3.026
`unreviewed`, 281 `covered` e 19 `exception`. Il totale include anche
Windows e macOS e non è un conteggio del solo lavoro Linux. Gli stati si
riferiscono ai casi descritti nei record, non a percentuali di copertura.
L'inventario non eredita tutte le condizioni `cfg` dai moduli esterni e non
consente da solo di ricavare un denominatore Linux affidabile. I tempi dei due
campioni non sono ancora completi e separati per fase: l'intervallo 40–110 ore
resta preliminare e a bassa confidenza, senza aggiornamento numerico.

Un successivo censimento dello stesso giorno, dopo i lotti AIFA, DICOM e
configurazione, riporta 3.329 voci: 2.969 `unreviewed`, 341 `covered` e 19
`exception`. La vista contiene 1.117 gruppi, di cui 1.056 con almeno una voce
pendente. Anche questo riferimento include sistemi diversi da Linux e rimane
soggetto ai limiti di classificazione `cfg` descritti sopra.

## Unità di revisione e identità

- L'unità principale di revisione è la funzione o il metodo dichiarato nel
  codice sorgente. Si registrano anche visibilità, modulo proprietario e
  caratteristiche che incidono sulla tracciabilità, quando determinabili;
  il generatore attuale non fornisce automaticamente tutti questi attributi.
- Closure e macro ordinarie si esaminano nel contesto della funzione o del
  metodo che le contiene o le invoca. La revisione descrive se generano lavoro
  osservabile distinto e quale prova ne dimostra il comportamento; non conta
  automaticamente ogni espansione come una funzione sorgente aggiuntiva.
- Macro che producono strumentazione, funzioni `const`, codice generato e
  confini con librerie, FFI o programmi esterni sono casi speciali. Per ciascuno
  si registra il punto osservabile, la limitazione e la prova o eccezione
  motivata. Il codice interno di una dipendenza esterna non diventa coperto per
  il solo fatto di osservarne l'interfaccia.
- L'inventario usa ID opachi conservati in un registro: modificare il corpo di
  una funzione o aggiungerne un'altra non cambia automaticamente gli ID.
  L'identificatore collega un elemento alle prove documentate, ma non dimostra
  che le prove siano ancora sufficienti dopo una modifica pertinente: questa
  valutazione spetta alla revisione e ai test. La vista compatta conserva gli
  ID e non sostituisce le prove individuali.

La vista aggregata è consultabile con:

```bash
cargo xtask log-inventory | jq '.compact_view'
```

Gli identificatori e le revisioni correnti sono conservati insieme in
[`log-inventory.json`](log-inventory.json): ogni voce può avere un campo
`review`, distinto dalla presenza di istruzioni di trace nel sorgente. Il
file conserva anche gli identificatori di voci non più presenti. Il registro
storico separato conserva soltanto le revisioni precedentemente archiviate.
Per riprodurre la sola conversione dei due file originari, dalla radice del
repository si possono estrarre le versioni dal commit precedente e scrivere
il risultato in una directory temporanea:

```bash
trace_merge_dir="${TMPDIR:-/tmp}/sanikey-merge-check"
mkdir -p "$trace_merge_dir"
git show 59e317c:docs/process/log-inventory-ids.json > "$trace_merge_dir/ids.json"
git show 59e317c:docs/process/log-inventory-review.json > "$trace_merge_dir/reviews.json"
python3 scripts/trace_inventory_ids.py --unify --ids "$trace_merge_dir/ids.json" --reviews "$trace_merge_dir/reviews.json" --output "$trace_merge_dir/inventory.json"
```

La destinazione non deve esistere già; il risultato riproduce i dati al
momento della conversione, prima delle successive aggiunte al registro.
Il campo facoltativo `instrumented` indica una verifica esplicita della
presenza (`true`) o assenza (`false`) delle istruzioni per la voce; la sua
assenza significa che non è stata verificata. `trace_tests` elenca invece i
test individuati e non viene dedotto dal primo campo. Un riferimento a un test
non dimostra automaticamente che sia passato o che controlli ogni comportamento.
Una voce con `instrumented: false` può indicare `instrumentation_exception`
quando esiste una ragione specifica, ad esempio una firma `const` che non può
invocare il logger runtime conservando l'API attuale. Le funzioni senza span e
senza eccezione restano lacune da correggere, non eccezioni automatiche.
Il report derivato espone anche `outer_trace_macro` quando l'intero corpo è una
singola macro di trace riconosciuta e la sua etichetta corrisponde al nome
della funzione. `outer_trace_wrapper` applica lo stesso controllo a un insieme
definito di funzioni wrapper. Sono riscontri sintattici: non verificano il tipo
proprietario completo, le espansioni, gli argomenti, i risultati o i test.

Quando si aggiungono elementi sorgente, aggiornare il registro con
`python3 scripts/trace_inventory_ids.py`. Il comando assegna numeri nuovi alle
sole chiavi non ancora registrate e non riutilizza quelli precedenti. Il
registro mantiene percorso, contesto, tipo, nome, condizioni e occorrenza;
una rinomina o uno spostamento richiede quindi di riconciliare esplicitamente
la chiave se si vuole conservare l'ID. Closure, macro e altre voci identiche
nello stesso contesto sono distinte dall'ordine relativo: inserimenti o riordini
fra tali duplicati richiedono un controllo manuale. Nessun ID certifica che un
test sia stato eseguito o che continui a coprire il comportamento modificato.

Le ricevute storiche descrivono verifiche e criteri usati nel momento in cui
furono scritte. La migrazione ha sostituito gli identificatori precedenti; gli
ID storici `H` non sono attribuiti automaticamente a funzioni correnti quando
la corrispondenza non è certa. Il registro attivo usa ID `T`.

Ogni gruppo indica il simbolo proprietario, gli ID delle voci e i conteggi per
stato; le voci prive di una funzione proprietaria sono raccolte per file. I
conteggi riassumono gli stati individuali esistenti e non li modificano.
Il censimento è sintattico: non espande le macro né valuta le condizioni per
piattaforma o feature. Inoltre macro dichiarate con `cfg(test)` e funzioni in
blocchi `extern` marcati `cfg(test)` possono comparire tra le voci; vanno
riconosciute durante il triage, senza considerarle automaticamente produzione.

Gli stati descrivono solo ciò che è stato verificato, per esempio revisione
completata, prova associata, eccezione motivata o verifica pendente. Non sono
percentuali di copertura e non autorizzano a promuovere automaticamente una
funzione a coperta perché il modulo o il flusso ha superato una prova.

## Fasi

### 1. Preparare il riferimento

1. Leggere il piano dei log multilivello, l'inventario corrente e lo stato Git.
2. Annotare il commit e le eventuali modifiche locali incluse nella revisione.
   Conservare separatamente le modifiche locali non pertinenti e non includere
   dati privati o log reali.
3. Definire il perimetro di produzione per crate e moduli, separando codice di
   test, fixture, dipendenze e artefatti generati.

**Accettazione:** il riferimento è riproducibile; ogni esclusione di ambito è
motivata; nessun dato sanitario o configurazione privata entra nelle prove.

### 2. Censire e revisionare le voci

1. Estrarre l'elenco delle funzioni e dei metodi di produzione per modulo,
   includendo simboli pubblici e privati.
2. Collegare ogni voce al contesto proprietario di closure e macro ordinarie.
3. Segnalare separatamente macro di tracing, `const`, generazione di codice e
   confini esterni; annotare come verificare gli argomenti e i risultati
   rappresentabili senza attribuire osservabilità a codice non strumentabile.
4. Assegnare identificatore, stato, motivazione e riferimenti alle prove
   per ogni voce. Non dedurre l'implementazione dalla sola presenza di una macro
   o da un grafo statico delle chiamate.

**Accettazione:** l'inventario copre il perimetro sorgente dichiarato; ogni
elemento escluso, speciale o non risolto compare esplicitamente con motivazione.

### 3. Misurare un campione e aggiornare la stima

1. Selezionare uno o due moduli rappresentativi, includendo ove possibile
   funzioni semplici, flussi ramificati e almeno un caso speciale.
2. Registrare separatamente il tempo per censimento, revisione, preparazione
   delle fixture, prova del flusso e analisi delle eccezioni. Annotare numero
   di funzioni/metodi, dimensione e caratteristiche del modulo, interruzioni e
   attività escluse.
3. Calcolare una stima aggiornata per il perimetro rimanente a partire dai
   tempi e dalle caratteristiche osservate, mostrando intervallo e ipotesi.
   Distinguere il tempo di revisione statica da quello necessario a costruire
   e far girare le prove. Non estrapolare una precisione maggiore di quella
   sostenuta dal campione.

**Accettazione:** tempi e denominatori del campione sono verificabili; la
stima aggiornata esplicita incertezza, differenze tra moduli e lavoro escluso.
Il campione non vale come dimostrazione di copertura dell'intero repository.

### 4. Verificare per flusso con prove batch

1. Raggruppare le prove sintetiche per flusso operativo, così che una singola
   esecuzione eserciti le funzioni pertinenti e verifichi il comportamento
   coordinato.
2. Per ciascun flusso controllare gli eventi attesi, correlazione e ordine,
   ingresso e risultato rappresentabili, durata ed errori, secondo il contratto
   del piano multilivello.
3. Verificare separatamente redazione dei segreti, isolamento del livello
   Eventi, acquisizione dei testi GUI previsti in Diagnostica e dichiarazione
   delle omissioni o dei limiti di Traccia completa.
4. Associare l'esito batch alle singole voci effettivamente esercitate. La
   revisione statica, l'esecuzione del flusso e la prova specifica di una voce
   restano evidenze distinte; una prova batch non marca come coperti i membri
   solo perché appartengono allo stesso flusso.
5. Per i casi speciali, aggiungere prove mirate o un'eccezione con ragione,
   confine osservabile, rischio residuo e criterio per riaprire la revisione.

**Accettazione:** ogni esito è ripetibile con fixture sintetiche e collegato
alle voci che ha effettivamente verificato; i mancati passaggi e le eccezioni
restano visibili.

### 5. Produrre e controllare la vista compatta

1. Generare la vista compatta dai record individuali, mantenendo per ogni riga
   ID, modulo, stato e riferimento alle prove o alla motivazione.
2. Rendere distinguibili voci verificate, pendenti, escluse ed eccezioni senza
   un totale che possa essere interpretato come copertura automatica.
3. Riconciliare ogni riga compatta con il record sorgente e rilevare ID
   mancanti, duplicati e obsoleti.
4. Definire una sola appartenenza primaria deterministica per ogni voce;
   eventuali collegamenti secondari ai flussi non devono duplicare i conteggi.
   Le associazioni non ricavabili dal generatore vanno dichiarate e verificate.

**Accettazione:** la vista è ricostruibile dai record dettagliati, non perde
identità né eccezioni e non trasforma uno stato aggregato in copertura
individuale. Il confronto automatico deve riconciliare ogni voce esattamente
una volta nella partizione primaria, riportare gli elementi senza proprietario
e conservare i conteggi dei singoli stati; gli indizi non sono prove.

### 6. Qualificare le piattaforme e chiudere il ciclo

1. Eseguire prima le verifiche disponibili su Linux e registrare sistema,
   toolchain, comando, esito e limiti.
2. Pianificare e registrare prove native distinte per macOS e Windows. Finché
   non sono eseguite, indicarle come pendenti; il successo Linux non le
   sostituisce.
3. Aggiornare la stima dopo il campione e dopo cambiamenti sostanziali al
   perimetro. Riportare separatamente lavoro completato, fallimenti,
   eccezioni e qualifiche mancanti.

**Accettazione:** ogni affermazione di piattaforma è sostenuta da un'esecuzione
su quella piattaforma e dalla relativa evidenza; nessuna parità è dedotta.

## Validazioni del documento e delle evidenze

Per ogni ciclo, verificare la completezza dei collegamenti tra record individuali,
batch e vista compatta,
assenza di segreti o dati reali, e riproducibilità dei comandi e delle fixture.
I test del prodotto e il gate completo restano quelli richiesti dal piano
multilivello e da `CONTRIBUTING.md`; la presente pianificazione, da sola, non li
esegue né ne dichiara il superamento. Una modifica alla strumentazione deve
essere validata con i controlli pertinenti e, alla chiusura della fase coerente,
con `cargo xtask check`, senza saltare hook o controlli.

Per modifiche esclusivamente documentali si applicano i controlli documentali
di `CONTRIBUTING.md`: collegamenti Markdown locali, coerenza del contenuto e
`git diff --cached --check` prima del commit.

## Rischi e mitigazioni

| Rischio | Mitigazione |
| --- | --- |
| Una prova batch viene letta come copertura di ogni funzione del flusso. | Collegare gli esiti solo alle voci dimostrate e conservare distinto lo stato di revisione. |
| Cambiamenti di sorgente rendono obsolete le prove. | Vincolare ID ed evidenza all'hash e riaprire le voci il cui hash cambia. |
| Macro, `const` o codice generato nascondono lavoro o non accettano tracing runtime. | Esaminare il contesto proprietario, documentare il confine e richiedere prova mirata o eccezione motivata. |
| L'osservazione dei confini esterni è scambiata per traccia interna della dipendenza. | Registrare solo dati disponibili all'interfaccia e dichiarare non osservato il codice interno. |
| La stima basata su pochi moduli è troppo ottimistica o precisa. | Pubblicare ipotesi e intervallo, distinguere i tempi e aggiornarli con nuove misure. |
| Evidenze sintetiche o Linux sono interpretate come validazione multipiattaforma o realistica. | Etichettare origine, piattaforma e limite; usare prove sintetiche e qualifiche OS distinte. |

## Reversibilità

Il piano non richiede modifiche al logger o al contratto funzionale. Se il
formato della vista o il metodo di raccolta non è praticabile, conservare gli
inventari e le prove individuali già prodotti, segnare il limite e sospendere
la sola vista derivata o la stima interessata. Correggere il metodo e
rigenerare gli artefatti derivati dal riferimento fissato; non alterare le
evidenze originali per farle coincidere con la nuova vista. Un cambio di
contratto torna al piano multilivello e al processo di approvazione G2.
