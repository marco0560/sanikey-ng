# Errori CLI di validate-usb — 2026-11-29

Il comando `validate-usb` scartava la causa dell'errore di validazione e il
Trace riportava soltanto l'esito generico. Ora la proiezione conserva codice e
messaggio classificato della causa, separati dalla proiezione dell'output
operatore. Restano invariati `stato=invalido`, stderr vuoto e status 1.

La prova sintetica usa tre manifest non validi e controlla cause distinte,
stdout effettivo e correlazione delle span in Trace; Eventi non contiene i
percorsi privati né i dettagli delle cause. `cargo test -p sanikey-cli --
--quiet` è passato con 57 test. La prova non usa una USB fisica e non copre
tutte le possibili cause di errore.
