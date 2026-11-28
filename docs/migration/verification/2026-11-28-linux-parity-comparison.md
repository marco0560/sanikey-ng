# Confronto Linux con la baseline Python — 2026-11-28

La baseline è il commit fissato in `../baseline.toml`, estratto in un'area
temporanea isolata con i metadati Git necessari ai test. Non sono state
apportate modifiche al repository Python. È stato usato l'ambiente Python
locale disponibile; questa prova non qualifica un'installazione pulita.
La toolchain Rust fissata dal progetto, 1.98.1, è stata installata in un'area
temporanea distinta dal sistema; gli archivi ufficiali sono stati confrontati
con gli SHA-256 del manifest di distribuzione e `cargo xtask verify-toolchain`
è passato. La prima installazione automatica ha incontrato errori DNS; i
componenti sono stati scaricati e verificati separatamente.

## Risultati osservati

- `python -m pytest tests/test_cli.py tests/test_dicom.py tests/test_leaflets.py -q`
  sulla baseline: 97 test passati. Prima della riesecuzione è stato necessario
  inizializzare la copia estratta come checkout dello stesso commit: l'archivio
  senza metadati Git non soddisfaceva i test che invocano Git.
- `python -m pytest tests/test_integrity.py -q` sulla stessa baseline: 5 test
  passati, indipendentemente dalla prova di confronto degli snapshot qui sotto.
- `python -m pytest tests/test_observation_imports.py -q`: 7 test passati sulla
  baseline; non dimostrano da soli la compatibilità degli output Rust.
- `python -m pytest tests/test_config.py -q`: 36 test passati sulla baseline;
  la differenza su `NaN` riportata sotto non è risolta da questa suite.
- `python -m pytest tests/test_usb.py -q`: 20 test passati e uno ignorato;
  non è una qualifica di trasferimento su supporto fisico.
- Il corpus minimo è stato copiato in directory temporanee separate. Dopo
  l'importazione delle osservazioni con la CLI Python della baseline, la build
  Rust ha restituito errore di importazione non aggiornata: Python e Rust
  cercavano lo stato persistente in layout differenti. La riproduzione usa
  solo dati sintetici; non dimostra incompatibilità con ogni importazione.
  Dopo la modifica al loader Rust, la build sulla stessa fixture importata da
  Python è riuscita: le righe `observation_series` e `observation_points` nel
  database coincidono con la build Python per la serie sintetica `peso`.
  Quando coesistono uno stato Python obsoleto e uno Rust aggiornato, il loader
  segnala un conflitto invece di escludere silenziosamente dati curati.
- Nel verso opposto un'importazione Rust sintetica ha prodotto una serie e un
  punto sotto `observations/imported/`, mentre il loader della baseline Python
  ha letto zero serie e punti. Questo esperimento caratterizza la compatibilità
  dei file persistenti, distinta dal solo successo della build Rust.
- Su una variante del corpus minimo senza manifesto di importazione
  osservazioni, entrambe le build sono riuscite con due documenti, un
  duplicato e due avvisi. Usando gli stessi documenti sorgente per entrambe,
  `cargo xtask compare sqlite <python-db> <rust-db> --query sintetico` ha
  restituito exit 0. Questa è una sola fixture, non la parità complessiva.
