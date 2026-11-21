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

## Span dei proiettori frontend

Sul sorgente SHA-256
`2c4369afa00cd438e46e1dd1edfa7403c953b45afc192b21fed00961590f6d52`
e test SHA-256
`64329b907af2a92e1043659527e193c5002e7acad653a71fc41fb4e44993388a`,
`person_trace`, `frontend_result_trace`, `trace_operation_result` e
`trace_frontend_bytes` dispongono di span proprie. I test sintetici controllano
argomenti e risultati rappresentabili, errore, omissione del valore generico
non ispezionabile, byte non UTF-8, durata e relazioni fra le span. I 13 test
frontend eseguiti e il test di integrazione sono passati; Chromium rimane
ignorato. Le otto prove precedenti sono ricollegate ai nuovi hash e quattro
record individuali descrivono le nuove prove.

La revisione indipendente ha verificato che il lavoro principale si svolga
dentro le span. Con Trace attivo la preparazione degli argomenti e il corpo
ricalcolano alcune proiezioni; nel normale percorso senza tracing la
preparazione resta lazy. I tempi di sviluppo di questo lotto non sono stati
misurati separatamente e non vengono usati per stimare il lavoro residuo.

## Precisazione sull'inventario

Gli otto record preesistenti rivalidati riguardano invocazioni di macro, non
le funzioni adiacenti. La loro presenza non attribuisce automaticamente uno
stato alle funzioni proprietarie, che richiedono una revisione individuale.

## Revisione contestuale del frontend

La revisione successiva ha controllato le otto funzioni proprietarie e quattro
closure con le prove sintetiche pertinenti; gli assert confrontano i campi
della persona, i dieci percorsi generati, gli esiti e i `call_id` numerici.
Il file di test usato come evidenza ha SHA-256
`07ea910dc85b6a16757bf823e37ec978802bd6fe9d0210e84dba02ded73eafb6`.
Un primo tentativo di un nuovo assert era errato; corretto l'assert, i 13 test
frontend eseguiti sono passati e quello Chromium rimane ignorato.

Le dodici invocazioni `include_str!`/`include_bytes!` sono eccezioni motivate:
incorporano asset a compilazione e non hanno una span runtime autonoma. Il test
degli hash verifica gli asset incorporati; le operazioni runtime sono registrate
separatamente. Anche la definizione della macro di tracing è un'eccezione di
compilazione; le sue invocazioni e i proprietari hanno record propri. Le voci
del modulo risultano così riconciliate nei casi documentati, senza attestare
tutti i rami di errore di scrittura e copia né la prova browser ignorata.
