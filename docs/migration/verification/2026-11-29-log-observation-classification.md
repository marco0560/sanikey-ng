# Classificazione Trace delle osservazioni — 2026-11-29

Le fixture usano esclusivamente misurazioni e segreti sintetici. Durante
l'importazione, una colonna identificata come `api_key` poteva alimentare un
campo generico o un errore numerico: la classificazione della colonna si
perdeva e il valore poteva comparire successivamente negli span di errore.

La proiezione dei punti ora conserva temporaneamente la provenienza delle
colonne durante la costruzione: i valori di colonne ordinarie restano dati
privati registrabili, quelli di colonne identificate come segrete sono omessi.
La proiezione segue l'ordine finale dei punti e tratta anche note composte,
valori derivati e warning di data. Ai confini in cui l'intestazione non è
ancora disponibile, l'omissione della provenienza è dichiarata nel log.
Il sidecar non modifica `ObservationPoint`, i file importati o i metadati
curati.

`OperationError` conserva separatamente messaggio applicativo e proiezione
Trace. L'errore viene propagato in forma classificata attraverso core, CLI e
worker GUI. Dove il testo sicuro è ricostruibile, il log conserva il contesto
e sostituisce il valore segreto; altrimenti dichiara l'omissione. `message()`,
`Display`, `Debug`, confronto e clonazione mantengono il comportamento
applicativo verificato dai test. Nella GUI la proiezione è associata al testo
esatto e viene invalidata quando lo stato cambia: il testo successivo non
classificabile resta registrabile come dato privato.

I test sintetici coprono colonne segrete di data, numerico e nota, valori e
note ordinarie e statiche, ID e warning derivati, errori di parsing e ordine
finale. Il test CLI confronta testo e stato con e senza Trace; il test GUI
verifica testo visualizzato invariato, redazione in Diagnostica e Trace,
cambio di stato e assenza di payload a Eventi. I metadati curati della fixture
restano invariati. I test non dimostrano tutte le combinazioni di colonne,
errori, trasformazioni o piattaforme, né una GUI nativa con operatore.

La GUI usa `serde_json::Value` per conservare la proiezione classificata come
struttura, senza alterare il testo mostrato. La versione già fissata nel
workspace è stata dichiarata dipendenza ordinaria del crate desktop; il
contratto di `Value` è stato verificato sulla
[documentazione della versione 1.0.154](https://github.com/serde-rs/json/blob/v1.0.154/README.md)
tramite Context7. `cargo check --locked` per CLI e desktop è passato dopo la
correzione; prima la compilazione non-test falliva perché la dipendenza era
presente soltanto tra quelle di sviluppo.
