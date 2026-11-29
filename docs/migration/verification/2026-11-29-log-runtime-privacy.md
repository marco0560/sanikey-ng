# Trace del controllo privacy runtime — 2026-11-29

Una fixture sintetica con un identificativo e un percorso contenenti
assegnazioni di segreti ha riprodotto una fuga nel Trace: la proiezione della
configurazione e i messaggi di errore erano scritti senza redazione. Le
proiezioni ora redigono le assegnazioni riconoscibili. Il messaggio restituito
all'applicazione resta invariato.

La prova copre il rifiuto di un percorso nel repository ai livelli Eventi e
Trace, verificando l'assenza dei marker segreti nei log. Eventi non contiene il
dettaglio privato; Trace conserva il nome sintetico ordinario. L'errore è ora
costruito con una proiezione a segmenti che mantiene il testo ordinario tra
identificativo e percorso, senza cambiare il messaggio applicativo. La
redazione all'interno di un singolo segmento può comunque omettere contesto e
lo segnala con `[context_may_be_omitted]`, come documentato in
`docs/deployment.md`.
Un test CLI sintetico ripete il rifiuto di un percorso con assegnazione di
segreto: l'output applicativo mantiene il percorso originale, mentre il log
mantiene il contesto del rifiuto senza il marker segreto. Sono passati il test
CLI mirato e i nove test del modulo privacy.
La prova non dimostra l'identificazione di segreti privi di indicatori.
