# Trace del confine rsync — 2026-11-29

Il ramo Linux `run_rsync_mirror` registra in Trace i percorsi e gli alberi di
input e il risultato del mirror. La span figlia `usb_copy::rsync_process`
registra l'argv nativo passato al processo, l'esito, codice o segnale e i casi
annullamento, avvio e attesa falliti. Gli stream sono già diretti a `null` dal
prodotto: la traccia dichiara l'omissione dei contenuti. Anche il runtime
interno del processo è dichiarato esterno e non osservabile. I messaggi di
errore sono redatti prima della registrazione.

Il test sintetico
`usb_copy::tests::synthetic_rsync_boundary_trace_correlates_result_and_keeps_events_private`
esegue uno script finto per successo, uscita con codice 23 e annullamento;
verifica correlazione, argv, redirezioni, esiti e assenza di percorsi e dati
privati al livello Events. Il test mirato è passato su Linux.

La prova non qualifica il programma rsync installato, il contenuto degli
stream scartati, tutti gli errori di avvio/attesa o una USB fisica. Non sono
stati usati dati reali né dispositivi fisici.
