# Verifica Trace: listing 7z e processi RAR

Data: 2026-11-29. Prova Linux con eseguibili shell sintetici e archivi marcatori;
nessun programma 7z/unrar di sistema o contenuto clinico.

## Confini strumentati

Il fallback esterno di `extract_7z_impl` invoca `7z l -slt -p-`; il Trace
registra strategia, eseguibile, argv, stdout catturato, codice/segnale/esito, e marca
stderr come non disponibile perché il comando continua a usare `Stdio::null()`.
L'esecuzione interna del processo resta omessa.

`extract_rar_impl` invoca `unrar t -p-` per validare e `unrar lb -p-` per
elencare. La validazione continua a redirigere entrambi gli stream a null; la
span registra argv, stato/codice/segnale e omissione esplicita di stdout/stderr. Il
listing mantiene stdout catturato e stderr a null: stdout viene registrato
dopo la redazione, mentre stderr è marcato non disponibile. Gli esiti di spawn
fallito sono distinti dagli exit non zero.

## Prova sintetica

Il test Linux
`seven_zip_and_rar_process_boundaries_trace_capture_and_omissions` avvia
script sintetici come processi reali e verifica:

- listing 7z riuscito e fallito, con codici 0/7 e stdout registrato;
- validazione RAR riuscita/fallita (codici 0/5), senza cattura degli stream;
- listing RAR riuscito/fallito (codici 0/9), con stdout catturato e stderr
  esplicitamente omesso;
- input argv, output dei membri, fallimenti applicativi e redazione di una
  assegnazione `api_key` scritta su stderr 7z;
- assenza dei testi di processo e delle span al livello Events.

`cargo test --offline -p sanikey-core --lib
containers::tests::seven_zip_and_rar_process_boundaries_trace_capture_and_omissions`
— 1 test passato.

## Omissioni effettive

- Non si osservano interni 7z/unrar, accesso ai byte dell'archivio, variabili
  d'ambiente o resource usage. Gli script non qualificano i binari reali né i
  formati RAR/7z reali.
- La prova non forza errori di spawn, termination signal, output non UTF-8 o
  timeout. Per i flussi nulli il contenuto non è recuperabile dal chiamante;
  il log registra l'omissione, senza alterare il comportamento dei comandi.

La fixture prova i rami sintetici descritti e non dimostra compatibilità con
ogni implementazione o versione di 7z/unrar.
