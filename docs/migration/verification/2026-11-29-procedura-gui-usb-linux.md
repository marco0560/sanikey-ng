# Procedura operativa — GUI nativa Linux e USB fisica

Data preparazione: 2026-11-29. Questa procedura è per una sessione Linux con
desktop grafico attivo e un supporto USB fisico scelto e controllato
dall'operatore. Non è stata eseguita: serve a raccogliere prove native fuori
dalla sandbox. Le fixture e i risultati devono restare sintetici.

## Ambito e prerequisiti

- Sistema Linux con sessione grafica attiva (Wayland o X11), tastiera e
  puntatore. L'adattatore USB collegato alla GUI è Linux-only.
- Checkout aggiornato del repository, toolchain indicata in
  `rust-toolchain.toml` (Rust 1.99.1), dipendenze Cargo già disponibili in
  cache per la modalità offline e `findmnt` di util-linux.
- Un singolo supporto USB scelto dall'operatore, montato e dedicato alla prova.
  Prima di procedere controllare filesystem, UUID e punto di mount. Usare un
  supporto vuoto, oppure uno la cui cartella `SaniKey` può essere aggiornata e
  dalla quale si autorizza la rimozione dei file obsoleti. La copia preserva gli
  altri file alla radice del volume, ma può rimuovere contenuti dentro
  `SaniKey`.
- Nessun profilo, documento, nome o dato sanitario reale. La prova usa il
  corpus pubblico sintetico del repository.

Non formattare il dispositivo in questa procedura. Se non è possibile
identificare senza ambiguità il volume montato o verificarne i contenuti,
fermarsi senza premere il comando di copia.

## Preparazione del checkout e identificazione del volume

Eseguire nel terminale dell'utente, senza `sudo`:

```bash
cd ~/Personalia/Progetti/Software/Rust/sanikey-ng
mkdir ~/Personalia/Progetti/.Temp/sanikey-native-check
mkdir -p ~/Personalia/Progetti/.Temp/sanikey-native-check/build/patient-a
cp -a docs/migration/corpus/minimal ~/Personalia/Progetti/.Temp/sanikey-native-check/
```

Se la prima `mkdir` segnala che la directory esiste già, scegliere una nuova
directory di prova e sostituirla coerentemente in tutti i percorsi successivi;
non riutilizzare o cancellare risultati precedenti senza averli esaminati.

Collegare il supporto scelto e sostituire il percorso di esempio con il suo
punto di mount effettivo:

```bash
findmnt --json --output TARGET,FSTYPE,UUID --target "/media/$USER/NOME_VOLUME"
```

Verificare che l'output identifichi proprio il supporto scelto e annotare
`TARGET`, `FSTYPE` e `UUID` per il rapporto locale. La GUI ispeziona una
directory esistente del volume; nel dialogo successivo selezionare la radice
montata, non una sua sottocartella e non `SaniKey`.

La fixture di configurazione usa intenzionalmente un UUID sintetico che non
corrisponde al dispositivo. Creare una copia locale della fixture e cambiare
soltanto `global.usb.usb_uuid` con l'UUID letto sopra:

```bash
cp docs/migration/corpus/config/accounts.toml ~/Personalia/Progetti/.Temp/sanikey-native-check/accounts.toml
```

Aprire `~/Personalia/Progetti/.Temp/sanikey-native-check/accounts.toml`
con un editor di testo, sostituire `1A2B-3C4D` con l'UUID del volume scelto e
impostare `local_build = "build/patient-a"`, quindi salvare. I percorsi relativi
`minimal/...` puntano alla copia sintetica appena preparata. Non modificare il
file sotto `docs/migration/corpus`. Questa copia
locale resta sintetica e fuori da Git.

## Avvio e prova della GUI nativa

Dal checkout, nella stessa sessione grafica:

```bash
cargo run -p sanikey-desktop --offline
```

Cargo compila se necessario e apre la finestra `SaniKey`. La risoluzione del
comando e il target `sanikey-desktop` sono stati controllati con
`cargo metadata --offline --no-deps --format-version 1`; la compilazione e
l'avvio nativo restano da eseguire dall'operatore.

Eseguire e annotare questi controlli:

1. Verificare che la finestra si apra e che titolo, istruzioni, profilo e
   pulsanti siano leggibili. Ridimensionarla prima a una finestra stretta e poi
   a una più ampia; verificare che etichette e controlli non siano tagliati.
2. Premere `Ctrl+O`, annullare il selettore e verificare che la finestra resti
   utilizzabile. Ripetere e aprire la copia locale `accounts.toml`.
3. Verificare che il profilo sintetico mostri `Paziente sintetico A`, quindi
   controllare cartelle e selezione. Selezionare le directory usando i picker
   nativi:
   - Documenti: `~/Personalia/Progetti/.Temp/sanikey-native-check/minimal/patient-a/documents`;
   - Metadati: `~/Personalia/Progetti/.Temp/sanikey-native-check/minimal/patient-a/metadata`;
   - Destinazione build: `~/Personalia/Progetti/.Temp/sanikey-native-check/build/patient-a`.
