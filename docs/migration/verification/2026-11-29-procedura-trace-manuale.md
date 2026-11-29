# Procedura manuale del Trace nativo — 2026-11-29

Procedura da eseguire su Linux con sessione grafica attiva. È una traccia di
lavoro: **non è stata eseguita** e non attesta copertura o parità. Per preparare
profilo sintetico, avvio GUI e controlli USB, seguire la
[procedura GUI/USB Linux](2026-11-29-procedura-gui-usb-linux.md); questa prova
non richiede né autorizza la copia su un supporto fisico.

## Prerequisiti e preparazione

- Checkout del repository, Rust 1.99.1, `jq` e dipendenze Cargo già disponibili;
  usare solo dati e configurazioni sintetici del corpus del repository.
- CWD: radice di `sanikey-ng`. Le directory temporanee vanno create sotto
  `~/Personalia/Progetti/.Temp` e non riutilizzate se contengono risultati
  precedenti.
- Il livello Trace può registrare dati sanitari, percorsi e testo privato.
  Non usare profili reali, credenziali, nomi reali o supporti contenenti dati
  personali. Non attivare la registrazione su una sessione con dati reali.

```bash
cd ~/Personalia/Progetti/Software/Rust/sanikey-ng
trace_work="$(mktemp -d ~/Personalia/Progetti/.Temp/sanikey-trace-manuale.XXXXXX)"
mkdir "$trace_work/cli-logs"
cargo run --offline -p sanikey-cli -- --help
```

L'help deve elencare `--log-level`, i livelli `events`, `diagnostic`, `trace`
e `--confirm-sensitive-logging`. La CLI richiede il consenso esplicito per
Diagnostic e Trace; i log del comando seguente restano nella directory
temporanea indicata.

## Verifica CLI

Eseguire un comando informativo innocuo con Trace abilitato:

```bash
cargo run --offline -p sanikey-cli -- --log-level trace --log-dir "$trace_work/cli-logs" --confirm-sensitive-logging info
```

Atteso: `info` mostra le informazioni del progetto e termina con esito positivo;
nella directory temporanea viene creato il log della sessione. Annotare soltanto
se il comando è riuscito e il file è stato creato. Non copiare, allegare o
pubblicare il log. Questo passaggio prova l'avvio del Trace CLI sul comando
`info`, non le altre operazioni o l'intera copertura.

## Verifica GUI nativa

Avviare la GUI nel desktop corrente:

```bash
cargo run --offline -p sanikey-desktop
```

1. Seguire la preparazione sintetica della procedura GUI/USB Linux e caricare
   il profilo locale. Non selezionare un volume USB e non avviare la copia.
2. Nel riquadro **Registrazione log per questa sessione**, selezionare
   **Diagnostica**. Verificare che compaia l'avviso sulla possibile
   presenza di dati privati e sulla copertura progressiva; selezionare la
   casella di consenso e premere **Attiva / applica livello**. La
   finestra deve restare utilizzabile; a sessione attiva compaiono **Disattiva** e
   il percorso del file della sessione. La cartella predefinita è sotto lo
   state directory XDG dell'utente (`sanikey/logs`); i file possono contenere
   testo privato. Non allegarli né riportarne il contenuto nella ricevuta.
3. Eseguire **Controlla preflight e anomalie** e, dalla revisione, solo se
   previsto dalla fixture, **Importa/aggiorna osservazioni**. Poi avviare la
   build sintetica. Osservare e annotare due messaggi sintetici distinti
   mostrati nella GUI; serviranno per il controllo dei log sotto. Il progresso
   può aggiornarsi o terminare con il riepilogo della
   build. La fixture determina i messaggi effettivi: non aspettarsi stringhe
   identiche su ogni profilo.
4. Disattivare con **Disattiva**, ripetere la prova scegliendo **Traccia
   completa** e annotare anche il percorso del secondo log. Disattivare al
   termine e chiudere la finestra.
   Il testo non classificabile segue le regole dei dati privati registrabili;
   un segreto identificato viene invece omesso. Un testo arbitrario non è
   necessariamente riconoscibile come segreto.

Con il solo profilo sintetico, verificare i cambiamenti registrati. Inserire
manualmente il percorso mostrato dalla GUI e, per ciascuno di due testi
sintetici osservati in momenti diversi, inserire il testo esatto:

```bash
read -r -p 'Percorso del log della GUI: ' trace_log
read -r -p 'Testo sintetico osservato: ' trace_text
jq -r --arg testo "$trace_text" 'select(.type == "displayed_text" and .text == $testo) | .text' "$trace_log"
```

Il comando deve riprodurre il testo scelto; ripeterlo per il secondo testo.
Ripetere il controllo per entrambi i log, diagnostica e traccia completa.
Una corrispondenza non trovata va annotata come fallimento da esaminare,
senza concludere che il testo fosse necessariamente assente sotto ogni altra
forma nel log. Non riportare il contenuto del log nella ricevuta.

Annotare solo passaggi completati, esiti visibili, cambiamenti di stato,
eventuali anomalie redatte e sistema/sessione grafica. Non salvare screenshot
non ripuliti, configurazioni, export, percorsi personali o file di log in Git;
non riportare contenuti privati nel rapporto. Se il log resta nella directory
utente o temporanea, lasciarlo fuori dalla raccolta condivisa.

## Limiti

La prova riguarda una sola esecuzione Linux con fixture sintetiche e non
dimostra la copertura del Trace, l'assenza di ogni fuga, la correttezza su dati
reali, né la qualifica Windows/macOS, screen reader o USB fisica. La redazione
riconosce indicatori specifici; testo segreto arbitrario non è identificabile
con certezza. Un esito manuale va riportato come tale, separato dai test
sintetici e dalle voci dell'inventario Trace.
