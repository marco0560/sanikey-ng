# Proiezione degli errori già classificati — 2026-11-29

Una revisione ha rilevato che diversi proiettori di `OperationError`
riclassificavano il messaggio attraverso un'euristica testuale, perdendo la
classificazione esplicita associata all'errore. I proiettori tipizzati dei
flussi Linux esaminati usano ora la proiezione già classificata. Il messaggio
applicativo rimane invariato.

Prove dirette sintetiche con `OperationError::new_secret` verificano i
proiettori di AIFA, container, export, export simulato, frontend, metadati,
database, pipeline TXT, copia e composizione USB. La prova diretta dimostra il
contratto dei proiettori; non dimostra che ogni flusso operativo possa produrre
un errore esplicitamente segreto. La validazione immagine USB è stata inoltre
esercitata con un manifest sintetico invalido, senza una USB fisica.

Alcune macro generiche registrano ancora risultati con formattazione `Debug`:
la presenza di una proiezione classificata accanto a tale formato non prova
che il valore Debug ne preservi la classificazione. Questi confini richiedono
ulteriore revisione; la prova dei proiettori tipizzati non li qualifica.

Una successiva revisione ha introdotto proiezioni tipizzate per i risultati
`OperationError` nelle macro dei flussi build, configurazione, inventario,
regole dei parametri e immagine USB. Le prove sintetiche includono errori
ordinari, segreti espliciti e proiezioni miste con testo ordinario e segmenti
segreti; il messaggio applicativo resta invariato. Le macro restanti e tutti i
percorsi non esercitati non sono automaticamente qualificati. La suite
`cargo test -p sanikey-core --tests` è passata con 497 test unitari, tre
ignorati, e tutte le integrazioni core; Clippy core con tutti i target è passato.