- Il confronto esatto della cache di estrazione della stessa fixture è fallito:
  per il CSV Python registra l'avviso `estrazione testo non supportata per
  .csv`, mentre nella cache Rust l'elenco era vuoto. Il documento TXT coincide.
  Dopo la correzione e una nuova build Rust completa sulla stessa fonte,
  `cargo xtask compare json` sulle due cache è passato (exit 0); il report
  contiene una sola occorrenza dell'avviso CSV.
- Il confronto esatto del frontend sulla stessa fixture è fallito: Rust ha
  prodotto in più `assets/LICENSE.md` e `usb-info.js` differisce per versione
  e formattazione JSON. La versione Python deriva dall'ambiente installato;
  la prova non stabilisce che la differenza di versione sia un difetto.
- `document-integrity before` di Python e Rust, eseguito sugli stessi file
  sorgente sintetici con directory snapshot distinte, ha prodotto file
  `.sha256` e `-mtime.tsv` byte per byte identici (`cmp`/`diff` exit 0). La
  prova non qualifica ogni filesystem o i percorsi non UTF-8.
- `list-patients` di Python e Rust, con la stessa configurazione sintetica,
  hanno restituito lo stesso elenco per una persona abilitata; con `--all`
  hanno prodotto lo stesso ordine e testo per due abilitate e una disabilitata.
  La prova non copre ogni possibile identificativo o errore.
- `validate-config` ha prodotto lo stesso testo e exit 0 per una configurazione
  sintetica valida; non sono confrontati tutti gli errori del validatore.
- Il confronto diretto delle prime implementazioni CLI su corpus sintetico ha
  rilevato due differenze: `scan-documents --no-stage-containers` non riporta
  contatore `esclusi` e warning di duplicato/formato non supportato;
  `extract-text` elabora anche il duplicato, che la baseline esclude. Entrambi
  i comandi restituivano exit 0. Quelle differenze non erano rilevate dalla
  sola suite CLI isolata.
  Dopo la correzione, i due comandi sono stati rieseguiti sulla stessa fixture:
  stdout e stderr coincidono byte per byte con Python e gli exit sono 0.
- Con un archivio ZIP sintetico contenente un documento, `scan-documents` con
  staging abilitato produce gli stessi contatori, stdout e stderr della baseline
  (confronto byte per byte, entrambi exit 0). Il test Rust verifica anche che i
  contatori di staging siano assenti con `--no-stage-containers`.
- I sette asset testuali del frontend Python e Rust confrontati direttamente
  coincidono byte per byte; i 6 test Python `test_frontend.py` sono passati.
  Questo confronto non qualifica tutte le interazioni nel browser.
- Il test Rust `chromium_opens_offline_pages_and_exercises_chart_flows`,
  normalmente ignorato, è passato con Google Chrome headless sull'host e dati
  sintetici: verifica apertura locale, ricerca e flussi del grafico. Nel
  sandbox Chrome non riusciva a creare prima la directory utente e poi i socket;
  la prova riuscita è stata eseguita fuori sandbox con directory XDG temporanee.
  Non è una prova su USB fisica né copre tutte le interazioni del frontend.
- La revisione AIFA CLI è stata esercitata con uno pseudo-terminale e una
  ricerca sintetica: selezione del secondo candidato e uscita senza salvare.
  In assenza di terminale, il report su una fixture sintetica corrisponde a
  Python; la prova non usa la rete e non replica i tasti freccia della UI Python.
- I risultati di estrazione delle fixture equivalenti HTML, DOCX, ODT, RTF,
  XLSX (numeri, data e booleano), ZIP, TAR.XZ e RAR coincidono byte per byte
  con quelli Python. Sono presenti anche test sintetici dell'inventario 7z
  nativo. L'inventario RAR richiede `7zz`, `7z` o `unrar`. I risultati non
  dimostrano la compatibilità di tutti i file di questi formati.
- Per un `.doc` sintetico chiamato `synthetic.final.doc`, generato con
  LibreOffice sull'host con profilo XDG temporaneo, le build Python e Rust
  hanno prodotto lo stesso testo non vuoto e nessun avviso nelle rispettive
  cache. Anche il resoconto di `extract-text --verbose` coincide. I tentativi
  nel sandbox non riuscivano a convertire il file; la prova copre un solo DOC.
- `process-dicom` non verboso è stato confrontato con Python su una fixture
  comune con ZIP annidati, un DICOM valido, un DICOM sciolto e un archivio
  vuoto: l'output coincide (`diff -u` exit 0). La prova non copre tutti i
  formati contenitore o supporti clinici.
- Con un DICOM illeggibile in uno ZIP sintetico, la riga DICOM non verbosa
  Rust coincide con Python e riporta `ok`. In modalità verbosa, invece, Rust
  espone un avviso sui metadati illeggibili che non compare nel riepilogo
  verboso Python: la differenza resta da valutare; `ok` non dimostra che il
  membro sia un DICOM valido.
- Il controllo in sola lettura `lsblk -dno TRAN,RM,TYPE` ha elencato soltanto
  dischi SATA e NVMe, senza dispositivi USB fisici; non è stata quindi eseguita
  una copia su supporto USB reale.
- Un test con l'eseguibile `rsync` realmente installato ha copiato un albero
  sintetico tra directory temporanee e verificato contenuti e rimozione di un
  file obsoleto. Non prova UUID, filesystem o rimozione di una USB fisica.
- Una richiesta HTTP pubblica AIFA con query sintetica `paracetamolo` ha
  restituito HTTP 200. Un eseguibile temporaneo che usa `AifaClient` Rust ha
  cercato `TACHIPIRINA` sulla rete host e ottenuto 10 candidati esatti; la
  verifica FI/RCP sul primo candidato non ha prodotto errori. Nel sandbox la
  prova falliva per risoluzione DNS. Si tratta di un solo campione; non prova
  la persistenza, l'interazione GUI né la classificazione di tutti i farmaci.
- La generazione DICOMDIR per istanze sintetiche senza indice è stata verificata
  con il lettore indipendente `pydicom` 3.0.2 fissato dalla baseline, inclusi
  indice assente o invalido, duplicati e controllo dei riferimenti ai file.
  I test includono un documento incapsulato privo del tipo MIME obbligatorio
  e un warning non bloccante; non qualificano supporti clinici reali.

## Prossime verifiche

Ripetere i confronti dopo la correzione del layout di importazione, verificare
la compatibilità in entrambe le direzioni e includere i casi di invalidazione
per fonti modificate. Qualificare separatamente il frontend, il servizio AIFA
e il trasferimento su un supporto USB fisico prima di dichiarare tali ambiti
equivalenti; le prove sintetiche non sostituiscono tali qualifiche.
Decisione G2 approvata il 2026-11-28: Rust rifiuta `background_opacity = NaN`,
che la baseline accetta; la differenza è un'eccezione deliberata alla
compatibilità stretta con Python.
La CLI implementa i comandi della baseline, ma restano differenze da risolvere
o qualificare: navigazione AIFA da terminale diversa; semantica di interruzione e errore delle
strategie USB e percorsi diagnostici di `scan-documents`. I test non qualificano tutte le
opzioni o il trasferimento su dispositivo fisico.
La strategia Rust `python` copia e verifica prima di rimuovere gli obsoleti;
la baseline svuota il target prima della copia. Gli esiti parziali in caso di
errore o annullamento non sono equivalenti. Il manutentore ha approvato questa
eccezione G2 il 2026-11-28: la copia non è atomica e una destinazione
interrotta può contenere file vecchi e nuovi.
