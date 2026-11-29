# Trace PDF, worker Tesseract e confine Office — 2026-11-29

La lettura dei due pipe di Tesseract avveniva in thread senza il contesto
thread-local della sessione. I worker usano ora un collegamento Trace esplicito
quando il livello è attivo. La prova con processo sintetico verifica le span
di lettura e join, il `parent_call_id` rispetto a `run_tesseract` e una coppia
di creazione e rilascio per ciascun collegamento. La stessa prova esercita
successo ed errore di processo; non qualifica l'interno di Tesseract.

Sono state aggiunte span per binding PDFium, conversione dell'errore e helper
di lettura/join. Handle e componenti esterni non rappresentabili sono indicati
come omissioni. `cargo test -p sanikey-core --lib pdf::tests` è passato con
11 test. La modifica riguarda la registrazione e non cambia il risultato del
processo, né dimostra tutte le combinazioni di errori dei decoder.

Nel confine Office, stdout e stderr del processo sono rediretti a `null` e
quindi non osservabili: Trace li dichiara ora esplicitamente omessi. La prova
con `/bin/sh` sintetico verifica exit code, segnale e assenza dei marker
emessi; `cargo test -p sanikey-core --lib office::tests` è passato con 10 test
e uno ignorato. Non viene eseguito Office reale da questa fixture.
