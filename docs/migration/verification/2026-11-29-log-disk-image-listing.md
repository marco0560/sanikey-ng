# Verifica Trace: processi di elenco delle immagini disco

Data: 2026-11-29. Prova Linux con eseguibili shell sintetici e immagine
marcatore sintetica; nessun contenuto clinico o comando reale 7z/bsdtar.

## Gap e modifica

`extract_disk_image_impl` invocava `7z l -slt -p-` e, al fallimento del listing
o dell'estrazione 7z, `bsdtar -tf` come fallback. Prima le chiamate listing non
avevano span proprie, ignoravano stderr e non distinguevano il percorso
primario dal fallback. Ora ogni invocazione passa da
`containers::disk_image_listing`, che registra strategia, flag fallback,
programma, argv con sorgente, esito di spawn/processo, codice/signal, stdout,
stderr e l'omissione dell'esecuzione interna del programma. I testi passano
per la redazione delle assegnazioni segrete; byte non UTF-8 sono registrati
come array se non contengono segreti riconoscibili, altrimenti si omettono i
byte grezzi mantenendo testo redatto e lunghezza.

## Prova

Il test aggregato Linux
`disk_image_listing_trace_captures_success_failure_and_bsdtar_fallback` usa
script eseguibili sintetici che vengono realmente avviati dal sistema:

- `7z l` riesce e la sua estrazione produce il file atteso; non parte bsdtar.
- `7z l` termina con codice 7 e stdout/stderr sintetici; `bsdtar -tf` riesce e
  il membro viene estratto dal processo fallback.
- `7z l` termina con codice 7 e `bsdtar -tf` termina con codice 9; la funzione
  restituisce errore e il log contiene entrambe le invocazioni correlate.

Il batch controlla cinque span di listing, ordine e strategia primaria/fallback,
stream presenti, codici di uscita, omissione degli interni, redazione di un
marcatore `api_key` su stderr e assenza di span/stdout al livello Events.
`cargo test --offline -p sanikey-core --lib
containers::tests::disk_image_listing_trace_captures_success_failure_and_bsdtar_fallback`
— 1 test passato.

## Omissioni effettive

- I listing e i byte di stderr/stdout sono osservati solo al confine del
  processo. Non si osservano gli interni 7z/bsdtar, l'accesso dell'eseguibile
  ai byte sorgente, variabili d'ambiente, resource usage o operazioni
  filesystem interne.
- Gli script provano argomenti, cattura, codici e fallback, ma non qualificano
  le versioni reali di 7z/bsdtar né i formati immagine reali. Il batch non
  forza errore di spawn, signal, output non UTF-8 o timeout del listing.
- Gli output delle fixture sono piccoli; non sono misurati limiti di memoria o
  dimensione per output stdout/stderr molto grandi.

La prova dimostra i tre percorsi sintetici elencati, non la correttezza di
listing o estrazione per ogni formato e implementazione esterna.
