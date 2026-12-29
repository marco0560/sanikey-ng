# Proposta di supporto bidirezionale per la GUI

La modifica approvata è ora integrata nel workspace tramite il fork locale
descritto in [vendor](../../vendor/README.md). Il presente documento conserva
la diagnosi e i criteri di verifica; le prove native di IME e accessibilità
rimangono da eseguire.

## Problema verificato

La GUI usa eframe/egui/epaint 0.37. Il motore epaint installato riconosce i
glifi e usa HarfRust per lo shaping, ma non applica il riordino bidirezionale
dei paragrafi: `text/unicode.rs` segnala che i controlli bidi non sono ancora
interpretati e `text/text_layout.rs` indica che la suddivisione in run per
script e direzione non è ancora implementata. La copertura dei glifi e il
fallback dei font non colmano questa lacuna.

I cursori, il rilevamento della posizione del clic e la selezione di `TextEdit`
dipendono dal layout e dagli indici di `Galley`. Riordinare soltanto le stringhe
visualizzate, forzare l'allineamento a destra o sostituire il solo layouter non
garantisce modifica e selezione corrette per testo misto arabo/latino. Il
catalogo arabo e la guida tradotta non equivalgono a supporto arabo completo.

## Percorso proposto

Mantenere egui come toolkit e predisporre una modifica mantenuta separatamente
di epaint/egui, da integrare solo dopo revisione dell'impatto:

1. Applicare l'algoritmo bidirezionale Unicode ai paragrafi e suddividere i run
   per direzione, script e faccia del font prima dello shaping.
2. Conservare una mappatura fra indici logici, cluster e posizioni visuali per
   wrapping, hit testing, cursori e selezioni, senza invertire i dati salvati.
3. Adeguare navigazione, editing, IME e accessibilità alla stessa mappatura.
4. Verificare che gli altri sistemi di scrittura e i file TOML non cambino
   contenuto o ordine logico, e documentare manutenzione e aggiornamenti del
   componente modificato.

La modifica tocca dipendenze condivise e il percorso di testo dell'intera GUI;
richiede una decisione sulla manutenzione del fork o sull'eventuale contributo
upstream. La sola presenza di `unicode-bidi` nel lockfile transitivo non
integra queste funzionalità nel renderer.

## Verifiche necessarie

Usare fixture sintetiche con arabo, latino, numeri, parentesi, punteggiatura,
controlli bidi, lettere combinate e legature. Coprire wrapping e rendering,
round trip clic/cursore, selezione in entrambe le direzioni, frecce e parole,
modifica, taglia/incolla e composizione IME; verificare anche la conservazione
del testo logico e la regressione delle altre lingue. Le prove automatiche
devono essere seguite da verifica di interfaccia e accessibilità su Linux,
Windows e macOS: una compilazione multipiattaforma non è prova della resa.

L'alternativa è valutare e approvare un toolkit diverso tramite un prototipo;
questo cambierebbe la scelta G1 e richiederebbe una migrazione della GUI.
