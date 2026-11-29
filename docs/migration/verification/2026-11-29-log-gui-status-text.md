# Testo degli errori GUI in Diagnostica — 2026-11-29

Un test sintetico ha riprodotto la registrazione dell'involucro JSON della
proiezione classificata al posto della frase visibile. Nelle operazioni di
build e copia il prefisso dello stato era inoltre separato dalla proiezione;
lo stesso problema riguardava il nome della persona nell'importazione.

Il testo diagnostico è ora ricostruito dalle proiezioni testuali note,
compresi i segmenti annidati, e conserva prefissi e ordine della frase
visualizzata. Un segmento identificato come segreto diventa
`[secret_omitted]`; una proiezione non riconosciuta non viene riportata come
testo. Il valore visualizzato nella GUI rimane invariato.

Il test mirato di presentazione prima della correzione è fallito mostrando
JSON anziché la frase attesa. Dopo la correzione `cargo test -p
sanikey-desktop -- --quiet` è passato con 78 test. La prova sintetica dei
worker verifica i record `displayed_text` effettivi, confrontando il testo
ordinario completo e quello con il solo segmento segreto sostituito; verifica
anche che Eventi non contenga i valori privati. Una prova separata esercita
l'importazione delle osservazioni e il cambio di stato. Le prove usano frame
egui sintetici, non una finestra nativa con operatore.

Una prova successiva ha riprodotto un secondo difetto: una proiezione non
ricostruibile veniva marcata come segreto. Ora il record `displayed_text`
riporta `omission_reason: unsupported_type` e `secret_omitted: false`; un
segreto identificato conserva il proprio indicatore distinto. La prova usa
Eventi, Diagnostica e Trace, ripete la stessa omissione e verifica il cambio
prima a segreto e poi a testo privato. Il testo non ricostruibile rimane
omesso: la prova non dimostra che tutte le proiezioni siano rappresentabili.
