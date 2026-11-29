# Trace CLI e testo GUI — 2026-11-29

Le funzioni dei comandi CLI introdotti nei lotti di parità registrano al livello
Trace argomenti testuali e risultato (`stdout`, `stderr`, stato), con redazione
delle assegnazioni di segreti riconosciute. Le callback non rappresentabili
sono dichiarate come omissioni. La prova batch
`trace_command_help_boundaries_redact_secrets_across_flows` esercita quindici
confini sul percorso di aiuto e quattro ulteriori confini su aiuto o errori di
configurazione sintetica; verifica span correlate, redazione e isolamento del
livello Eventi. Per i 15 percorsi di aiuto confronta anche `stdout`, `stderr`
e stato nel record di uscita con il risultato restituito. Non prova tutti i
rami operativi né il contenuto interno delle
callback. `cargo test -p sanikey-cli` è passato con 49 test; il test batch è
stato rieseguito dopo l'ultima estensione.

La barra di progresso desktop usa per il rendering lo stesso testo classificato
registrato dal modello di presentazione. Il test
`diagnostic_session_captures_changed_status_and_profile_field` confronta
forme di testo renderizzate e log su frame sintetici, include cambiamenti di
stato e percorso, comparsa e rimozione di un avviso e progresso 42% e 84%.
`cargo test -p sanikey-desktop` è passato con 73 test. La revisione statica dei
widget non sostituisce la prova di ogni stato GUI, dei picker nativi o di una
sessione nativa con operatore. Il testo non classificabile segue la stessa
politica di quello privato; i segreti identificati sono esclusi. Una password
in un campo generico non è distinguibile con certezza.

Un secondo batch desktop, `diagnostic_batch_captures_conditional_review_aifa_errors_and_usb_text`,
confronta testo renderizzato e diagnostica su quattro frame sintetici di
revisione, AIFA, errori e report USB. Un terzo,
`trace_receive_worker_events_records_payloads_and_redacts_secrets`, controlla
le proiezioni degli eventi ricevuti da worker, inclusi preflight, osservazioni,
AIFA, build e vari esiti USB. Entrambi i test mirati sono passati. Il secondo
usa stati impostati direttamente; il terzo non esercita la variante annullata
per gli eventi generici di progresso e termine. Nessuno dei due prova le
operazioni interne dei worker, servizi AIFA o dispositivi fisici.

Una successiva revisione ha riprodotto la registrazione indebita di un valore
segreto sintetico passato in due token (`--api-key VALORE`). La CLI usa ora
una redazione condivisa che riconosce anche opzioni e valori separati e oscura
il valore identificato se viene ripetuto negli errori tracciati; i test coprono
anche valori contenenti `=` e i livelli Eventi e Diagnostica. Il funzionamento
normale della CLI e il testo mostrato all'utente restano invariati. La
rilevazione dipende da un indicatore riconoscibile: testo generico arbitrario
non può essere classificato con certezza.

Il batch `trace_usb_path_safety_decisions_are_correlated_and_redact_secret_paths`
usa directory sintetiche per le decisioni di sovrapposizione, parsing e privacy
tra Trace ed Eventi. `aifa_interactive_review_uses_pty_for_selection_and_exit_without_saving`
esercita su pseudo-terminale la selezione, l'uscita e una ricerca manuale con
segreto sintetico redatto. Le prove non usano AIFA reale né una USB fisica;
trasporto ed echo del terminale e dettagli interni della canonicalizzazione
sono segnalati come omissioni. `cargo test --offline -p sanikey-cli` è passato
con 53 test.

Il test `build_cli_log_levels_preserve_database_and_redact_synthetic_credentials`
esegue quattro build della stessa fixture sintetica: spento, Eventi,
Diagnostica e Trace. Confronta byte per byte i database prodotti e ricerca i
marker di assegnazione e credenziali URL nel JSON decodificato, inclusi array
numerici di byte. Un'esecuzione mirata è passata; questa prova riguarda soltanto
la fixture e i marker dichiarati, non ogni possibile segreto o serializzazione.
