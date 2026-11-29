# Redazione dei metadati `findmnt` — 2026-11-29

Un risultato sintetico di `findmnt` conteneva assegnazioni di segreti nel
percorso del mount, nel filesystem e nell'UUID. La proiezione del payload era
redatta, ma la mappa interpretata veniva registrata nuovamente senza redazione.
Il test `findmnt_trace_redacts_secrets_in_returned_mount_metadata` ha riprodotto
la fuga a livello Trace prima della correzione.

Le proiezioni della mappa e dei risultati di ispezione/validazione ora applicano
il redattore ai valori testuali; il risultato restituito all'applicazione resta
invariato. Il test verifica anche l'UUID configurato, l'ispezione e la
validazione sintetiche e l'assenza di marker e percorso al livello Events.

Il primo comando di test con `--exact` e nome non qualificato ha selezionato
zero test. Il successivo ha eseguito un test e ha riprodotto la fuga; dopo la
correzione, un'estensione della fixture si è fermata sul margine di spazio
predefinito e lo ha impostato a zero. La prova mirata è poi passata e
`cargo test -p sanikey-core --lib linux_volume::tests -- --quiet` è passato
con 22 test. Tutti gli input sono sintetici: non è stata ispezionata o copiata
una USB fisica. Non sono coperte tutte le possibili forme di dati esterni.
