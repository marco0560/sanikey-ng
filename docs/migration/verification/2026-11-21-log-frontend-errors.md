# Campione di verifica log: errore di build frontend

Data: 2026-11-21. Il secondo campione riguarda il frontend condiviso, eseguito
su Linux, e non qualifica altre piattaforme. Sorgente `frontend.rs` SHA-256
`e9c2ad8a620ffe21d7a0f2b4d26779f427d2075032274784f44bf2f6299c9014`;
test `frontend/tests.rs` SHA-256
`d1adb999da57d2315f6f6d819b8ef0d581736533467bdd22329b68be6585bcab`.

Una fixture sintetica usa un file ordinario come ostacolo alla creazione della
directory di build. Prima della correzione, la propagazione dell'errore con
`?` usciva dal corpo della macro prima di completare la span della build.
La macro ora raccoglie il risultato prima di concludere la span; la proiezione
del frontend registra stato, codice e messaggio dell'errore. Il test controlla
anche le span annidate e il risultato di errore restituito all'applicazione.

Il test mirato è passato; `cargo test -p sanikey-core frontend::tests` ha
riportato 9 test passati e un test Chromium ignorato, e il test di integrazione
`trace_frontend_build` è passato. Una revisione indipendente ha controllato gli
usi correnti della macro. Otto record preesistenti del frontend sono stati
ricollegati agli hash aggiornati dopo la riesecuzione delle prove.

Il primo `cargo xtask check` si è fermato su Clippy: la chiamata immediata
alla closure era segnalata da `redundant_closure_call`. La macro è stata
adattata usando una closure nominata; Clippy mirato e i test frontend sono
stati rieseguiti con successo, senza disabilitare il controllo.

Diagnosi, correzione e controlli mirati hanno richiesto 226 secondi trascorsi,
senza separazione completa delle fasi. La verifica non comprende Chromium,
altre piattaforme o tutti i rami di errore dei singoli chiamanti della macro.
Il campione è parziale e non basta a ricalcolare la stima complessiva.