4. Controllare il comportamento di `Tab` e `Maiusc+Tab`, cambiare il tema del
   desktop tra chiaro e scuro e riaprire la GUI per ciascun tema. Annotare
   focus invisibile, testo illeggibile, dialoghi bloccati o controlli fuori
   schermo. Non attivare la registrazione diagnostica: i log possono contenere
   percorsi e testo mostrato.
5. Premere **Importa/aggiorna osservazioni** e attendere l'esito positivo: la
   fixture contiene un manifest di importazione e la build richiede output
   aggiornati. L'importazione modifica solo la copia sintetica in `.Temp`.
   Premere **Controlla preflight e anomalie**. Verificare il riepilogo della
   persona sintetica e dei duplicati; ispezionare la sezione dei duplicati e
   proseguire col flusso previsto dalla schermata. Annotare ogni errore
   esattamente, senza includere dati privati.
6. Premere **Avvia build incrementale** e attendere l'esito terminale visibile
   nella GUI. Non confondere il completamento della build con la scrittura USB.
7. Premere **Prepara e valida immagine USB**. La schermata deve indicare che
   l'immagine è stata verificata. Annotare conteggio persone/file e messaggio
   finale.

Una build o immagine fallita interrompe la procedura fisica: non tentare di
copiare un'immagine non dichiarata verificata dalla GUI.

## Copia e controllo del supporto fisico

1. Premere **Scegli volume Linux…** e selezionare nel picker la radice del punto
   di mount annotato con `findmnt`. Attendere la lettura dei metadati.
2. Prima di continuare, confrontare sullo schermo mount, filesystem, UUID e
   spazio libero con il volume scelto. Il UUID mostrato deve corrispondere alla
   copia sintetica del profilo e lo spazio libero deve bastare. Se anche un
   solo dato non coincide, non selezionare la conferma e terminare la prova.
3. Leggere l'avviso sulla cartella `SaniKey`. Verificare ancora che il target
   sia quello dedicato e che il suo contenuto sia sacrificabile o salvato.
   Selezionare **Confermo che il volume mostrato è quello corretto e autorizzo
   l'aggiornamento della cartella SaniKey** solo dopo questo controllo.
4. Premere **Copia, verifica e mostra il risultato** una sola volta e attendere
   l'esito. Un errore, un annullamento o la scomparsa del volume non valgono
   come copia riuscita.
5. Per esito positivo, annotare il report mostrato: file copiati, riutilizzati,
   rimossi, byte scritti e conferma di target validato. Espellere il volume con
   la funzione sicura del desktop, scollegarlo e ricollegarlo; verificare che
   la cartella `SaniKey` sia leggibile e che il frontend sintetico si apra dal
   supporto, se il gestore file consente di aprire `SaniKey/index.html`.
   Annotare separatamente se questo controllo post-rimontaggio è stato fatto.

Il controllo finale del programma sul volume e il controllo manuale dopo
espulsione/rimontaggio sono due evidenze distinte. Non eseguire prove di
rimozione durante la copia. Per una prova d'interruzione usare un'altra sessione
e un target sacrificabile, registrando che si tratta di un esito fallito; non
riutilizzare qui il volume prima di averne verificato lo stato.

## Raccolta dell'esito

Compilare il rapporto fuori da Git o riportare i soli campi non privati al
manutentore. Non allegare il profilo locale, file esportati, log, dati del
volume non necessari o screenshot non ripuliti. Se si prepara una ricevuta
pubblicabile in `docs/migration/verification/`, usare solo risultati sintetici
e riferimenti al supporto pseudonimizzati.

```text
Data e ora (fuso):
Sistema / distribuzione / sessione grafica:
Commit del checkout (`git rev-parse --short HEAD`):
Comando di avvio ed exit al termine:
Finestra nativa aperta: sì/no; tema e dimensione provati:
Tastiera/focus e picker nativi: esito e anomalie:
Profilo sintetico caricato e preflight: esito:
Build: esito e riepilogo mostrato:
Immagine USB: esito e riepilogo mostrato:
Supporto scelto: identificatore pseudonimo; filesystem; UUID corrispondente: sì/no
Conferma mostrata prima della copia: sì/no
Copia: esito; copiati / riutilizzati / rimossi / byte:
Volume espulso e rimontato: sì/no; cartella e frontend leggibili: sì/no/non provato
Messaggi d'errore esatti (redatti):
Screenshot sintetici redatti, se presenti:
Limiti o passaggi non eseguiti:
```

## Interpretazione e limiti

Un esito positivo documenta questa combinazione di host Linux, sessione
grafica, fixture, filesystem e dispositivo. Non dimostra la parità complessiva,
la compatibilità Windows/macOS, screen reader, altri formati/filesystem,
resistenza a interruzioni, prestazioni o correttezza su dati reali. La scheda
P10.05 richiede inoltre esiti distinguibili per copia, validazione e distacco;
non dichiarare completata la qualifica fisica sulla sola base dei test
sintetici o del messaggio di build.
