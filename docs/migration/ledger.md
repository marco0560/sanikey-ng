# Registro di avanzamento

## Parallelismo build e riuso staging — 2 gennaio

Il generatore calcola al primo utilizzo un budget pari all'80% dei processori
logici disponibili al processo, arrotondato per difetto e con minimo uno. Il
budget limita l'inventario parallelo, l'OCR PDF e lo staging concorrente dei
contenitori supportati; non riserva una CPU e gli strumenti esterni possono
usare thread propri. I PDF consecutivi e le pagine di un singolo PDF sono
elaborati in ordine deterministico, mantenendo contesto Trace e progresso.
ZIP e TAR.XZ riutilizzano lo staging se impronta della sorgente, contenuti e
versione dell'estrattore coincidono; altri formati restano a estrazione fresca.
La cache rileva corruzioni accidentali ma non autentica modifiche coordinate
ai dati e ai metadati locali. Le modifiche mantengono la versione 0.9.1.

La prova sintetica limitata su otto pagine ha confrontato OCR sequenziale e
quattro processi concorrenti: 24,66–32,36 s contro 9,05–9,10 s, con testo
identico. Non è una misura end-to-end o una qualifica clinica. Un esperimento
separato di riuso Tesseract con TIFF multipagina ha prodotto tempi sovrapposti
e non dimostra un guadagno affidabile; tale quinta proposta resta aperta e non
è attiva nel prodotto. Rimangono da misurare il tempo completo su dati
rappresentativi e l'effetto sulle piattaforme diverse da Linux.

Verifiche Linux: `cargo xtask check` superato con formattazione, Clippy,
build, smoke CLI, rustdoc e test workspace; 690 test core superati e 3
ignorati, 333 test desktop superati. Non è stato eseguito un benchmark
end-to-end né installata la nuova versione.

## Sincronizzazione USB nella directory dedicata — 31 dicembre

Su indicazione del manutentore l'export passa dalla radice del volume alla
directory dedicata `SaniKey`: l'accesso offline è `SaniKey/index.html` e il
contenuto obsoleto della directory può essere rimosso. I file esterni alla
directory, incluse eventuali copie precedenti nella radice, non vengono rimossi.
Questa decisione modifica il contratto funzionale G2 e la versione passa a
0.9.0. La modalità `rsync-preferred` usa un singolo processo per l'intero
albero, senza staging di una seconda immagine; il manifest è pubblicato dopo la
verifica e la GUI mostra l'avanzamento delle fasi. La ricerca di dispositivi
formattabili resta limitata ai dischi collegati via USB nella vista corrente.
La qualifica su USB fisica e il confronto dei tempi reali restano da eseguire;
nessun dispositivo fisico è stato scritto durante l'implementazione. Verifiche:
`cargo xtask check` superato; le fixture sintetiche esercitano rsync reale con
una sola invocazione, manifest finale, fallback, annullamento e ripresa, oltre
alla protezione della radice e ai mount annidati. I test desktop verificano
progresso e guide; la prova visiva e la copia su supporto fisico restano aperte.

## Ricerca USB nella vista della sessione — 30 dicembre

Su richiesta del manutentore la ricerca dei dischi formattabili considera solo
dischi interi collegati effettivamente al bus USB, inclusi dischi esterni USB
segnalati come non rimovibili dal kernel. La verifica di root, boot, EFI e dei
mount usa la vista della sessione corrente; un mount visibile solo in un altro
namespace può non essere rilevato. I controlli dell'identità sono ripetuti e
le operazioni sono affidate a UDisks2. Un autofs protetto è escluso dal
confronto dei backing solo se coperto da un mount figlio a blocchi sullo stesso
punto. La configurazione futura dell'automount non viene verificata.
Una ricerca in sola lettura su sysfs ha rilevato due dischi USB senza l'errore
di Avahi; la sandbox non espone i nodi `/dev`, quindi non costituisce una prova
della GUI o della formattazione. Nessun dispositivo è stato scritto. I test
mirati e il gate `cargo xtask check` sono superati.

## Correzione della compilazione release Windows e macOS — 30 dicembre

Il run GitHub Actions `52777792563` del tag `v0.8.5` ha compilato Linux,
ma i job Windows e macOS si sono fermati in `cargo build --locked --release`
con `E0282`: il tipo di errore dei risultati negli adattatori volume nativi
non era inferibile. I due risultati dichiarano ora esplicitamente
`OperationError`; la versione del workspace passa a 0.8.6, con lockfile e
riferimenti aggiornati. La release non è stata pubblicata: installer Windows
e DMG macOS non sono stati raggiunti e restano da verificare sui runner nativi.
Il gate Linux `cargo xtask check` è superato; non compila i rami nativi
Windows e macOS e non prova i pacchetti di release.

## Ricerca USB formattabili su Linux — 30 dicembre

La ricerca legge direttamente i `mountinfo` dei processi visibili, evitando
di richiedere l'accesso a `/proc/<pid>/ns/mnt` quando il mountinfo è leggibile.
Un mountinfo non verificabile blocca la ricerca e la formattazione. Il parser
identifica inoltre i mount protetti dal punto di mount effettivo, anche per
`/boot` ed EFI. Le prove sintetiche non sostituiscono la verifica sul sistema
che ha segnalato l'errore né la prova con dispositivi USB fisici.
Verifica: `cargo xtask check` superato, inclusi i test della ricerca e dei
controlli di sicurezza con fixture sintetiche.
La versione del workspace passa a 0.8.5 per la correzione compatibile.

## Pacchetti desktop Windows e macOS — 30 dicembre

Il workflow di release predispone un installer Windows per utente con voce nel
menu Start e collegamento desktop facoltativo, e un DMG macOS Apple Silicon
con bundle `.app`, icona e collegamento ad Applicazioni. Restano disponibili
gli archivi portabili. La guida di distribuzione documenta installazione,
aggiornamento, rimozione e Dock, oltre ai limiti di firma e notarizzazione.
Il workflow include verifiche native della struttura del DMG e
dell'installazione e disinstallazione silenziosa su Windows. La compilazione
e le prove interattive dei pacchetti sui due sistemi restano da eseguire;
non è stata pubblicata una release.

Verifiche Linux: `cargo xtask check`, sintassi Bash dello script macOS,
lettura della plist e parsing YAML del workflow superati. Non costituiscono
una prova di compilazione degli installer sui sistemi di destinazione.

## Correzioni alla GUI e alla guida — 29 dicembre

Il selettore Configurazione mostra prima il nome del file e una descrizione
unica; le persone selezionate rendono disponibili i rispettivi metadati,
compreso `therapies.toml`. La guida spiega come trovarlo e crearlo. L'editor
apre il file già scelto senza proporre un secondo selettore. Tutte le finestre
usano lo stesso identificativo dell'applicazione e la stessa icona.

La barra di avanzamento scompare a operazione conclusa. I pulsanti AIFA restano
visibili e sono grigi e disabilitati quando non utilizzabili. La guida numera
gerarchicamente le sezioni, usa un grassetto dedicato e dimensioni distinte,
interpreta anche i titoli Markdown più annidati e registra i titoli visualizzati.
La versione del workspace passa a 0.8.4. I controlli sintetici non sostituiscono
la verifica visiva delle finestre native dopo l'installazione.

Verifica: `cargo xtask check` superato; 331 test desktop, 674 core con 3
ignorati dal gate, 64 CLI e 19 del renderer. I test coprono anche numerazione
e stile dei titoli nelle lingue disponibili e gli stati dei controlli AIFA.

## Correzione della chiusura senza salvataggio — 29 dicembre

La conferma «Esci senza salvare» invia ora la richiesta di chiusura alla
finestra principale anche quando il dialogo è una finestra nativa separata.
Se un'operazione è attiva, la scelta resta autorizzata mentre il worker viene
annullato e la chiusura prosegue al termine. La protezione delle bozze di
Configurazione rimane attiva. La versione del workspace passa a 0.8.3.

I test riproducono il clic, la richiesta proveniente da una finestra secondaria
e il completamento della chiusura dopo l'annullamento del worker. La verifica
visiva nella finestra nativa resta da eseguire dopo l'installazione.
Il gate completo `cargo xtask check` è superato.

## Correzione del colore del testo cinese — 29 dicembre

Il font cinese di fallback rilevato sul sistema contiene bitmap EBDT
monocromatiche. Il renderer le classificava come glifi a colori e inviava
vertici bianchi, ignorando il colore del testo. Il fork distingue le bitmap
monocromatiche dai glifi COLR e PNG a colori e usa il contorno colorabile del
font quando necessario. La versione del workspace passa a 0.8.2.

La regressione usa due font sintetici: uno con bitmap EBDT monocromatica e uno
con bitmap PNG a colori. Verifica i vertici effettivi per due colori scelti,
anche nella GUI, e la conservazione dei pixel colorati dell'emoji. Una prova
separata con il font di fallback installato ha confermato il colore richiesto
a sei dimensioni. Le prove visive native sui diversi sistemi restano distinte
dai controlli automatici.

Verifiche: `cargo xtask check` superato (674 test core, 3 ignorati dal gate;
322 desktop; 19 test del renderer; 64 CLI), insieme ai controlli dei tre
prototipi GUI. Il test esegue due cambi di colore anche sul testo della GUI e
verifica i vertici tessellati e la conservazione del glifo a colori.

## Prova GUI successiva — correzioni in corso

La revisione delle due tracce private ha individuato un'attesa di circa 24–26
secondi tra la richiesta di build e l'avvio del worker. Le impronte degli input
sono ora calcolate nel worker; l'esito delle build nelle tracce non è attestato.
Le collisioni degli identificatori di navigazione e guida causavano ripetizioni
nei log diagnostici e sono state corrette. Le tracce private non sono incluse
nel repository. Una rilettura aggregata ha analizzato rispettivamente 533874
e 856684 record JSON, senza record JSON malformati; nella prima traccia sono
presenti tre eventi con categoria di errore `other`, nessuno nella seconda.

Due preflight falliti riportavano un errore di configurazione nello stato ma
la categoria generica `other` nell'evento: ora la categoria deriva dal codice
dell'errore, senza registrare i dettagli privati. Una conferma AIFA fallita è
stata ripetuta con successo; le tracce non distinguono la causa transitoria
fra verifica remota e scrittura locale, quindi non ne attestano l'origine.
Il worker di build distingue ora il fallimento del calcolo delle impronte da
percorsi mancanti e controlla l'annullamento fra le persone; il dettaglio
dell'errore resta visibile all'operatore ma è omesso dalla proiezione Trace.
Una revisione successiva ha corretto la dimensione del testo nei capitoli della
guida con Markdown: il testo segue la dimensione dell'interfaccia, il codice
quella dell'editor e i marcatori non sono visualizzati neppure nei capitoli
iniziali. Il selettore Configurazione distingue i file individuali da quelli
effettivamente condivisi e usa un contesto pertinente per aprire il file
scelto anche quando si seleziona «Tutti». La selezione cambia in modo coerente
se l'operatore sceglie un altro documento nell'editor, senza ritornare al file
precedente al frame successivo.

La GUI introduce navigazione, preferenze, guida e selezione dei file aggiornate;
il branding visibile usa SaniKey-ng e l'application ID Linux è distinto dalla
precedente installazione. La versione proposta del workspace è 0.8.1. Le prove sintetiche non sostituiscono le verifiche
visive sui sistemi e sui supporti reali.

Il catalogo arabo e la guida tradotta sono presenti. Il fork locale approvato
di egui/epaint è collegato al workspace e implementa il testo bidirezionale,
compresi cursori, selezione, IME e AccessKit. Le 18 prove sintetiche integrate
coprono anche righe arabe, troncamento e regressioni LTR; non qualificano IME
e screen reader nativi. Provenienza e manutenzione sono documentate in
[vendor](../../vendor/README.md); la [proposta](../process/proposta-supporto-bidi-egui.md)
conserva diagnosi e criteri iniziali. L'aspetto nativo sui tre sistemi e il caso
del testo cinese non sono stati verificati con una prova visiva nativa.
Una prova del gate ha individuato un ciclo senza progresso nel ritorno a capo
di una riga araba rientrata: la versione precedente non terminava entro 15
secondi nella riproduzione isolata. La correzione verifica che ogni nuova riga
riduca l'input; la riproduzione ora termina e il test della guida araba passa.
Il [catalogo visuale](../process/catalogo-visivo.md) raccoglie stili e token
comuni; widget standard ereditano lo stile egui e i ruoli semantici espliciti
sono applicati dove necessari. La geometria distingue i contenitori Windows;
non è dimostrata l'equivalenza con i controlli nativi dei sistemi operativi.
Il tema segue ora la preferenza di sistema di egui, conservando la tavolozza
configurata in entrambi i temi; questo non dimostra l'aspetto nativo richiesto.
I messaggi strutturati dei principali sottosistemi sono stati estesi alle
lingue dell'interfaccia, mantenendo identificatori, segnaposto e dettagli
esterni; i test mirati verificano varianti e proiezioni Trace. Le cause fornite
da sistema operativo o servizi esterni conservano la lingua originale.
Le differenze deliberate negli asset del frontend e la prova browser sintetica
sono descritte nella [ricevuta di branding](verification/2026-12-28-branding-frontend.md).
Su Linux Fontconfig consente di interrogare i font per lingua; l'app usa il
fallback di sistema di eframe, ma non filtra ancora il selettore in base alla
copertura completa dei glifi. È possibile verificare le tabelle Unicode dei
font, anche per le singole facce delle raccolte, ma i glifi presenti non
garantiscono da soli shaping corretto né copertura dei testi dinamici; un
filtro su campioni ridurrebbe impropriamente la scelta. La copertura dei font
resta distinta dal riordino bidirezionale.

Verifiche automatiche: `cargo xtask check` superato il 29 dicembre
(674 test core passati, 3 ignorati; 321 test desktop; 18 test bidi; 64 test
CLI, oltre agli altri controlli del workspace e documentali).
`scripts/check_gui_prototypes.sh` è stato superato. La prova browser sintetica è passata fuori sandbox; non qualifica
la GUI nativa o le chiavette fisiche.

## Prove GUI del 20 dicembre — correzioni

La navigazione approvata separa Configurazione, Elaborazione (osservazioni,
preflight obbligatorio, AIFA e build), Chiavetta e Aiuto. La seduta può essere
salvata e ripresa con verifica degli input e degli artefatti; su Windows la
funzione è disabilitata finché le ACL private non saranno verificate. Durante
la build gli input devono rimanere invariati: il confronto prima/dopo non rileva
modifiche temporanee ripristinate prima del controllo. Il manutentore ha
approvato l'accesso cooperativo agli input.

La copia USB sostituisce gli artefatti gestiti alla radice e preserva gli altri
file. Il manutentore ha approvato l'accesso cooperativo al volume durante la
copia: la sostituzione atomica non protegge da sostituzioni concorrenti non
cooperative. La formattazione esplicita prepara una sola partizione GPT exFAT;
non sono state eseguite scritture o formattazioni sul dispositivo reale.
L'ispezione precedente in sola lettura ha trovato un vecchio export alla radice
e uno recente nella sottocartella: il documento segnalato si trovava nel
secondo e la terapia differiva tra i due. La traccia privata non è inclusa nel
repository.

Le osservazioni conservano ora e fascia solo se esplicite. Per i pesi contestati
la sorgente usava `date_policy = "period_start"`: quattro valori diversi hanno
ricevuto una data convenzionale approssimata, ora segnalata nel frontend. Sono
state aggiornate guida, traduzioni e registrazione, e predisposto il workflow
per gli eseguibili; non è stata pubblicata alcuna release. Il requisito per
l'arabo è stato eliminato dal manutentore.

La verifica indipendente ha censito i messaggi applicativi statici, distinguendo
le cause esterne dinamiche non enumerabili; la guida integra il riferimento
italiano anche come fallback nelle altre lingue. I test confrontano gli ID
letterali censiti, senza dimostrare formalmente tutte le stringhe dinamiche.
Il gate `cargo xtask check` è passato dopo l'integrazione; sono passati anche
la prova sintetica Chromium delle pagine offline e dei grafici, i test mirati
USB, snapshot e writer. Un precedente test Chromium in sandbox non riusciva a
creare il profilo temporaneo; la riesecuzione fuori sandbox è passata. I gate
intermedi avevano segnalato cataloghi incompleti, test GUI e rustdoc; le cause
sono state corrette e i controlli ripetuti. Le prove sintetiche non qualificano
la GUI nativa, le piattaforme non provate o il supporto fisico.

## Correzioni dopo prova desktop — 2026-12-18

La versione del workspace è 0.7.2. La revisione riguarda configurazione,
osservazioni, AIFA, progresso della build e finestre di aiuto. Le proposte
per accelerare la traccia e distribuire pacchetti tramite GitHub sono in
[`deployment.md`](../deployment.md). Le verifiche visive native sono affidate
al manutentore e non sono dimostrate dai test automatici.
`cargo xtask check` è superato: 621 test core passati e 3 ignorati,
223 test desktop passati, oltre agli altri test, Clippy, doctest, build e
controlli documentali. La risposta del primo selettore colore richiede una
verifica visiva: gli ID sono stati separati, ma il difetto iniziale non è
stato riprodotto automaticamente.

## Correzioni importazione e segnalazione errori — 2026-12-14

La conversione delle celle temporali Excel conserva anche ore e durate. Per
conflitti tra punti curati e importati, l'operatore può rilevare i conflitti
nella scheda Osservazioni ed escludere esplicitamente un punto dalla build per
la sessione corrente. Le scelte sono legate alla persona e allo stato dei
punti; i file originali rimangono invariati e l'omissione è indicata nel
report. Altri punti derivati, documenti e report di estrazione possono ancora
contenere la stessa misura.

Gli errori sono evidenziati con uno stile condiviso e il loro riepilogo resta
visibile durante lo scorrimento. Per AIFA il messaggio è riportato anche
presso il farmaco; le ricerche parziali conservano i risultati disponibili e
mostrano gli errori ricevuti. Le prove automatiche usano dati sintetici e non
qualificano il servizio AIFA reale.

## Correzioni dopo prova desktop — 2026-12-12

La sessione ha evidenziato che un conflitto nelle osservazioni impediva il
caricamento dei farmaci per la revisione AIFA. Il caricamento AIFA è ora
circoscritto ai metadati dei farmaci; una prova sintetica verifica anche la
selezione di un candidato nella GUI. Non è una prova del servizio reale.

La versione allora corrente era 0.7.1. Le modifiche comprendono contrasto e disposizione dell'interfaccia,
preferenze personali, finestra indipendente della guida e localizzazione
italiana/francese. I messaggi applicativi usano template e parametri
separati; gli eventuali dettagli tecnici prodotti dal sistema o da librerie
esterne conservano il testo originale. Le prove GUI usano dati sintetici e
non qualificano la resa nativa o il servizio AIFA reale.

`cargo xtask check` è superato: 612 test core passati e 3 ignorati, 201 test
desktop passati, oltre agli altri controlli del workspace, Clippy, doctest e
documentazione. La qualifica del servizio AIFA reale e delle piattaforme non
provate resta separata dalla correzione; la matrice di parità non cambia.

L'audit Codira, ripetuto dopo le correzioni rustdoc, non segnala rilievi
sui 322 file indicizzati. La copertura dell'intero repository non è attestata:
12 file CSS, JavaScript, SVG, template e dizionario non hanno un analizzatore
disponibile. Il riepilogo delle incompatibilità AIFA è tradotto anche in
francese, mantenendo invariati gli eventuali valori non riconosciuti.
Una revisione successiva ha corretto la posizione dei controlli di
registrazione descritta nella guida italiana e francese, la misura della
barra di navigazione sui testi tradotti e la localizzazione degli errori
dei report dei parametri.
Un'ulteriore verifica ha corretto il contrasto degli avvisi sugli sfondi
personalizzati, l'anteprima immediata dei colori di titoli e stato e la
traduzione degli errori applicativi delle preferenze. I dettagli esterni
degli errori restano opachi e vengono presentati come ricevuti.
Una prova grafica isolata su Weston/X11 con impostazioni sintetiche ha aperto
la schermata Profilo e prodotto una cattura della sola finestra del
compositore. Un evento X11 sintetico ha causato un'asserzione di Weston;
un successivo tentativo con XTest ha aperto e catturato la scheda Aiuto.
L'apertura del dialogo Configurazione non è verificata: il puntatore non ha
raggiunto il bersaglio e il controllo della prova ha annullato il clic.
Una successiva correzione conserva la traduzione degli errori di salvataggio
delle bozze e adatta il colore dei messaggi dell'editor allo sfondo.
I nomi dei campi usano uno stile distinto dal testo esplicativo e i termini
del glossario una vera faccia grassetta incorporata; la licenza del carattere
è consultabile nella finestra Informazioni. Le ulteriori verifiche visive sono
lasciate all'utente, come richiesto.
Anche gli errori di apertura dell'editor e di ispezione delle bozze salvate
seguono la lingua scelta; gli avvisi del pannello usano un colore leggibile
sullo sfondo configurato.
Il conteggio delle persone dopo il caricamento del profilo usa un messaggio
interamente localizzato e segue i cambi di lingua successivi.

## Correzioni dopo prova desktop — 2026-12-11

Il generatore usa esclusivamente il formato corrente delle importazioni delle
osservazioni; non rileva o seleziona gli stati di un diverso generatore. I
file conformi al formato di metadati documentato restano leggibili senza
attribuirne la provenienza. Non è stata eseguita alcuna modifica dei dati
privati. La strategia USB portabile usa il valore `portable`; i profili con
valori non supportati richiedono un aggiornamento esplicito dell'utente.

La versione è 0.6.0. Help apre un manuale integrato con indice navigabile e
permette di salvare preferenze GUI personali. L'editor esterno opera su una
bozza in directory temporanea privata; l'importazione della bozza è esplicita
e non applica il file attivo. L'aspetto distingue stati e tipi di testo e la
larghezza della navigazione segue la dimensione del carattere.

`cargo xtask check` è superato: 569 test core passati, 3 ignorati e 157 test
desktop passati, oltre agli altri controlli del gate. Le verifiche DICOM
indipendenti in `scripts/dev/` sono passate con fixture sintetiche e lettore
esterno 3.0.2. `scripts/check_gui_prototypes.sh` è superato per tutti e tre i
prototipi. La prova visiva nativa e il supporto USB fisico restano da
eseguire; i test automatici non li qualificano. Prossimo passo: verifica
operatore della GUI e delle proprie configurazioni.

## Correzioni dopo prova GUI — 2026-12-10

Le richieste della prova desktop riguardano guida e registrazione, versione,
accessibilità e responsività, preflight e duplicati, configurazione, diagnosi
di osservazioni/AIFA, build e icona. Le scelte di esclusione dei duplicati
sono limitate alla sessione e non modificano i file sorgente; il confronto
degli output osservazioni divergenti richiede invece una riconciliazione
manuale, senza sovrascritture automatiche.

Il preflight usa un peso convenzionale di un'unità per file e quattro per
archivio; il totale cresce con il censimento e non predice la durata. Le
prove automatiche usano fixture sintetiche. Restano da qualificare la GUI
nativa, l'icona su Plasma e il flusso USB con un dispositivo fisico.

Verifica integrata: `cargo xtask check` superato il 2026-12-10, inclusi
Clippy, test del workspace (core 580 passati e 3 ignorati; desktop 137
passati), doctest, smoke CLI 0.5.0 e controlli documentali e di pubblicabilità.
`desktop-file-validate packaging/linux/org.sanikey.SaniKey.desktop` superato.
La procedura per installare la voce Wayland è in `docs/deployment.md`; non è
stata eseguita sul sistema. Prossimo passo: prova operatore della GUI e USB.
Il riepilogo è un file temporaneo privato letto dalla GUI e rimosso alla
chiusura; i controlli preventivi dei permessi sono indicativi e non verificano
ACL o effettiva scrivibilità. A riposo, controlli su filesystem remoti lenti
possono ancora ritardare la finestra.
Il primo tentativo di commit si è fermato sul lockfile del prototipo
`gui-protocol`, rimasto alla versione 0.1.0; i tre lockfile dei prototipi sono
stati riallineati alla versione dei crate condivisi prima del nuovo commit.

## Piano approvato: interfaccia a schede, editor e Trace — 2026-12-07

Il manutentore ha approvato il seguente piano in quattro commit di attuazione;
il commit che registra il piano è separato e non conta tra i quattro. Questo
registro è il punto di ripresa: eseguire le fasi in ordine, aggiornare qui
risultati, verifiche, blocchi e prossimo passo e committare ogni fase prima
di iniziare la successiva. Le quattro fasi e i relativi limiti di verifica
sono descritti qui sotto.

Il riferimento visivo scelto è il concetto C: navigazione verticale a schede,
pannelli contestuali e stato leggibile. Tutte le schede restano accessibili;
le singole azioni non disponibili spiegano i prerequisiti mancanti. L'ambito
è il generatore desktop, non l'interfaccia di consultazione USB. La GUI e la
documentazione operativa restano in italiano.

L'editor comprende tutti i file di configurazione e metadati paziente usati
da SaniKey, inclusi alias e `problems.toml`, individuati da un inventario del
codice e delle regole effettive. Ogni tipo supporta modulo guidato e testo
avanzato, validazione durante la modifica e salvataggio di bozze anche non
valide; una bozza non valida non può essere applicata al file attivo. Mostrare
chiaramente il paziente e preservare dati non modificati, permessi e modifiche
esterne. Non inserire dati privati negli esempi, nei test o nel repository.

La strumentazione Trace comprende tutte le funzioni SaniKey, comprese quelle
nuove e quelle precedenti ancora scoperte, nel rispetto delle eccezioni già
approvate per funzioni `const` e interni di logging e redazione: registrarle
esplicitamente e non presentarle come strumentate. I confini nativi e le loro
limitazioni restano espliciti. L'inventario rileva lacune strutturali, ma non
dimostra l'emissione o la correttezza della Trace: servono anche prove runtime
mirate. La Trace deve essere attivabile sia da parametri alla riga di comando
all'avvio desktop sia dalla GUI, riutilizzando le convenzioni e il consenso
esistente per la registrazione sensibile.

1. **Fondazione editor e baseline Trace.** Inventariare file, formati,
   scoperta e validazione; introdurre identità paziente/file, bozze separate,
   validazione sintattica, applicazione sicura e rilevamento delle modifiche
   esterne. Inventariare le lacune Trace e strumentare il nuovo codice.
   Commit previsto: `feat: add safe configuration editing foundation`.
2. **Schede desktop e controlli Trace.** Applicare il concetto C, trasferire
   i flussi esistenti senza regressioni e spiegare le azioni disabilitate;
   rendere attivabile Trace da GUI e parametri desktop. Strumentare le funzioni
   nuove e modificate. Commit previsto: `feat: organize desktop workflows into tabs`.
3. **Configurazione, alias e copertura Trace.** Fornire selettore, moduli e
   editor testuale per tutti i file di configurazione applicativa, alias e
   regole condivise o per paziente; preservare il contenuto non modificato.
   Strumentare l'editor e ridurre le lacune esistenti.
   Commit previsto: `feat: edit application configuration in desktop`.
4. **Metadati paziente e completamento Trace.** Coprire tutti i tipi di
   metadati paziente con entrambi gli editor, validare le relazioni richieste
   ed evitare applicazioni al paziente errato. Completare le lacune Trace non
   escluse, verificare entrambe le attivazioni, documentare e validare.
   Commit previsto: `feat: edit patient metadata in desktop`.

Ogni fase richiede test pertinenti con fixture sintetiche, verifica della
Trace e protezione dei dati sensibili. Alla chiusura eseguire `cargo xtask
check` e riportare separatamente verifiche automatiche, GUI nativa e USB fisica.
Se l'inventario rivela decisioni materiali non risolte su formati o relazioni,
presentarle al manutentore prima di ampliare l'ambito. Restano da eseguire le
verifiche native GUI, USB, Windows e macOS indicate qui sotto.

### Fase 1 — fondazione e ricognizione — 2026-12-07

L'[inventario degli ingressi](verification/2026-12-07-inventario-editor.md)
documenta i loader Rust, i percorsi dipendenti dal profilo e dalla persona e
le validazioni tra file. Gli output importati sono distinti dai dati curati;
la ricognizione non dimostra ancora il supporto nell'editor.

Il 2026-12-07 `python3 -B scripts/report_trace_gaps.py` ha aggiornato lo
snapshot in fondo al registro: 45 funzioni senza Trace riconosciuto e 45 senza
revisione attiva tra quelle considerate. Il comando modifica questo registro;
`cargo xtask log-inventory` è la ricognizione di sola lettura dei sorgenti e
del registro, con output JSON. Il report esclude interamente i file di logging
e le funzioni di redazione/classificazione per criterio euristico: tale
esclusione è più ampia delle eccezioni individuali approvate e non dimostra
che le altre funzioni di quei file siano strumentate. Le 15 eccezioni
individuali e i criteri di riesame sono documentati in
`docs/process/verification/2026-11-29-logger-bootstrap-current-ids.md`.
Le cifre sono soltanto segnali statici, non prove di Trace runtime.

Il core ora offre sessioni editor associate a file e identità paziente,
controllo TOML con posizione dell'errore, bozze salvabili anche se non valide,
ripristino di bozze obsolete con rilevamento del conflitto e applicazione
subordinata a un validatore semantico fornito dal chiamante. I file assenti
sono creati senza sovrascrivere un target comparso nel frattempo; su Unix la
bozza e i temporanei sono privati e i permessi ordinari del file esistente
sono conservati. La bozza salvata rimane finché non viene scartata
esplicitamente, anche dopo l'applicazione. I lock sono cooperativi: un writer
che non li rispetta può ancora modificare il file fra controllo e rename.
ACL, reparse point e sostituzione Windows non sono qualificati. La validazione
semantica nel contesto effettivo, la gestione guidata dei conflitti, i moduli e
l'interfaccia utente rimangono compiti delle fasi successive.

Le nuove funzioni hanno span Trace e l'inventario registra i nuovi identificatori.
I test sintetici verificano alcune span e la mancata esposizione di testi e
percorsi nella proiezione corrente, che classifica conservativamente come
segreti anche dati ordinari dell'editor: non è ancora evidenza di copertura
completa dei valori rappresentabili richiesta dal piano Trace. Riesaminare
classificazione e redazione nelle fasi 3–4 senza esporre segreti. La GUI e i
parametri desktop per la Trace restano nella fase 2.

Verifiche: nove test sintetici editor nel gate; `cargo xtask check` superato
sul codice finale, inclusi Clippy, test del workspace, build e controlli
documentali. Le prove native GUI/USB e Windows/macOS non sono state eseguite.
Il commit di fase è quello che contiene questa voce.

### Fase 2 — schede desktop e controlli Trace — 2026-12-07

La finestra usa navigazione verticale Profilo, Persone, Configurazione,
Osservazioni, AIFA, Build e USB, con barra verde petrolio e area chiara. Le
schede sono raggiungibili anche senza profilo; le azioni mostrano i prerequisiti
mancanti. Il ciclo degli eventi dei worker, stato, avanzamento, chiusura e
controlli di registrazione restano disponibili durante la navigazione.
L'editor della scheda Configurazione non è ancora collegato: rientra nelle fasi
3–4. La preparazione USB attende tutte le build selezionate e un'importazione
di profilo non valida elimina anche i risultati USB precedenti dalla sessione.

Il desktop accetta `--log-level`, `--log-dir` e
`--confirm-sensitive-logging` come descritto in `docs/deployment.md`; il log
è spento per default e Diagnostica/Trace richiedono consenso. La GUI conserva
l'attivazione, il cambio e la disattivazione della registrazione. Il parsing
e l'apertura della sessione precedono la sessione Trace appena creata e non
producono le proprie span in essa: questo limite e la revisione delle
proiezioni conservative rimangono nel lavoro Trace della fase 4.

Verifiche: `cargo xtask check` superato; 88 test sintetici desktop nel gate,
compresi navigazione stretta, prerequisito USB parziale, cambio log e sessione
Trace all'avvio. Il binario mostra `--help` e rifiuta Trace senza consenso con
exit 2. Un avvio sintetico senza server grafico con consenso e directory log
privata è terminato con exit 1 e ha chiuso la sessione: verifica il recupero
dell'errore di avvio, non l'uso nativo della GUI. Windows/macOS e USB fisica
non sono stati qualificati. Il commit di fase è quello che contiene questa
voce. Prossimo passo: fase 3.

### Fase 3 — editor della configurazione — 2026-12-07

La scheda Configurazione permette di scegliere il profilo e la persona e di
modificare il profilo, i dizionari di ricerca e alias e le regole dei parametri
comuni e personali. Il modulo guidato conserva i byte non interessati dalla
modifica; l'editor avanzato consente la correzione diretta del TOML. Le bozze
private possono contenere sintassi non valida; l'applicazione richiede la
validazione nel contesto effettivo e controlla modifiche esterne e identità
della persona. I campi numerici e data/ora incompleti restano visibili nel
modulo e possono essere salvati in bozza senza applicare il valore precedente.
Il cambio profilo mantiene le scelte di sessione quando la rispettiva voce
persistita non è cambiata. I metadati clinici e gli artefatti d'importazione
restano nella fase 4; le limitazioni di concorrenza e piattaforma della fase 1
restano valide.

La ricognizione aggiornata registra 34 funzioni senza Trace riconosciuto,
contro 45 nella baseline, e include le nuove funzioni dell'editor. Undici
helper della pipeline TXT hanno ora span di ingresso e uscita; una prova
sintetica controlla alcuni ingressi, uscite e redazione. Il conteggio resta
euristico: esclude interi file di logging e prefissi di redazione oltre alle
eccezioni individuali approvate; non prova emissione o correttezza e richiede
una revisione esplicita nella fase 4. Le proiezioni che omettono valori in modo
conservativo richiedono ancora verifica rispetto al contratto Trace.

Verifiche: `cargo xtask check` superato su Linux dopo aver aggiornato il test
della gerarchia Trace per la nuova funzione intermedia di parsing; il primo
tentativo era fallito su tale aspettativa. Nel gate: 551 test core superati,
3 ignorati, 124 desktop, 61 CLI, Clippy, build, documentazione e controllo di
pubblicabilità. I test sintetici multiframe coprono bozza non valida,
salvataggio e ripristino, applicazione impedita, campi incompleti, reset e
preservazione di sezioni TOML. GUI nativa, USB fisica e Windows/macOS non sono
stati qualificati. Il commit di fase è quello che contiene questa voce.
Prossimo passo: fase 4.

### Fase 4 — metadati e Trace — 2026-12-08

L'editor include i metadati clinici e le osservazioni della persona, i file
d'importazione e gli output generati individuati dall'inventario. La validazione
in memoria controlla la sintassi, i riferimenti tra file e i ruoli multipli
dello stesso percorso, anche con directory paziente annidate. Il controllo
leggero durante la modifica evita di rileggere le sorgenti di importazione;
quello completo viene eseguito prima dell'applicazione. Un test GUI sintetico
su due persone ha verificato che solo il file della persona selezionata venga
modificato. La qualifica GUI nativa e quella dei supporti reali restano aperte.
Una ricognizione indipendente dei loader ha confrontato il selettore con i
dieci file metadata fissi, i punti TOML scoperti nella directory osservazioni,
manifest, stati e output importati, profilo, dizionari con alias e regole
parametri. Le regole comuni sono mostrate nel contesto della persona scelta:
quando persone diverse usano dizionari in directory diverse, scegliere la
rispettiva persona per accedere al relativo file comune. La ricognizione è
statica e non sostituisce la prova GUI nativa.
Un test GUI sintetico con due dizionari verifica che una lista di alias vuota
non sia applicata e che la correzione modifichi soltanto il dizionario della
persona selezionata.
Una revisione dei prerequisiti ha rilevato che il pulsante preflight restava
attivo con un percorso obbligatorio vuoto. Ora è disabilitato e mostra il
motivo accessibile prima del click; un test GUI sintetico verifica anche che
non venga registrata un'azione preflight fittizia.

Il report Trace in fondo al registro ora distingue gli indizi statici dalle
revisioni registrate e dalle eccezioni individuali; il conteggio precedente
escludeva interi file e non è direttamente confrontabile. Un tentativo del
gate completo ha individuato una perdita di dati attraverso span aggiunte
alle funzioni interne di redazione: tali span sono state rimosse e i test AIFA
e metadata che avevano rilevato il problema sono passati.

Il 2026-12-08 `cargo xtask check` è passato dopo la correzione di
riconciliazione dei layout, delle etichette Trace e del validatore pubblico:
577 test core superati e 3 ignorati, 129 desktop, 64 CLI, 5 Windows-volume, 7 macOS-volume,
24 xtask, doctest, Clippy, build e pubblicabilità. Un precedente tentativo
era fallito perché il bootstrap degli observer aggiungeva record estranei;
gli eventi interni sono stati rimossi e i test interessati sono passati.
Gli observer scoped collegano le chiamate dirette degli adattatori a una
sessione Trace attiva; i test sintetici coprono nesting, mascheramento,
unwind, thread e span bilanciate, non le FFI native. Successivamente una
revisione indipendente ha trovato che il validatore pubblico completo degli
output importati non confrontava da solo i layout coesistenti: il controllo è
stato aggiunto e cinque test mirati sono passati; il gate completo è stato
ripetuto con successo anche dopo la correzione del prerequisito preflight.
I test desktop esercitano inoltre l'attivazione Trace tramite i parametri di
avvio e, separatamente, tramite selezione e consenso nella GUI; entrambi
verificano l'emissione di una span e la chiusura della sessione. La prova GUI
usa frame sintetici e non qualifica una finestra nativa.

Il manutentore ha scelto l'opzione A approvando le 65 eccezioni individuali
per gli interni di logging, redazione e gestione observer elencati nella
[ricognizione dei residui](verification/2026-12-08-trace-residue.md). Ogni
voce è registrata come non strumentata, con motivazione e criterio di
riesame. Il report contiene 77 eccezioni nel denominatore di funzioni/metodi:
le 65 appena approvate e 12 preesistenti. Segnala inoltre 22 lacune statiche
per funzioni adapter che emettono callback observer non riconosciuti
dall'euristica: la corrispondenza dei nomi è stata controllata nel sorgente,
ma non tutte le 22 funzioni sono state asserite individualmente a runtime.
Le 1.265 voci con soli indizi sintattici non costituiscono copertura runtime
dimostrata. Queste limitazioni e le verifiche native restano esplicite; non si
dichiarano coperte le voci non provate. Il commit di fase è quello che contiene
questa voce ed è il quarto commit di attuazione.

## Callback Trace degli adattatori nativi — 2026-12-03

Il core riceve le notifiche di ingresso e uscita degli adattatori Windows e
macOS tramite i rispettivi observer, evitando dipendenze circolari. Gli interni
di logging e redazione sono esclusi dalla strumentazione per decisione del
richiedente. Le notifiche di funzione non trasportano argomenti o risultati:
questi campi sono marcati come omissioni; le osservazioni native già esistenti
continuano a registrare i valori classificati disponibili.
Le API senza parametro observer (`inspect` e `as_str`) restano utilizzabili
senza callback; il core usa le varianti con observer. Le chiamate dirette alle
API senza observer non producono questi eventi e i rami nativi non sono stati
compilati o eseguiti in questo lotto.
Non sono state eseguite verifiche o prove su Windows, macOS, GUI nativa Linux
o USB fisica in questo lotto. La [procedura Trace manuale](verification/2026-11-29-procedura-trace-manuale.md)
e la [procedura GUI/USB Linux](verification/2026-11-29-procedura-gui-usb-linux.md)
descrivono le prove ancora a carico del manutentore. Gli elenchi delle lacune
più sotto sono snapshot precedenti a questo lotto.

## Lotto unico Trace — 2026-12-03

Su richiesta è stato svolto un solo lotto: aggiunte span ad helper CLI, USB e
TXT e aggiornati gli identificatori. Il precedente elenco delle lacune in
fondo al registro è uno snapshot antecedente a questo lotto. La strumentazione
resta incompleta: gli adattatori nativi e alcune funzioni interne di redazione
e logging richiedono ancora una soluzione che eviti dipendenze circolari o
ricorsione. I test non sono stati eseguiti per istruzione del richiedente; un
controllo degli spazi nel diff è stato eseguito per errore da un sottoagente.
Il formattatore ha rilevato due errori di sintassi nel lotto USB, corretti prima
del completamento della formattazione. Il lotto non è stato compilato né
validato e non qualifica GUI nativa o USB fisica.

## Inventario Trace unificato — 2026-12-02

Il lavoro è in corso. Gli identificatori persistenti e le revisioni correnti
sono uniti in [`log-inventory.json`](../process/log-inventory.json) tramite
`scripts/trace_inventory_ids.py --unify`. Il confronto con i due file precedenti
ha verificato la conservazione esatta di 4.397 identificatori e 149 revisioni,
compresi i record ritirati; le nuove voci sono aggiunte senza riusare ID.
Lo stato di revisione non è una misura della strumentazione o dei test.
La verifica di tutte le funzioni e la misura della copertura dei test sono
ancora in corso.
La ricognizione diretta dei crate `sanikey-windows-volume` e
`sanikey-macos-volume` ha individuato 18 funzioni senza una propria span,
registrate come `instrumented: false`. Alcuni confini nativi sono già osservati
dal core tramite callback, ma questo non dimostra uno span per ogni funzione
degli adattatori. Il core dipende da entrambi i crate: gli adattatori non
possono importare il logger del core senza una dipendenza circolare. Le prove
native Windows/macOS non sono state eseguite.
Il controllo sintattico ha inoltre identificato 20 funzioni `const`: la loro
firma attuale non può chiamare il logger runtime; ciascuna è registrata con
`instrumented: false` e motivazione esplicita, senza modificare l'API.
Il manutentore ha confermato il 2026-12-02 di non inserire istruzioni Trace
nelle funzioni `const`; gli ingressi e, se utili, le uscite possono essere
registrati dai chiamanti. Le eccezioni non dimostrano che ogni chiamante sia
stato esaminato.
Anche `trace_current` e otto funzioni direttamente necessarie ad avviare o
chiudere una span sono registrate come eccezioni specifiche: tracciarle con
lo stesso meccanismo causerebbe ricorsione. Le span emesse dai chiamanti non
equivalgono a span di queste funzioni. Non è un'esclusione dell'intero logger.
Un controllo sintattico più restrittivo individua 472 funzioni il cui intero
corpo è una macro di trace riconosciuta e 169 con un wrapper riconosciuto;
l'ultima parte dell'etichetta coincide col nome della funzione. Il controllo
non verifica il tipo proprietario completo, l'espansione, la copertura dei test
o la completezza dei campi.
Le 13 funzioni di `linux_volume.rs` sono state controllate nel sorgente e
registrate come strumentate, con riferimenti separati ai rispettivi test Trace.
`cargo test -p sanikey-core --offline linux_volume::tests` ha superato 22 test;
questo risultato non qualifica una chiavetta USB fisica.
Le due funzioni pubbliche di preflight metadata e la loro funzione interna
emettono ora span distinti; il test sintetico
`metadata::tests::tracing::trace_level_records_preflight_person_boundary`
verifica ingressi, uscite correlate e durata per entrambe le varianti.
I confronti `OperationError::eq` e `CommandResult::eq` hanno ora span propri;
i rispettivi test sintetici verificano le uscite correlate e, per l'errore,
la mancata registrazione del segreto. Nel Trace della scrittura del manifest
simulato il chiamante registra anche la versione restituita da `version()`;
il relativo test sintetico è passato. Nessuna funzione `const` è stata modificata.
Le cinque implementazioni CLI di accesso ai messaggi d'errore e le tre
implementazioni della loro proiezione Trace sono ora strumentate. Il test
aggregato CLI verifica span correlati e conservazione dell'omissione dei segreti.
`cargo test -p sanikey-cli --offline --bin sanikey` ha superato 61 test.
Le funzioni `run_operation` e `run_operation_with_trace_result` ora emettono
span distinte con i propri nomi; l'integrazione sintetica verifica entrambi i
confini. Sono stati strumentati anche il confronto, il formato Debug e la
proiezione classificata di `OperationError`. `cargo test -p sanikey-core
--offline` ha superato 508 test unitari e tutti i test di integrazione eseguiti;
tre test unitari sono rimasti ignorati. Una prova intermedia aveva segnalato
due aspettative da aggiornare dopo la distinzione dei nomi; il riesito completo
successivo è passato.
Nel file `operation.rs` il controllo del sorgente ha individuato span per
tutte le 17 funzioni e metodi non `const`; le due funzioni `const` conservano
l'eccezione concordata. I riferimenti ai test Trace sono distinti da questo
controllo statico. Dopo la strumentazione della proiezione degli eventi, il
gruppo `cargo test -p sanikey-core --offline operation` è passato.
Dopo la distinzione dei nomi delle span, `cargo test -p sanikey-cli -p
sanikey-desktop --offline` ha superato rispettivamente 61 e 81 test sintetici.
Le due funzioni wrapper dei comandi e l'helper `trace_cli_call` hanno ora span
proprie; il test aggregato controlla anche la correlazione dei nuovi genitori.
La successiva esecuzione dei 61 test CLI è passata. Gli argomenti callback
dell'helper sono esplicitamente omessi perché non rappresentabili; il risultato
usa la proiezione già classificata dal chiamante.
Le cinque funzioni ausiliarie Office prive di span sono ora strumentate e
verificate insieme ai processi sintetici: 10 test Office passati, uno ignorato.
Il callback e il risultato generico di `run_office_body` e l'iteratore di
`trace_path_list` sono indicati come non rappresentabili; la lista dei percorsi
prodotta è registrata con le classificazioni esistenti.
Le sei funzioni ausiliarie dello snapshot di integrità hanno ora span proprie;
il test aggregato ne controlla gli ingressi e le uscite correlate. Tutti i tre
test sintetici del modulo integrità sono passati.
La proiezione TOML nominata e i due helper generici di Trace dei metadati hanno
ora span proprie; i 23 test sintetici metadata sono passati. L'input generico
di `trace_metadata_result` è esplicitamente omesso: il risultato classificato
è registrato all'uscita senza valutare due volte la formattazione `Debug`.
Anche i callback generici di `trace_metadata_call` sono omessi.
Il controllo aggregato `cargo test --workspace --all-targets --locked
--offline` ha superato 692 test su 16 eseguibili; tre test sono stati ignorati.
Il risultato riguarda soltanto la revisione corrente e non dimostra copertura
completa delle funzioni o qualifica GUI/USB native.
Le cinque funzioni ausiliarie della classificazione del testo GUI hanno ora
span proprie. Il test sintetico verifica uscite correlate, cambiamenti del
testo e omissione di segreti; l'intero gruppo di 81 test desktop è passato.
Non è stata eseguita una prova GUI nativa.
Anche i due helper generici dei segni vitali sono strumentati; il test
aggregato ne verifica le uscite correlate e l'esclusione dei segreti.
Il gruppo di sette test sintetici dei segni vitali è passato. I callback e
l'input generico Debug sono omessi; la proiezione classificata è in uscita.
Gli otto helper dell'export simulato hanno ora span proprie. Sei test mirati
sono passati, compresa la verifica che i proiettori non siano valutati quando
Trace è spento. Un primo test aveva evidenziato una relazione padre da aggiornare
e un successivo tentativo di compilazione usava un livello inesistente; entrambi
sono stati corretti prima dell'esecuzione conclusiva. Input Debug generici e
callback non rappresentabili sono omessi esplicitamente.
Una revisione intermedia ha inoltre rilevato la valutazione prematura dei
proiettori a Trace spento; è stata rimossa e coperta dal test relativo.
Il lotto importazione osservazioni aggiunge span a 21 funzioni, incluse le
proiezioni classificate. I 29 test sintetici mirati sono passati; un controllo
intermedio aveva individuato una perdita di classificazione nel nome di un
campo, corretta prima della prova conclusiva. Input generici non rappresentabili
e callback sono omessi esplicitamente; i valori privati classificati restano
registrabili.
Le proiezioni della configurazione nei due validatori di volume Windows e macOS
hanno span proprie; il gruppo di 34 test volume eseguito su Linux è passato.
Queste fixture non esercitano le API native Windows/macOS né una USB fisica.
Il lotto AIFA aggiunge span agli helper di proiezione e redazione; 36 test
sintetici mirati sono passati. Un controllo intermedio ha rilevato che copie
derivate di un segreto potevano precedere il relativo marcatore: il collettore
omette ora l'input misto quando non è ancora proiettabile in sicurezza; la
proiezione finale conserva i dati non segreti e rimuove le copie del segreto.
Il callback e il risultato generico del runner rimangono omissioni esplicite.
Una successiva esecuzione aggregata ha superato i 512 test unitari core
(tre ignorati) e i 61 CLI, ma si è fermata su un'asserzione di parentela del
test di integrazione report parametri, che non considerava il nuovo runner.
L'asserzione è stata aggiornata e il test di integrazione mirato è passato;
l'esecuzione aggregata completa dovrà essere ripetuta al termine del lotto.
Gli helper e le implementazioni di proiezione dei contenitori sono stati
strumentati; i 26 test mirati sono passati. Callback generici, buffer opachi,
handle e valori generici non rappresentabili restano omissioni esplicite;
i rami di errore conservano la classificazione del messaggio. Nei report dei
parametri le sei funzioni ausiliarie hanno span proprie e gli errori classificati
non sono più formattati come testo ordinario. La prova sintetica copre anche un
errore esplicitamente segreto. Durante un test avviato mentre il lotto contenitori
era ancora in modifica, il compilatore ha rilevato una chiamata ricorsiva del
runner; è stata corretta prima dei test riusciti.
Il batch database/inventario ha richiesto la correzione di due errori di
compilazione nei test e di alcune segnalazioni Clippy. Una prova aggregata ha
poi rilevato una perdita di un messaggio classificato nell'helper generico
`trace_no_paths`: l'input generico è ora omesso invece di essere formattato.
Anche una variante d'errore SQLite e un'aspettativa di parentela del test sono
state corrette. La successiva prova core ha superato i test interessati, ma un
test AIFA ha incontrato dati residui in una directory temporanea riutilizzata;
il nome della fixture ora include un nonce e la ripetizione mirata è passata.
La prova completa finale resta da rieseguire.
Il successivo checkpoint `cargo test --workspace --all-targets --locked
--offline --no-fail-fast` è passato: 702 test su 16 eseguibili, tre ignorati.
Il Clippy mirato del core (`cargo clippy -p sanikey-core --all-targets --locked
--offline -- -D warnings`) è passato dopo le correzioni indicate.
Il lotto configurazione/PDF aggiunge span agli helper e preserva i contenuti
privati del profilo con redazione dei segreti. La proiezione PDFium ora termina
la propria span prima del genitore. Sono stati corretti un'uscita anticipata
del lettore OCR e il rischio di registrare byte non UTF-8 contenenti un segreto
riconoscibile. Una prima prova aggregata ha rilevato aspettative di parentela e
formato da aggiornare; una successiva prova core ha superato 520 test, con tre
ignorati e un'asserzione di parentela ancora errata. Dopo la correzione la
prova mirata è passata; il Clippy mirato core è nuovamente passato. I test
coinvolgono fixture sintetiche, non una GUI nativa.
Il checkpoint successivo `cargo test --workspace --all-targets --locked
--offline --no-fail-fast` è passato con 705 test su 16 eseguibili e tre ignorati,
dopo le correzioni di parentela e formato descritte sopra.
Un successivo lotto su estrazione testo, immagine USB e build ha richiesto la
correzione di aspettative sui dati e sulla parentela delle span. Dopo le
correzioni, lo stesso comando ha superato 710 test su 16 eseguibili, con tre
ignorati. Questo checkpoint precede le ulteriori modifiche in corso e non
dimostra la copertura di tutte le funzioni o dei rami di trace.
Il lotto DICOM, export e desktop ha richiesto la correzione di un runner
ricorsivo, di aspettative di parentela e di una proiezione GUI che perdeva la
classificazione di un segreto. La successiva esecuzione dello stesso comando ha
superato 712 test su 16 eseguibili, con tre ignorati. L'ingresso iniziale di
`desktop::main` non è acquisito nell'avvio normale perché precede l'attivazione
della sessione. Il fallback USB non Linux è strumentato, ma il relativo test,
escluso dalla compilazione Linux, non è stato eseguito. Callback, risultati
generici e alcuni byte binari DICOM non rappresentabili restano omissioni
esplicite. Questi risultati non dimostrano la copertura completa del trace.
`cargo xtask check` è passato dopo la correzione di tre avvisi Clippy nel
lettore dell'inventario e di un percorso specifico dell'host nella procedura di
conversione. La revisione statica completa e la verifica delle prove restano
aperte; il gate superato non equivale a tale revisione.
Audit Codira: tre implementazioni `Debug` di fixture prive di Rustdoc sono
state documentate in un unico lotto; dopo la reindicizzazione la ripetizione
non ha prodotto risultati. Una nuova esecuzione dei test con LLVM 23 e
`-C instrument-coverage` è passata. Limitando il conteggio ai file `src` dei
singoli eseguibili unitari, escluse le directory e i file `tests`, risultano:
core 88,83% righe e 84,66% funzioni LLVM; CLI 91,19% e 87,57%; desktop
93,56% e 91,12%; adattatore Windows 93,18% e 90,00%; adattatore macOS 91,39%
e 75,00%. I test inline restano inclusi, le integrazioni non contribuiscono a
questi totali e il codice nativo condizionale non viene qualificato su Linux.
Le funzioni LLVM includono istanziazioni e funzioni generate: queste misure
non sono percentuali di funzioni Rust con trace né di correttezza dei trace.
Alla precedente ricognizione delle funzioni/metodi nominati: 248 voci erano
registrate come strumentate e 47 come prive di span (20 `const`, 18 degli
adattatori nativi e nove primitive del logger). Altre 630 corrispondono a
pattern sintattici sull'intero corpo, 199 hanno altri indizi di trace e 206
non hanno un indizio riconosciuto. Queste tre categorie sono da verificare:
non sono conteggi di funzioni mancanti né copertura dei test.
Per il lotto di discovery/regole dei parametri, una prima compilazione dei test
ha rilevato due import mancanti; una prova successiva ha rilevato un'aspettativa
JSON errata. Dopo le correzioni, l'esecuzione aggregata ha incontrato una
directory temporanea residua con nome riutilizzato: il nome della fixture ora
include anche un nonce temporale. Le verifiche aggregate sono in corso.
Il test di integrazione discovery ha poi richiesto l'aggiornamento della
parentela per il nuovo runner; la prova mirata è passata. La successiva
esecuzione `cargo test --workspace --all-targets --locked --offline` ha
superato 699 test su 16 eseguibili, con tre test ignorati. Gli helper di
discovery e regole dei parametri e la proiezione dei filtri hanno ora span
proprie; i callback e gli input Debug generici non rappresentabili restano
omissioni esplicite. La prova puntuale delle proiezioni discovery è passata
anche dopo l'aggiunta della verifica di correlazione delle uscite.

Una misura intermedia LLVM 23.1.6 ha eseguito con successo
`cargo test --workspace --all-targets --locked --offline` su Linux con
`RUSTFLAGS='-C instrument-coverage'`. Profili isolati per eseguibile e
`llvm-profdata`/`llvm-cov export --summary-only` non hanno emesso avvisi di
dati non corrispondenti. Considerando soltanto i file `src` dei test unitari,
esclusi i file e le directory `tests` separati, risultano:

| Crate | Righe eseguite | Funzioni LLVM eseguite |
| --- | ---: | ---: |
| core | 30.347 / 34.425 (88,15%) | 3.721 / 4.422 (84,15%) |
| CLI | 6.685 / 7.354 (90,90%) | 542 / 629 (86,17%) |
| desktop | 7.901 / 8.428 (93,75%) | 598 / 647 (92,43%) |
| adattatore Windows | 41 / 44 (93,18%) | 9 / 10 (90,00%) |
| adattatore macOS | 138 / 151 (91,39%) | 12 / 16 (75,00%) |

Questa misura **include test inline** nei file sorgente e istanziazioni di
funzioni generate dal compilatore; non equivale alla copertura del solo codice
di produzione e non include il contributo dei test di integrazione. Le parti
native non compilate su Linux sono escluse. I numeri non misurano la presenza
o la correttezza degli eventi Trace. Un primo tentativo aggregato con profili
mescolati ha segnalato dati di funzione non corrispondenti ed è stato scartato.

## Ripresa del Trace e prova manuale — 2026-11-29

Il lotto in corso aggiunge span ai confini CLI, DICOM, estrattori esterni e
copia USB, e riduce alcune riclassificazioni del testo GUI e degli argomenti
CLI. I test sintetici relativi sono distinti dalla qualifica operativa. La
[procedura manuale del Trace](verification/2026-11-29-procedura-trace-manuale.md)
descrive la prova GUI e CLI con dati sintetici: la parte GUI resta da eseguire.
Il comando CLI `info` della procedura è stato eseguito con un log sintetico;
non qualifica gli altri flussi. La prova GUI/USB fisica resta separata e non
è stata eseguita. La tracciatura e la verifica per tutte le funzioni non sono
ancora dimostrate; restano esplicite le omissioni quando la provenienza delle
celle non è disponibile e le qualifiche Windows/macOS.
La propagazione dei tag è migliorata nei punti indicati, ma non è ancora
generale: alcune proiezioni continuano a redigere testo o strutture ai confini
delle funzioni. I precedenti tempi di Trace non misurano questo lotto.
L'inventario dopo il lotto conta 134 `covered`, 15 `exception` e 4.191
`unreviewed`: include macro, closure e piattaforme non Linux e non è una
percentuale di copertura. Otto revisioni CLI sono collegate al test aggregato
che confronta esplicitamente i rispettivi ingressi e risultati; gli altri
interventi non sono stati promossi automaticamente a `covered`.
Le prove mirate comprendono 61 test CLI, i casi sintetici di generazione DICOM,
le prove di estrattori simulati e copia USB su directory temporanee, e i test
del modulo osservazioni. Non dimostrano il comportamento dei programmi
esterni reali, di una chiavetta fisica o dei flussi non esercitati. La prova
di interoperabilità DICOM con pydicom è stata saltata perché il relativo
interprete di test non era configurato.
`cargo xtask check` è passato dopo una correzione Clippy e il ripristino del
conteggio di righe nella proiezione SQLite, verificato dal test mirato. Il
superamento del gate non equivale a copertura completa del Trace.
L'audit Codira ha individuato dieci elementi senza documentazione, corretti
in un lotto; dopo la reindicizzazione l'audit restituisce `no_matches` per
305 file supportati. La completezza sull'intero repository non è stabilita:
12 asset non hanno un analyzer e gli embedding sono stati lasciati pendenti.

## Identificatori opachi dell'inventario Trace — 2026-11-29

Su richiesta del manutentore, l'inventario non usa più impronte dei file per
identificare le voci o invalidare le prove. Il registro degli ID e le modalità
di aggiornamento sono descritti nel [piano di verifica](../process/piano-verifica-log-aggregata.md).
La conversione ha mantenuto i 4.241 elementi e gli stati precedenti: 126
`covered`, 15 `exception` e 4.100 `unreviewed`; i 630 record storici restano
separati. Una seconda esecuzione dello script non assegna ID aggiuntivi. Questi
stati non attestano una nuova esecuzione dei test citati né completano il Trace.
Il goal resta sospeso e le prove operative GUI e USB restano da eseguire.
`cargo test -p xtask --offline` passa con 20 test; `cargo xtask check` passa
dopo la correzione di una segnalazione Clippy nel primo tentativo.

## Sospensione del goal e commit parziale — 2026-11-29

Su richiesta del manutentore il goal è sospeso e lo stato corrente è salvato
nel commit che contiene questa voce. Il Trace resta incompleto: l'inventario
valido riporta 126 `covered`, 15 `exception` e 4.100 `unreviewed`, incluse
macro, closure e piattaforme non Linux. Non sono percentuali. Non è stata
completata la verifica individuale né un audit Codira finale dopo le ultime
modifiche. Il più recente `cargo xtask check` superato precede queste ultime
modifiche e non le qualifica; i test pertinenti eseguiti successivamente sono
registrati nel lotto sottostante. Il commit è parziale e non chiude il piano.

Il quarto commit funzionale Linux è `7aae6e2`. Le prove con GUI nativa e USB
fisica restano **da eseguire** secondo la [procedura operativa](verification/2026-11-29-procedura-gui-usb-linux.md):
averla documentata non equivale a eseguirla. Non è stato fatto push. Il
contatore del goal alla sospensione indicava 9.766.956 token; il consumo non
dimostra avanzamento funzionale o copertura. Alla ripresa: verificare lo stato
del worktree e dell'inventario, proseguire soltanto su richiesta, completare le
prove mancanti e poi eseguire gate e audit finali.

## Lotto trace Linux in corso — 2026-11-29

La GUI usa lo stesso testo classificato per cattura e barra di progresso; una
prova sintetica confronta testo renderizzato e log su più frame, inclusi
cambiamenti e rimozione di un avviso. I confini dei comandi CLI tracciano
argomenti e risultati rappresentabili, con omissioni esplicite delle callback;
una prova batch verifica i percorsi descritti nella
[ricevuta CLI e GUI](verification/2026-11-29-log-cli-gui.md). Il modulo degli
snapshot di integrità registra le span di funzione e dichiara le omissioni dei
byte: [ricevuta e limiti](verification/2026-11-29-log-integrity.md).
La traversata delle esclusioni dell'inventario registra filtri e risultati;
11 test mirati passano, inclusi percorsi annidati e isolamento di Eventi.
La riconciliazione dei layout delle osservazioni e i merge di serie e punti
hanno ora span Trace con errori redatti; `cargo test -p sanikey-core
metadata::tests::tracing` è passato con sette test sintetici, incluse
divergenze e conflitto di punti. Non prova tutte le combinazioni dei layout.
Un batch desktop verifica anche i payload di eventi worker sintetici; non
dimostra le operazioni interne dei worker o dei servizi esterni.
L'estrazione testuale è descritta nella
[ricevuta dedicata](verification/2026-11-29-log-text-extraction.md): un batch
aggiuntivo verifica rotte HTML, Office e XLSX su fixture sintetiche.
Una [misura su build sintetica](verification/2026-11-29-log-build-measure.md)
registra tempi e dimensioni per i quattro livelli; con la stessa sorgente,
il confronto SQLite tra logging spento e Trace non rileva differenze
significative. È una sola esecuzione per livello, non un benchmark statistico.
Il test di integrazione `trace_parameter_discovery` è passato con due prove:
la seconda verifica cinque parser su fixture sintetiche, le span correlate e
un errore di validazione; non estende la copertura ad altri input.
Codira index e audit non hanno segnalato documentazione mancante nei file
supportati; 12 asset non hanno analyzer. L'indicizzazione ha emesso un
`ResourceWarning` relativo a una connessione SQLite, senza errori di analisi.
La [riconciliazione dell'inventario](../process/verification/2026-11-29-log-inventory-reconciliation.md)
conserva separatamente 158 revisioni storiche invalidate dagli hash correnti;
lo snapshot conta 3.402 voci `unreviewed`, comprese closure e macro, e non
costituisce una percentuale di copertura. Le funzioni dei cinque file di
produzione modificati restano da rivalutare individualmente.
Una successiva [riconciliazione](../process/verification/2026-11-29-log-inventory-reconciliation-final.md)
ha conservato una nuova revisione storica con evidenza cambiata; la prova ZIP
è stata rieseguita e associata all'hash aggiornato. Le attestazioni CLI e
parametri successive descrivono solo i casi osservati. La copertura complessiva
del piano Trace rimane da verificare.
Una rilevazione intermedia di `cargo xtask log-inventory` riporta 3.923 voci: 468 `covered`, 19
`exception` e 3.436 `unreviewed`, incluse macro e closure. La
[proposta per il bootstrap del logger](../process/verification/2026-11-29-log-inventory-logger-bootstrap-proposal.md)
individua dodici possibili eccezioni, ancora da valutare: non sono state
applicate al manifest. Proseguire dai flussi e dalle voci non revisionati,
senza dedurre copertura dai conteggi o dalle sole span presenti.
La [rilevazione successiva](../process/verification/2026-11-29-log-inventory-reconciliation-post-cli.md),
dopo gli ultimi cambiamenti sorgente, conta 4.000 voci: 448 `covered`, 19
`exception` e 3.533 `unreviewed`. I conteggi restano sintattici e includono
closure e macro; gli stati descrivono esclusivamente le prove collegate.
Un'ulteriore [riconciliazione](../process/verification/2026-11-29-log-inventory-reconciliation-final.md)
conta 4.068 voci, di cui 431 `covered`, 19 `exception` e 3.618 `unreviewed`;
196 record storici sono conservati. La ricevuta finale ha sostituito un testo
precedente non committato senza conservarne una copia: i record e i metadati
dei batch restano nell'archivio, mentre il testo sostituito non è disponibile.

Il primo tentativo di gate di questo lotto si è fermato su un test sintetico
di integrity con un'asserzione errata; corretto, il test mirato passa. Un
successivo tentativo si è fermato su una closure ridondante segnalata da
Clippy nella CLI, poi corretta. Il test esistente LibreOffice simulato ha
fallito una volta nella suite di estrazione; isolato e nella successiva suite
mirata è passato, causa non accertata. La procedura operativa GUI è stata
corretta: il pulsante importazione è disponibile dopo il preflight.
Un ulteriore gate ha rilevato `serde_json` disponibile solo nei test desktop e
un'inizializzazione della fixture respinta da Clippy; corrette le proiezioni e
la fixture, `cargo check` desktop, Clippy mirato e test mirato sono passati.
La successiva esecuzione di `cargo xtask check` con Rust 1.99.1 è passata:
457 test core, tre ignorati, 49 CLI e 75 desktop, oltre agli altri controlli
previsti dal gate. Questo esito non chiude le revisioni Trace pendenti.

Nella continuazione una revisione ha riprodotto con fixture sintetica una
fuga nel Trace di valori segreti passati come `--api-key VALORE`: i token
venivano redatti separatamente. La redazione CLI ora riconosce anche coppie
opzione-valore e valori ripetuti negli errori; `cargo test --offline -p
sanikey-cli` è passato con 53 test. Un segreto senza indicatore riconoscibile
non è identificabile con certezza. Le span CLI includono anche interazione
AIFA e decisioni sui percorsi USB; la suite usa pseudo-terminale e directory
sintetici, non servizio AIFA o USB fisica. La misura e la revisione hanno
inoltre individuato copie e proiezioni eseguite senza Trace in integrità,
estrazione e desktop: le copie ora sono limitate al percorso Trace, con test
mirati passati. Queste modifiche successive al gate richiedono un nuovo gate
al termine del lotto.
Il gate successivo ha superato formattazione, Clippy, test e smoke test ma si
è fermato sul controllo di pubblicabilità per un percorso personale nella
ricevuta di riconciliazione; il percorso è stato sostituito e il controllo
specifico è passato prima della riesecuzione del gate.
La riesecuzione di `cargo xtask check` è passata: 458 test core, tre ignorati,
53 CLI, 75 desktop, build, Clippy, doctest e controlli documentali. Le prove
di integrazione mirate e il gate non sostituiscono le revisioni Trace pendenti.
Prossimo lavoro: verificare per flusso i confini e i casi non ancora provati,
incluso il bootstrap del logger, e associare evidenze individuali solo dopo
revisione. Il commit unico Trace non è stato ancora creato.

Una nuova build sintetica Trace ha prodotto 1.073 coppie di ingressi/uscite
senza errori di correlazione rilevati; il confronto SQLite sulla stessa sorgente
è passato. La [misura](verification/2026-11-29-log-build-measure.md) precisa
che si tratta di una sola fixture e non certifica la copertura delle chiamate.
Una revisione privacy ha poi riprodotto una fuga di credenziali sintetiche nel
testo e nei percorsi contenenti URL con userinfo; la redazione centrale è stata
corretta e la riproduzione CLI→core non mostra più il marker sintetico. I test
mirati includono URL con percent-encoding, slash escapati e percorsi Unix non
UTF-8; [evidenza e limiti](verification/2026-11-29-log-url-userinfo.md).
Sono stati strumentati apertura, transazione, schema, commit e le operazioni
SQL parametrizzate di documenti, testo, FTS, metadata e DICOM, inclusi i
binding rappresentabili. La [ricevuta SQLite](verification/2026-11-29-log-sqlite-boundary.md)
descrive la prova batch e i limiti; `cargo test -p sanikey-core --lib
database::tests -- --quiet` è passato con sei test. Il runtime interno SQLite
non è osservato e gli errori di apertura/transazione/commit non sono stati
forzati dalla fixture.
La freshness delle osservazioni registra anche il percorso dei documenti
sorgente, verificato con una fixture separata ai livelli Trace ed Eventi. Le
operazioni CLI di estrazione e preflight, la cache e il ciclo della directory
temporanea hanno span proprie: il batch `build::tests` è passato con 19 test,
inclusi errori di operazione e cleanup. Non sono simulati errore dell'orologio,
creazione della directory fallita o panic della callback.
Le chiamate esterne per listing delle immagini disco e per validazione/listing
7z e RAR sono osservate con argv, esiti e stream disponibili. I batch usano
processi sintetici, verificano anche il fallback e preservano le redirezioni
originali; non qualificano i programmi reali. Dettagli e omissioni nelle
ricevute [immagini disco](verification/2026-11-29-log-disk-image-listing.md)
e [7z/RAR](verification/2026-11-29-log-7z-rar-processes.md).
Il gate `cargo xtask check` dopo queste modifiche è passato con Rust 1.99.1:
464 test core, tre ignorati, 54 CLI, 75 desktop e controlli di build, Clippy,
doctest e documentazione. La verifica resta circoscritta ai casi eseguiti.

Un'ulteriore revisione ha riprodotto un valore segreto sintetico in una query
URL con chiave percent-encoded; la classificazione centrale ora decodifica la
chiave prima di redigere il valore. Il test mirato e la riproduzione CLI→core
sono passati; la [ricevuta](verification/2026-11-29-log-url-userinfo.md)
delimita i casi coperti. Il nuovo test aggregato CLI confronta build e log dei
quattro livelli. La [riconciliazione successiva](../process/verification/2026-11-29-log-inventory-after-rsync.md)
mantiene 196 revisioni storiche e riporta 4.073 voci, di cui 3.623
`unreviewed`, incluse macro e closure. Nessuna copertura è stata trasferita ai
nuovi hash. Il commit Trace e la verifica aggregata completa restano pendenti.
Il successivo `cargo xtask check` è passato con Rust 1.99.1: 466 test core,
tre ignorati, 55 CLI, 75 desktop e controlli di build, Clippy, doctest e
documentazione. Il gate dimostra soltanto i casi effettivamente eseguiti.

Una successiva prova sintetica ha riprodotto una fuga nelle proiezioni della
mappa `findmnt` e nei risultati di ispezione: i valori restituiti al prodotto
sono rimasti invariati, mentre il Trace ora redige i segreti riconoscibili.
Il test iniziale ha riprodotto il difetto e la suite Linux volume è poi passata
con 22 test; [dettagli e tentativi](verification/2026-11-29-log-findmnt-secrets.md).
Sono state corrette anche due proiezioni DICOM per warning di copia e valori
dei tag: 34 test DICOM e l'integrazione Trace media sono passati con fixture
sintetiche, senza dati clinici né hardware. Questi cambiamenti successivi al
gate richiedono un nuovo gate al confine del lotto.

La classificazione delle colonne delle osservazioni è ora mantenuta durante
trasformazione dei punti e propagazione degli errori fino a CLI e GUI. I dati
ordinari restano registrabili; i segreti identificati sono esclusi anche da
ID e warning derivati e dal testo diagnostico, senza cambiare quello mostrato.
I test sintetici core, CLI e GUI coprono anche il cambio di stato e i livelli
Eventi, Diagnostica e Trace: [dettagli e limiti](verification/2026-11-29-log-observation-classification.md).
La suite CLI è passata con 56 test e quella desktop con 77; un primo `cargo
check` non-test ha rilevato la dipendenza `serde_json` dichiarata solo per
sviluppo, poi promossa a dipendenza ordinaria già presente nel lockfile e
verificata con `cargo check --locked`. Un primo test mirato della revisione
indipendente con `--exact` non qualificato ha selezionato zero casi; le tre
prove sono state poi rieseguite con successo.
L'audit Codira ha individuato 11 descrizioni Rust mancanti, aggiunte in un
unico lotto; dopo la reindicizzazione l'audit non rileva problemi nei file
analizzati. Restano 12 asset senza analyzer e un `ResourceWarning` SQLite
durante l'indicizzazione, senza errori di analisi. Il primo gate successivo si
è fermato su due segnalazioni Clippy in codice e test; entrambe corrette, il
controllo Clippy del workspace è passato prima della riesecuzione del gate.
La riesecuzione ha superato Clippy e i test, ma i doctest si sono fermati
perché `ring` non era disponibile in formato rlib; il comando isolato
`cargo test --doc -p sanikey-core --locked` è poi passato con due doctest.
La causa del fallimento precedente non è accertata.
La [riconciliazione aggiornata](../process/verification/2026-11-29-log-inventory-after-classified-errors.md)
archivia altre 168 revisioni invalidate senza trasferirne la copertura: lo
snapshot di quel momento conta 4.173 voci, di cui 281 `covered`, una `exception` e
3.891 `unreviewed`, incluse closure e macro. I conteggi non rappresentano una
percentuale; la verifica individuale e il commit Trace restano incompleti.
Una successiva riesecuzione del gate ha superato doctest e build ma si è
fermata sul percorso locale nella nuova ricevuta; sostituito con un percorso
relativo alla home, `python3 scripts/check_publishable.py` è passato.
Il successivo `cargo xtask check` è passato con Rust 1.99.1: 477 test core,
tre ignorati, 56 CLI, 77 desktop, doctest, build e controlli documentali.
Il gate non dimostra le voci Trace ancora non revisionate.
Una prova successiva ha rilevato che il testo diagnostico di alcuni errori GUI
era registrato come proiezione JSON anziché come frase visualizzata. La
ricostruzione conserva ora anche i prefissi e sostituisce i segmenti segreti;
la suite desktop è passata con 78 test, inclusa la verifica dei record
effettivi e del livello Eventi. [Riproduzione e limiti](verification/2026-11-29-log-gui-status-text.md).
Il test del writer dei report parametri esercita ora il ramo annidato con
risultato presente e verifica il collegamento tra span; il test di
integrazione mirato è passato con una fixture sintetica. La revisione statica
di dodici possibili eccezioni del bootstrap è nella
[ricevuta dedicata](../process/verification/2026-11-29-log-inventory-logger-bootstrap-review.md):
non è stata ancora applicata al manifest. Le modifiche successive a GUI e CLI
richiedono una nuova riconciliazione degli hash prima del commit Trace.
Il tentativo di applicare le dodici eccezioni si è fermato al controllo
preventivo perché la modifica alla prova dei report parametri ha reso obsoleta
una sua evidenza esistente; nessun record è stato modificato. La riconciliazione
resta da svolgere insieme alle altre revisioni invalidate al termine del lotto.
La successiva correzione nel logger ha cambiato anche gli hash citati dalla
proposta di bootstrap: gli ID vanno verificati di nuovo prima dell'integrazione.
Il comando CLI `validate-usb` conserva ora la causa classificata degli errori
in Trace insieme allo stdout effettivo, senza cambiare output o status per
l'operatore. Tre manifest sintetici verificano cause distinte e isolamento di
Eventi; la suite CLI è passata con 57 test. [Prova e limiti](verification/2026-11-29-log-validate-usb.md).
Una proiezione GUI non ricostruibile è ora dichiarata come omissione tecnica
distinta da un segreto, anche al cambio successivo del controllo; la prova
mirata passa sui tre livelli. La ricevuta GUI descrive il limite residuo.
La suite desktop successiva è passata con 79 test e i 38 test del modulo di
logging sono passati. Una prova dei parametri ha evidenziato che la redazione
può includere contesto non segreto: quando il valore redatto contiene spazi o
una sequenza `\\n`, il log ora segnala `[context_may_be_omitted]`, senza
presumere che il contesto sia effettivamente stato perso. La prova iniziale
che richiedeva la conservazione del testo è fallita; la prova aggiornata
verifica il limite e la protezione del segreto. Due test di integrazione
coprono discovery, regole, decisioni e materializzazione con dati sintetici.
Un test aggregato della configurazione verifica anche l'errore filesystem di
importazione per sorgente mancante. L'accessor `accounts()` resta `const`.
Clippy per core e desktop, con tutti i target e warning bloccanti, è passato;
il gate completo e il nuovo audit Codira restano da eseguire al confine del
lotto, dopo la riconciliazione delle prove.
La prova AIFA aggregata include inoltre chiamate dirette al client con schema
non supportato, senza rete, e controlla errore e redazione dell'URL in Trace e
isolamento di Eventi; il test mirato è passato.
Una prova successiva ha riprodotto una fuga di due marker segreti sintetici
nelle proiezioni del controllo privacy runtime. Le assegnazioni riconoscibili
in identificativo e messaggio sono ora redatte, senza cambiare l'errore
restituito; nove test privacy sono passati. La [ricevuta](verification/2026-11-29-log-runtime-privacy.md)
descrive anche il contesto che può essere omesso. L'errore è stato poi
proiettato per segmenti, conservando il contesto ordinario tra i campi; il
test CLI sintetico verifica l'output originale e l'assenza del segreto in
Trace. Un tentativo precedente non è compilato durante una modifica
concorrente ai container; corretto il bound dell'helper, il test è passato.
Nel conteggio pagine PDF il
Trace conserva ora l'errore di caricamento `lopdf` redatto, mentre l'API resta
`Option<usize>`: dieci test PDF sono passati, con byte del PDF esplicitamente
omessi. La prova dei segni vitali controlla inoltre i collegamenti tra le span
effettivamente esercitate; sette test sono passati.
Le proiezioni degli errori di configurazione includono ora codice e messaggio
classificato. Una fixture diretta con `OperationError::new_secret` ha mostrato
la perdita della classificazione nel proiettore; corretta la propagazione, sono
passati 20 test Trace della configurazione e il test aggregato di caricamento.
La fixture diretta verifica il contratto del proiettore, non dimostra che il
caso sintetico sia raggiungibile nel flusso di produzione corrente.
I flussi ZIP e 7z osservano ora il confine di copia dello stream: registrano
il numero di byte a successo e l'errore redatto, dichiarando omesso il payload
binario e il conteggio parziale non disponibile in caso di errore. La suite
container è passata con 22 test; una prima esecuzione ha rilevato una vecchia
aspettativa sul motivo dell'omissione, aggiornata a `unsupported_type`.
La suite metadata è passata con 21 test dopo la correzione concorrente del
bound `Read` nell'helper dei container.
La successiva suite core completa è passata con 482 test e tre ignorati;
la suite CLI con 58 test. Clippy per core e CLI con tutti i target è passato.
Questi controlli non sostituiscono `cargo xtask check` al termine del lotto.
Una revisione successiva ha corretto in gruppo i proiettori tipizzati che
perdevano la classificazione di `OperationError`; prove dirette con segreti
sintetici e i relativi limiti sono nella [ricevuta](verification/2026-11-29-log-error-projections.md).
Le macro generiche con risultati `Debug` restano da revisionare separatamente.
Un tentativo della suite core ha segnalato due aspettative Trace da aggiornare
e un errore di pulizia di una directory temporanea: il test di pulizia è poi
passato isolato, senza causa accertata. Dopo l'aggiornamento delle aspettative,
la suite core è passata con 492 test e tre ignorati usando `TMPDIR` di progetto.
Clippy inizialmente ha segnalato un `unwrap_err` superfluo in un test USB;
corretto, il controllo del core è passato.
I risultati `OperationError` nelle macro di build, configurazione, inventario,
regole parametri e immagine USB preservano ora la proiezione classificata,
inclusi segmenti segreti annidati. Alcuni tentativi intermedi di compilazione
si sono sovrapposti alle modifiche concorrenti; integrate le varianti mancanti
e aggiornate le aspettative dei test, `cargo test -p sanikey-core --tests`
è passato con 497 test unitari, tre ignorati e tutte le integrazioni core.
Clippy core con tutti i target è passato. Le altre macro e le voci non
verificate richiedono ancora revisione individuale.
Le proiezioni di configurazione e risultati build e USB riportavano alcuni
identificativi JSON senza redazione. Fixture sintetiche hanno riprodotto la
fuga; le proiezioni ora redigono le assegnazioni riconoscibili, lasciando
inalterati i dati operativi. Il test USB copre anche il percorso pubblico di
assemblaggio prima della validazione; quello build controlla le proiezioni di
persona, risultato e documento. La copia USB e la pipeline TXT sono state
corrette e verificate separatamente con fixture per identificativi e campi
testuali ordinari e contenenti assegnazioni segrete; gli output operativi non
sono stati modificati. Il successivo `cargo test -p sanikey-core --tests` è
passato con 501 test unitari, tre ignorati e tutte le integrazioni core;
Clippy core con tutti i target è passato. Non sostituiscono il gate del lotto.
Le ricevute di revisione individuale per [volume Linux](../process/verification/2026-11-29-linux-volume-individual-review.md),
[operazioni](../process/verification/2026-11-29-operation-individual-review.md)
e [GUI sintetica](../process/verification/2026-11-29-desktop-individual-review.md)
distinguono le prove collegate alle funzioni dalle revisioni ancora pendenti;
non hanno modificato il manifest né qualificato hardware o GUI nativa.
La [riconciliazione successiva](../process/verification/2026-11-29-inventory-after-secret-fixes.md)
ha archiviato 266 record invalidati dagli hash e mantenuto 16 review valide;
lo snapshot conta 4.199 voci `unreviewed`, incluse macro e closure. Non è una
percentuale di copertura. Nel confronto con gli ID generati, la ricevuta del
volume aveva stimato erroneamente tre ordinali: sono stati corretti prima di
eventuali associazioni al manifest, senza trasferire automaticamente review.
Successivamente le 13 funzioni del volume Linux sono state associate
individualmente alle sole prove sintetiche descritte nella ricevuta; gli ID
sono stati confrontati con il generatore e macro e closure non sono state
promosse. Non qualifica una USB fisica né gli interni delle dipendenze.
Una successiva verifica individuale ha collegato 47 voci [AIFA](../process/verification/2026-11-29-aifa-individual-review.md),
12 [frontend](../process/verification/2026-11-29-frontend-individual-review.md)
e due del ciclo operazioni alle rispettive prove e ai loro hash; l'inventario
corrente riporta 90 `covered` e 4.125 `unreviewed`. Tra queste ultime vi sono
1.311 closure e 1.552 invocazioni macro, oltre a funzioni, metodi e casi
speciali; includono piattaforme diverse da Linux e non sono una percentuale di
copertura. I casi esterni e le prove operative restano distinti.
La [revisione del bootstrap](../process/verification/2026-11-29-logger-bootstrap-current-ids.md)
ha inoltre registrato 15 eccezioni individuali per ricorsione del tracer,
chiusura o vincoli `const`, con ID e criteri di riapertura verificati. Dopo
questa associazione lo snapshot contiene 90 `covered`, 15 `exception` e
4.110 `unreviewed`; i conteggi restano sintattici e non sono percentuali.
Un successivo esame delle ricevute [build](../process/verification/2026-11-29-build-individual-review.md)
e [DICOM](../process/verification/2026-11-29-dicom-individual-review.md) ha
associato 36 voci con prove individuali complete; i casi con asserzioni solo
parziali restano pendenti. Lo snapshot risultante contiene 126 `covered`, 15
`exception` e 4.074 `unreviewed`, incluse macro, closure e altre piattaforme.
Una successiva fixture ha riprodotto la fuga di un'assegnazione segreta nel
`document_id` della proiezione dell'inventario; la redazione è stata corretta
e il test mirato è passato. Anche le proiezioni degli identificativi build e
immagine USB sono state corrette e provate. Inizialmente era stata segnalata
per errore l'invalidazione delle sei review build; il successivo confronto ha
confermato che gli hash del sorgente e del test coincidono con la ricevuta e
che le review restano valide. Nessun trasferimento di copertura è stato fatto.
Nel percorso Tesseract i reader ora ricevono collegamenti Trace espliciti,
con parent e rilascio verificati da processo sintetico; sono state aggiunte
span per binding PDFium e pipe. Il confine Office dichiara l'omissione degli
stream rediretti a `null`. Sono passati 11 test PDF e 10 Office, con un test
Office ignorato: [prove e limiti](verification/2026-11-29-log-pdf-workers.md).
Il successivo `cargo test -p sanikey-core --tests` è passato con 503 test
unitari, tre ignorati e tutte le integrazioni core; Clippy core con tutti i
target è passato. Non sostituiscono il gate completo del lotto.
La [successiva verifica dell'inventario](../process/verification/2026-11-29-inventory-after-pdf-workers.md)
è passata: nessun record attivo risultava obsoleto e l'archivio è rimasto
invariato. Lo snapshot registra 4.241 voci, di cui 126 `covered`, 15
`exception` e 4.100 `unreviewed`; non rappresentano una percentuale.

Una build sintetica ai quattro livelli ha mantenuto database byte-identici e
non ha registrato due marker segreti controllati anche negli array JSON di
byte; il test CLI ripetibile copre questa fixture, non tutti i dati. Una
successiva revisione ha riprodotto la fuga di un valore con chiave di query
URL percent-encoded: la redazione centrale ora la classifica dopo decodifica
mirata e la riproduzione CLI→core non mostra più il marker. La
[ricevuta](verification/2026-11-29-log-url-userinfo.md) descrive i limiti.
Il confine rsync registra argv ed esito del processo, inclusi cancellazione e
codici/segnali; un batch con eseguibile sintetico verifica successo, errore,
annullamento e isolamento di Eventi. La [ricevuta](verification/2026-11-29-log-rsync-boundary.md)
non qualifica rsync reale o USB fisica.

## Quarto lotto funzionale Linux — 2026-11-29

Commit funzionale: `7aae6e2`.

`scan-documents --verbose` visualizza la data nel formato italiano e il
percorso relativo alla radice dei documenti, come nel sorgente Python fissato;
il fallback usa il percorso completo. `cargo test -p sanikey-cli` è passato
(47 test). Non è un confronto esaustivo di tutte le opzioni CLI.
`cargo test -p sanikey-core --lib observation_imports::tests` è passato
(25 test), inclusi fonte modificata, output Python, conflitti e conservazione
dei metadati curati. Due test mirati su invalidazione e merge sono passati
anche separatamente con Rust 1.99.1. La compatibilità delle osservazioni nel
verso Rust verso Python non è richiesta dal manutentore.

La [procedura GUI e USB Linux](verification/2026-11-29-procedura-gui-usb-linux.md)
è pronta per l'operatore: le prove native e fisiche **non sono state eseguite**.
Una copia temporanea della fixture ha completato importazione e build tramite
CLI; un primo tentativo di importazione con il percorso di configurazione
come argomento posizionale è fallito, poi corretto usando `-c`. Questa prova
non qualifica la GUI né la USB. Le eccezioni G2 su NaN e ordine USB sono
riportate anche nella matrice di parità. Restano i limiti della ricevuta del
28 novembre e le qualifiche non Linux sospese.

Il primo `cargo xtask check` si è fermato al controllo di pubblicabilità per
percorsi personali assoluti nella procedura; sostituiti con percorsi nella
home, `python3 scripts/check_publishable.py` è passato. La riesecuzione di
`cargo xtask check` con Rust 1.99.1 è passata: 450 test core, tre ignorati,
47 CLI, 73 desktop e gli altri controlli previsti dal gate.

Il prossimo lotto riguarda il piano trace: l'inventario corrente rifiuta ID
obsoleti dopo le modifiche ai sorgenti e richiede riconciliazione senza
attribuire automaticamente copertura alle nuove versioni.

## Verifiche Linux successive — 2026-11-28

Il frontend offline ha superato un test Chrome host su dati sintetici; un
documento DOC legacy sintetico ha prodotto lo stesso testo nelle build Python e
Rust. Il riepilogo CLI DICOM coincide con Python sulla fixture descritta nella
[ricevuta](verification/2026-11-28-linux-parity-comparison.md). L'importazione
osservazioni è stata allineata per la rappresentazione testuale di numeri e
booleani XLSX e per casi di virgolette CSV. La GUI invalida la precedente
conferma USB all'avvio di una nuova build. La verifica fisica USB e la prova
interattiva nativa della GUI restano aperte.
Il primo gate si è fermato su rilievi Clippy della CLI; corretti i rilievi,
`cargo xtask check` con Rust 1.98.1 è passato (450 test core passati e tre
ignorati, 46 CLI, 73 desktop; ulteriori test e doctest del workspace passati).

## Ripresa Linux — 2026-11-28

La CLI riporta i contatori di staging della baseline ed espone una revisione
AIFA interattiva con selezione, ricerca manuale, esclusione e uscita senza
salvare le modifiche pendenti. Il ciclo di selezione e uscita è stato provato
su pseudo-terminale con candidati e verifica FI/RCP sintetici; non qualifica
un'interazione reale con il servizio. L'interfaccia testuale non riproduce la
navigazione a frecce della schermata Python.

L'estrazione diretta copre HTML, Office, fogli di calcolo e inventari di
archivi. I confronti sintetici e i formati ancora da qualificare sono
documentati nella [ricevuta](verification/2026-11-28-linux-parity-comparison.md).
Python continua a ignorare gli output di osservazioni creati nel layout Rust
isolato: questo layout preserva le serie e i punti curati, ma non è
interoperabile nel verso Rust verso Python. La qualifica della GUI nativa,
della USB fisica e il completamento del trace restano da eseguire.

Con Rust 1.98.1, `cargo xtask check` è passato. L'audit Codira dopo
indicizzazione non ha rilevato documentazione mancante nei 267 file supportati;
12 asset non dispongono di analyzer. La cache di estrazione è invalidata
selettivamente per i formati modificati, preservando le entry PDF/OCR.

## Lotto Linux del 2026-11-28

La GUI mostra e consente di selezionare contemporaneamente i candidati AIFA
esatti e quelli da rivedere, con conferma esplicita. Sono stati ampliati i
comandi CLI, il caricamento delle osservazioni importate dalla baseline, la
generazione di DICOMDIR e le strategie di copia USB. La ricevuta di
[confronto Linux](verification/2026-11-28-linux-parity-comparison.md) riporta
prove, differenze residue e limiti: non è una dichiarazione di parità completa.
I test sintetici includono confronto diretto con Python e lettura indipendente
dei media DICOM; una ricerca AIFA reale ha coperto un solo campione. Non era
disponibile una USB fisica e manca la prova interattiva nativa della GUI.
Con la toolchain Rust 1.98.1, `cargo xtask check` è passato, inclusi test,
Clippy, documentazione e controllo dei contenuti pubblicabili; tre test core
sono stati ignorati dalla suite ordinaria. Il test separato che usa `rsync`
installato è stato eseguito esplicitamente con esito positivo.
Codira, dopo l'indicizzazione anche dei nuovi file e un aggiornamento
documentale in batch, non ha segnalato documentazione mancante nei 265 file
supportati; questa copertura non include i tipi di file non supportati.

Restano da completare le differenze CLI e di estrazione elencate nella
ricevuta, le verifiche su frontend e supporto fisico, e il sistema di trace.
Decisioni G2 approvate dal manutentore il 2026-11-28: Rust rifiuta
`background_opacity = NaN`, pur essendo accettato dalla baseline; nella
strategia USB `python`, Rust copia e verifica i file prima di eliminare gli
obsoleti, anziché svuotare prima la destinazione come Python. In caso di
errore o annullamento la destinazione può contenere file vecchi e nuovi: la
copia non è atomica. Queste sono eccezioni deliberate alla compatibilità
stretta, non equivalenze con Python. Il lavoro prosegue in lotti sostanziali:
al massimo quattro commit per la parità Linux e uno successivo per completare
il trace.

## Stato della preparazione

Data: 2026-10-26. Il piano è approvato con la modifica preliminare P01.
La sessione di bootstrap si è fermata dopo repository e documentazione;
l'implementazione approvata è ripresa in seguito con P03.01.

Baseline Python: `fdad1d93e56496cc6cb9933b3089729175d5b5b3`.
Stato Rust: P08.01, P08.02, P08.03, P09.01, P09.02, P09.03, P09.04, P10.01 e P10.02 completate. P08.03 ha
portato ricerca, classificazione, conferma e persistenza esplicite, download in
coppia con diagnostiche e lookup filesystem-only dei PDF locali; P09.02 collega
FI/RCP locali ed URL AIFA agli export. Ricevute P08.03:
[ricerca](verification/2026-10-28-aifa-search.md),
[persistenza](verification/2026-10-28-aifa-persistence.md),
[download](verification/2026-10-28-aifa-download.md),
[uso offline](verification/2026-10-28-aifa-offline.md). La capability AIFA resta
pending per la qualifica del servizio reale. P08.02a-i: discovery,
layout tabellari, caricamento/applicazione regole, punti, serie e report); importazioni osservazioni implementate e
verificate con fixture sintetiche Linux. Staging contenitori, catalogazione DICOM,
media e anteprime sono implementati e verificati con fixture sintetiche Linux. Le
capability containers e DICOM restano pending per media mancanti/non standard,
integrazione frontend e qualifica di codec, viewer e Windows/macOS. P09.03 ha
portato il generatore offline e i suoi asset, con test Chromium `file://` su
Linux. P09.04 ha aggiunto build core complete e incrementali per singoli e
multi-persona, cache derivata, report e ripresa dopo un errore parziale; la
baseline Python `tests/test_build.py` passa 25/25 e il gate Rust/documentale
passa. I comandi CLI di build restano da collegare. P10.01 ha aggiunto la
sincronizzazione portabile di un'immagine esistente, con controllo del
manifest, riuso SHA-256, rimozione obsoleti, progresso e ripresa. Export USB
completo resta pending; gli adattatori Windows/macOS sono implementati, ma
attendono la compilazione e qualifica runtime sui rispettivi sistemi. La suite Python
`tests/test_usb.py` passa 20/20 con uno skip; il gate Rust/documentale passa.
P10.02 aggiunge l'adattatore Linux read-only per spazio, mount, UUID ed exFAT;
nessun supporto USB fisico è stato qualificato. P10.03 ha implementato
l'adattatore Windows con Volume GUID approvato il 2026-11-03; la scheda resta
aperta perché il target Windows non è installato e manca una VM/host Windows.
Il 2026-11-03 il manutentore ha chiesto di completare prima le verifiche
disponibili su Linux e fare i test Windows solo dopo; la sequenza non dichiara
superate le qualifiche Windows o macOS.
Stato GUI: G1 approvato il 2026-10-27 per egui/eframe 0.37.0; P11.01–P11.02
implementano importazione profilo, selezione session-only, preflight,
revisione duplicati, build su thread, progressione tra persone, annullamento
ai confini di persona e ripresa incrementale. P11.03 collega l'export; la
qualifica manuale resta pendente perché l'ambiente non espone compositor o
display.

| Scheda | Stato | Evidenza |
| --- | --- | --- |
| P01.01 | completata | Commit preliminare con tutti i dodici file; working tree pulito |
| P00.01 | completata | Destinazione locale disponibile; GitHub 404 e account marco0560 verificati |
| P00.02 | completata | 53 schede; TOML, link locali, grafo e invarianti verificati |
| P01.02 | completata | Manifest e ricevuta confrontati con lo SHA reale |
| P00.03 | completata | Repository pubblico creato; primo commit pubblicato e SHA remoto verificato |
| P01.03 | completata | 2026-10-26; checkout isolato sul commit fissato, sync locked e gate exit 0; fetch remoto diretto dello SHA riuscito; commit `cb5d088`; [ricevuta](verification/2026-10-26-python-clean-checkout.md) |
| P02.01 | completata | 2026-10-26; inventario di 20 capability, CLI, formati, persistenza, default, errori e ADR; TOML/link/diff check superati; nessuna ambiguità materiale; commit `d70e743`; [ricevuta](verification/2026-10-26-contract-inventory.md) |
| P02.02 | completata | 2026-10-26; 17 fixture sintetici con hash, 11 generatori/adattatori referenziati con hash; baseline positiva e due negativi eseguiti; expected normalizzati; commit `b1bf5c0`; [ricevuta](verification/2026-10-26-synthetic-corpus.md) |
| P02.03 | completata | 2026-10-28; comparatori per originali, SQLite, JSON, testo e frontend; 8 test xtask, mutazione JSON exit 1, gate Rust/documentale, Codira e smoke comparatori exit 0 su Linux; commit `b59cae1`, refactoring Codira `a7012e2`, docstring audit `7e1d174`; [ricevuta](verification/2026-10-28-comparators.md) |
| P03.01 | completata | 2026-10-26; workspace di tre crate, toolchain 1.98.1, CLI info/versione, xtask e doctest; build, Clippy, rustdoc, unit test e doctest superati; commit `597bdf7`; [ricevuta](verification/2026-10-26-rust-foundation.md) |
| P03.02 | completata | 2026-10-26; errori codificati, eventi ordinati, progresso e annullamento cooperativo; info passa dal runner; 9 unit test, doctest, Clippy e rustdoc superati; commit `1ed6545`; [ricevuta](verification/2026-10-26-operation-contract.md) |
| P03.03 | completata | 2026-10-26; `cargo xtask check` exit 0; run 40404493580 completato su Ubuntu/Windows/macOS; commit `6a671e1`; [ricevuta](verification/2026-10-26-rust-gate-ci.md) |
| P03.04 | completata | 2026-10-26; installazione CLI release fuori checkout, `PATH` vuoto senza Git/Python; info/versione exit 0, comando sconosciuto exit 2; ELF 474.392 byte con linkage dinamico Linux registrato; commit `4b25bc0`; [ricevuta](verification/2026-10-26-cli-minimum-linux.md) |
| P04.01 | completata | 2026-10-26; PyMuPDF baseline e `lopdf 0.40.0` concordano sulla fixture PDF digitale; OCRmyPDF su fixture solo immagine restituisce il testo atteso; gate e limiti Linux registrati; commit `e8b1db8`; [ricevuta](verification/2026-10-26-pdf-ocr-feasibility.md) |
| P04.02 | completata | 2026-10-26; 12 test baseline e XLSX separato superati; conversioni Office e prototipi Calamine/ZIP/7z su fixture sintetiche; gate Rust e pubblicabilità exit 0; commit `d49d05b`; [ricevuta](verification/2026-10-26-office-container-feasibility.md) |
| P04.03 | completata | 2026-10-26; suite baseline DICOM 20/20; baseline e DICOM-rs decodificano tre sintassi sintetiche; media DICOMDIR e preservazione byte verificate; gate completo superato; scrittura DICOMDIR Rust non ancora prototipata; commit `ccc4a20`; [ricevuta](verification/2026-10-26-dicom-codec-feasibility.md) |
| P04.04 | completata con limiti | 2026-10-26; suite USB baseline 20 passed, 1 skipped; lettura Linux di mount, filesystem e spazio su directory `.Temp`; Win/macOS documentati ma non provati; la semantica `usb_uuid` è stata poi risolta da G2, gli adattatori multiOS restano da qualificare; commit `32a5e45`; [ricevuta](verification/2026-10-26-volume-identity-feasibility.md) |
| P04.05 | completata | 2026-10-26; candidati fissati a egui/eframe 0.37.0 e Slint 1.18.1; protocollo identico per P04.06; desktop resta pending e G1 non deciso; gate `cargo xtask check` superato; commit `02b2fc1`; [ricevuta](verification/2026-10-26-gui-toolkit-candidates.md) |
| P04.06 | completata; G1 approvato | 2026-10-26; prototipi egui e Slint con eventi sintetici condivisi; check, test, Clippy e build release superati su Linux; binari 29.263.024/30.923.256 byte e grafo normale 366/443 nodi; gate `cargo xtask check` superato; accessibilità manuale, DPI, dialoghi e Windows/macOS non provati; commit `96ddfab`; approvazione egui/eframe 0.37.0 il 2026-10-27; [ricevuta](verification/2026-10-26-gui-toolkit-prototypes.md), [ADR](../decisions/0002-confronto-toolkit-gui.md) |
| P05.01 | completata | 2026-10-28; parser TOML e validazione account con 22 corrispondenze dirette ai test baseline, ulteriori casi per chiavi chiuse e conflitti UUID; gate `cargo xtask check`, hook di commit e Codira index/cov/audit superati su Linux; Codira ha richiesto moduli più piccoli dopo SIGSEGV sui file grandi; commit `d783429`; la capability `configuration` resta pending fino a P05.03; [ricevuta](verification/2026-10-28-configuration.md) |
| P05.02 | completata | 2026-10-28; modelli e loader metadata con validazione atomica; preflight privacy filesystem-only e guardia Git dev-only; originali invariati su fixture sintetica; `cargo xtask check`, hook di commit e Codira index/cov/audit superati su Linux; capability `metadata` e `privacy` implementate ma non ancora verificate; commit `da07e04`; [ricevuta](verification/2026-10-28-metadata-privacy.md) |
| P05.03 | completata | 2026-10-28; importazione account legacy da percorso assoluto; copia TOML byte-per-byte in nuova destinazione sotto la stessa base, con no-overwrite, riapertura e verifica semantica; test con cwd cambiata, spazi, Unicode e riferimenti relativi; gate `cargo xtask check` e hook superati su Linux; Codira coverage completa, audit exit 0 con quattro rilievi rustdoc preesistenti fuori ambito; Windows/macOS non provati; capability `configuration` implementata, non ancora verificata multipiattaforma; commit `fbe1f33` e documentazione test `f3f5684`; [ricevuta](verification/2026-10-28-account-profiles.md) |
| P06.01 | completata | 2026-10-28; inventario canonico, categorie, filtri include/exclude, SHA-256 e duplicati; corpus sintetico coincide con baseline e originali invariati; `cargo xtask check`, Codira index/cov/audit e hook pre-commit superati su Linux; Codira audit exit 0 con quattro rilievi rustdoc preesistenti; primo hook rileva lockfile obsoleti nei workspace GUI isolati, aggiornati offline e poi validati; Windows/macOS non provati; capability `inventory` implementata, non ancora verificata multipiattaforma; commit `913284d`; [ricevuta](verification/2026-10-28-inventory.md) |
| P06.02 | completata | 2026-10-28; pipeline `.txt` con lettura compatibile con baseline, metadati documento, SQLite/FTS5, JSON, pagina offline e originali linkati; corpus expected, FTS, link e byte originali verificati; `cargo xtask check`, pubblicabilità, hook e test dei tre workspace GUI superati su Linux; Codira index non disponibile per SIGBUS/BrokenProcessPool/SIGSEGV anche con output pulito; capability complete `sqlite`, `exports` e `frontend` restano pending; commit `471d54e`; [ricevuta](verification/2026-10-28-txt-pipeline.md) |
| P06.03 | completata | 2026-10-28; export TXT su directory simulata con manifest/checksum, link verificati, due manifest byte-identici e mutazione rilevata; originali immutati; `cargo xtask check`, pubblicabilità, hook, 66 test core e prototipi GUI superati su Linux; nessun target fisico; capability USB completa pending; commit `f238bf7`; [ricevuta](verification/2026-10-28-simulated-export.md) |
| P07.01 | completata; parità PDF pending | 2026-10-28; estrazione PDF digitale con `lopdf 0.40.0`, warning e intervalli Unicode per pagina; testo verificato in JSON, FTS5 e HTML, copie originali identiche; PDF malformato e senza testo verificati senza OCR; `cargo xtask check`, hook e tre workspace GUI superati su Linux; OCR e qualifica multipiattaforma restano pending; commit `c2b2f2f`; [ricevuta](verification/2026-10-28-pdf-digital.md) |
| P07.02 | completata; parità PDF pending | 2026-10-28; OCR PDF via PDFium e Tesseract, soglia baseline, forzatura su scansioni e glossario; OCR sintetico, fallback digitale, errori e provenienza verificati; `cargo xtask check` exit 0; pre-commit superato con 73 test core e i tre workspace GUI; Windows/macOS e distribuzione nativa pending; commit `a4e15a5`; [ricevuta](verification/2026-10-28-pdf-ocr.md) |
| P07.03 | completata; parità frontend/export pending | 2026-10-28; consultazione PDF, TXT, Markdown, HTML, JPEG e PNG; copie byte-identiche e href verificati; immagini con testo/warning vuoti e test passato con PDFium/Tesseract non disponibili; `cargo xtask check` exit 0 dopo correzione fmt; hook pre-commit superato (74 core, 8 xtask, 1 protocollo GUI; test egui/Slint e formattazione superati); browser e Windows/macOS non qualificati; commit `a82e47c`; [ricevuta](verification/2026-10-28-simple-consultation.md) |
| P07.04 | completata; parità Office pending | 2026-10-28; Pandoc per DOCX/ODT/RTF, LibreOffice per DOC e fogli; originali conservati/linkati, PDF derivati verificati; conversione reale RTF e DOCX, warning DOCX corrotto, assenza convertitore e timeout verificati; `cargo xtask check` exit 0 (82 core, 1 ignored, 8 xtask, 3 CLI, doctest); hook superati (82 core, 1 ignored, 8 xtask, 3 CLI, GUI); XLSB/XLSM, browser e Windows/macOS pending; commit `e2e9586`; [ricevuta](verification/2026-10-28-office-conversion.md) |
| P07.05 | completata; parità containers pending | 2026-10-28; staging confinato, manifest v1, filtri, ricorsione e deduplica; ZIP Stored/DEFLATE/BZIP2/LZMA, 7z, RAR e TAR.XZ provati; fixture `.iso` con payload 7z per il flusso disco, ISO/IMG reali pending; baseline `tests/test_containers.py` 20/20; `cargo xtask check` exit 0 (96 core, 1 ignored, 8 xtask, 3 CLI, doctest); pre-commit e GUI superati dopo aggiornamento offline dei lockfile isolati; Codira index SIGSEGV; commit `13ac794`, lockfile GUI `a8d287c`; [ricevuta](verification/2026-10-28-container-staging.md) |
| P07.06 | completata; parità DICOM pending | 2026-10-28; baseline `tests/test_dicom.py` 20/20; catalogo Rust raggruppa UID, legge DICOMDIR, coalesca record e conserva provenienza staged/danneggiata; 5 test DICOM, `cargo xtask check` exit 0 (101 core, 1 ignored, 8 xtask, 3 CLI, doctest, pubblicabilità, rustdoc); pre-commit e tre GUI superati; Codira index SIGSEGV; commit `418baa3`; [ricevuta](verification/2026-10-28-dicom-catalog.md) |
| P07.07 | completata; parità DICOM pending | 2026-10-28; baseline DICOM 20/20; media conserva istanze byte-identiche, DICOMDIR valido e viewer HTML relativo senza launcher nativi; anteprima 2×2 decodificata, errore isolato e originali integri; 11 test DICOM, `cargo xtask check` exit 0 (107 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 221 file, rustdoc); Codira index SIGSEGV; pre-commit e tre GUI superati; commit `7d24597`; [ricevuta](verification/2026-10-28-dicom-media.md) |
| P08.01 | completata; parità osservazioni pending | 2026-10-28; baseline fissata 7/7; Rust 8 test inclusi CSV, XLSX sintetico, layout matrice, estrazioni multiple, staleness e protezione metadati curati; `cargo xtask check` exit 0 (115 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest); hook pre-commit superato con i tre prototipi GUI; lockfile GUI aggiornati per le nuove dipendenze core; commit funzionale `bda9293`; [ricevuta](verification/2026-10-28-observation-imports.md) |
| P08.02 | completata | 2026-10-28; P08.02a: candidati per righe generiche, baseline mirata 6/6, Rust 7 test e Clippy superati, commit `6c11b88`; P08.02b: celle verticali e layout unità/intervallo/valore, riga `valore` annotata, baseline 7/7, Rust 12 test mirati e Clippy superati; commit `51c0900`; P08.02c: loader TOML, alias, override paziente, digest compatibile con baseline (`853a7b…`) e numeri configurati `Decimal`; 3 test Rust e Clippy superati; `cargo xtask check` exit 0 (130 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità, rustdoc); hook pre-commit superato con i tre prototipi GUI; commit `d18e7b2`, correzione Decimal `03821b1`; P08.02d: decisioni esplicite per sinonimi, campione, formato numerico, qualificatore, data, categoria, contesto e corrispondenze multiple; baseline `tests/test_parameter_rules.py` 7/7, Rust mirato 6/6, Clippy e formattazione superati; `cargo xtask check` exit 0 (133 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 230 file, rustdoc); hook pre-commit superato con 133 core e i tre prototipi GUI; commit funzionale `ba88e05`; P08.02e: commit funzionale `e89cb86`; politiche unità, conversioni affini `Decimal`, limiti post-conversione e serie/punti con provenienza; baseline 7/7, Rust mirato 8/8, Clippy e formattazione superati; `cargo xtask check` exit 0 (135 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 232 file, rustdoc); P08.02f: report candidati, TOML disabilitato di proposta, JSON candidati/slice e export JavaScript statico; baseline `tests/test_parameter_reports.py` 1/1, Rust mirato 2/2, Clippy e formattazione superati; gate `cargo xtask check` exit 0 (137 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 235 file, rustdoc); hook pre-commit superato con 137 core e i tre prototipi GUI; commit funzionale `8eda1f6`; P08.02g: report JSON/testo di accettati e rifiutati con dettagli di provenienza e diagnostiche aggiuntive; baseline build 1/1, Rust mirato 3/3, Clippy e formattazione superati; `cargo xtask check` exit 0 (138 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 236 file, rustdoc); hook pre-commit superato con 138 core e i tre prototipi GUI; commit funzionale `1778faa`; P08.02h: regex strette per peso e pressione, provenienza delle osservazioni, rifiuti out-of-range e merge con precedenza curated same-day; baseline `tests/test_vital_signs.py` 2/2, Rust mirato 4/4, Clippy e formattazione superati; `cargo xtask check` exit 0 (142 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 238 file, rustdoc); hook pre-commit superato con 142 core e i tre prototipi GUI; commit funzionale `bd340e1`; P08.02i: celle annotate per descrizioni “valore in massa/percentuale” dell'emoglobina glicata, con preferenza deterministica per la misura in massa; baseline `tests/test_parameter_slices.py` 14/14, Rust mirato 13/13, Clippy e formattazione superati; `cargo xtask check` exit 0 (143 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 240 file, rustdoc); hook pre-commit superato con 143 core e i tre prototipi GUI; commit funzionale `933c9d6`; ricevute: [P08.02a](verification/2026-10-28-parameter-candidates-lines.md), [P08.02b](verification/2026-10-28-parameter-table-layouts.md), [P08.02c](verification/2026-10-28-parameter-rules-load.md), [P08.02d](verification/2026-10-28-parameter-rule-decisions.md), [P08.02e](verification/2026-10-28-parameter-rules-build.md), [P08.02f](verification/2026-10-28-parameter-reports.md), [P08.02g](verification/2026-10-28-parameter-rejections.md), [P08.02h](verification/2026-10-28-vital-signs.md), [P08.02i](verification/2026-10-28-parameter-value-descriptions.md).

| P08.03 | completata; capability AIFA pending | P08.03a: client HTTP AIFA `ureq 2.12.1`/TLS rustls, ricerca e classificazione; fixture sintetiche, baseline `tests/test_leaflets.py` 12/12, Rust 6/6, gate (149 core), hook superato; commit `2afbe8d`. P08.03b: conferma esplicita, fingerprint e writer TOML ricaricabile; baseline 12/12, Rust 8/8, gate (151 core), hook superato; commit `6f8752c`, doc `83cbbbc`. P08.03c: download FI/RCP in coppia, validazione firma, errori e cache; baseline 12/12, Rust 11/11, gate (154 core), hook superato; nessuna richiesta reale; commit `ac5c03d`, doc `bfb1ace`. P08.03d: percorsi filesystem-only dei PDF locali e fallback vuoto se assenti; baseline export 8/8, Rust AIFA 12/12, gate (155 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 245 file, rustdoc); hook superato; commit `973023e`. P09.02 collega FI/RCP e URL AIFA negli export; la qualifica del servizio reale resta pending. [ricevuta ricerca](verification/2026-10-28-aifa-search.md), [ricevuta persistenza](verification/2026-10-28-aifa-persistence.md), [ricevuta download](verification/2026-10-28-aifa-download.md), [ricevuta uso offline](verification/2026-10-28-aifa-offline.md) |
| P09.01 | completata; capability SQLite implemented | Baseline `tests/test_database.py` 4/4; builder Rust con schema equivalente, FTS5, 12 tabelle, metadati clinici, provenienza, DICOM e sostituzione transazionale; test mirati 2/2, confronto SQLite cross-language exit 0 su fixture sintetica (`Blood`, `hemoglobin`); `cargo xtask check` exit 0 (157 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 248 file, rustdoc); primo gate fallito per Clippy `cloned_ref_to_slice_refs`, corretto e gate ripetuto con successo; commit `ec0b1e4`; [ricevuta](verification/2026-10-28-sqlite-database.md) |
| P09.02 | completata; capability exports implemented | Baseline fissata `fdad1d9` 8/8; Rust export 10/10; confronto frontend cross-language exit 0 con Markdown, raw HTML, link sicuri/non sicuri, data image, FI/RCP, AIFA, DICOM e dati clinici; `cargo xtask check` exit 0 (167 core, 1 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 252 file, rustdoc); hook superati; Codira index exit 0; commit `28b53ca`, `fe8f578`, `5d75ac8`, `69d8ba7`; [checkpoint](verification/2026-10-28-exports-checkpoint.md) |
| P09.03 | completata; capability frontend implemented | Asset statici fissati agli hash della baseline Python; generazione offline, escape HTML, USB info, sfondo e licenza coperti da test Rust; Chromium 151.0.7922.34 Linux ha aperto index e grafico esteso da `file://` con ricerca, link documenti, valori mancanti, polso/asse secondario, intervallo vuoto, filtri senza dati e smontaggio; `cargo xtask check` exit 0 (171 core, 2 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 268 file, rustdoc); hook pre-commit superati; commit `9f580da`; [ricevuta](verification/2026-11-03-offline-frontend.md) |
| P09.04 | completata; API core implemented | Build singola e multi-persona, cache identità SHA-256, modalità full/incremental/validation, report, duplicati, preflight iniziale e ripresa dopo errore; test baseline Python 25/25; `cargo xtask check` exit 0 (177 core, 2 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 270 file, rustdoc); hook commit funzionale superato con i tre prototipi GUI; i comandi CLI di build restano da collegare; commit funzionale `b88d3bc`; [ricevuta](verification/2026-11-03-build-cache.md) |
| P10.01 | completata; capability USB ancora pending | `usb_copy::mirror_directory` sincronizza immagini esistenti senza rsync, riusa file SHA-256 invariati, rimuove obsoleti dopo copie verificate, rifiuta overlap, link e collisioni, emette progresso e si può rieseguire dopo errori; baseline `tests/test_usb.py` 20 passed, 1 skipped; `cargo xtask check` exit 0 (182 core, 2 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 273 file, rustdoc); hook pre-commit superato con tre prototipi GUI; assemblaggio dell'immagine, validazione completa e adattatori volume restano pending; commit funzionale `4e3127e`; [ricevuta](verification/2026-11-03-portable-usb-copy.md) |
| P10.02 | completata; qualifica USB pending | Adattatore Linux read-only con `rustix::statvfs` e `findmnt`; 7 test mirati passano, fixture sintetiche per policy UUID/filesystem/spazio e lettura metadata sul filesystem checkout; i tre lockfile GUI aggiornati e `cargo check --locked` passati; `cargo xtask check` exit 0 (189 core, 2 ignored, 8 xtask, 3 CLI, 2 doctest, pubblicabilità 276 file, rustdoc); hook pre-commit superati con workspace e tre prototipi GUI; nessuna USB fisica; commit funzionale `ccdadba`; [ricevuta](verification/2026-11-03-linux-volume-adapter.md) |
| P10.03 | implementazione presente; qualificazione Windows pending | Aggiunto crate Win32 con FFI isolato e validator core; GUID globale/per-persona, mismatch, exFAT e spazio hanno 3 test sintetici Linux; conversione UTF-16 1 test; Codira index e gate `cargo xtask check` passano (192 core, 2 ignored, 8 xtask, 3 CLI, 1 crate Windows, 2 doctest, pubblicabilità 281 file); hook pre-commit superati con i tre prototipi GUI; target check Windows non disponibile (`can't find crate for core`), nessun runtime Windows/VM; scheda non completata; commit funzionale `12d8f27`; [ricevuta](verification/2026-11-03-windows-volume-adapter.md) |
| P10.04 | implementazione presente; qualificazione macOS pending | Crate `sanikey-macos-volume` isola `statfs`, usa `diskutil info -plist` per VolumeUUID e mantiene esplicito il caso senza UUID; test sintetici: 2 parser + 4 policy; `cargo xtask check` exit 0 (196 core, 2 ignored, 8 xtask, 3 CLI, 2 crate volume, 2 doctest, pubblicabilità 286 file); tre prototipi GUI controllati e lockfile aggiornati; Codira index 1 indicizzato, 219 riusati, 0 errori; target Apple non installato (`can't find crate for core`), nessun runtime macOS; [ricevuta](verification/2026-11-03-macos-volume-adapter.md) |
| P10.05 | sottoinsieme TXT implementato; parità USB e prove fisiche pending | `mirror_validated_txt_image` valida sorgente e target con manifest/checksum/link; flusso Linux esegue preflight e confronto mount/filesystem/UUID dopo copia; 8 test `usb_copy` superati, incluso target tamper repair e sorgente invalida senza scritture; `cargo xtask check` exit 0 (199 core, 2 ignored, 8 xtask, 3 CLI, 2 crate macOS-volume, 1 Windows-volume, 2 doctest, pubblicabilità 287 file, rustdoc); Codira 4 indicizzati, 220 riusati, 0 errori; nessun hardware; baseline Python solo letta; [ricevuta](verification/2026-11-03-usb-validated-copy.md) |
| P11.01 | implementata su Linux; prova grafica e altri OS pending | `sanikey-desktop` usa egui/eframe 0.37.0 e `rfd` già usato dal prototipo; importa `AccountsProfile` nel core, abilita selezione persone e cartelle per sessione senza modificare il profilo; Ctrl+O, label accessibili e stati profilo/persona invalidi; test sintetici import valido e TOML invalido 2/2; `cargo xtask check` superato (199 core, 2 ignored, 3 CLI, 2 desktop, 1 Windows-volume, 2 macOS-volume, 8 xtask, 2 doctest, pubblicabilità 290 file, rustdoc); Codira 2 indicizzati, 223 riusati, 0 errori; avvio GUI non possibile nell'ambiente: Wayland senza compositor, X11 senza display; [ricevuta](verification/2026-11-03-desktop-profile-ui.md) |
| P11.02 | implementata su Linux; interazione grafica manuale pending | Preflight core per privacy/metadati e scansione duplicati con revisione esplicita; build core per persona su thread, progresso indeterminato durante la persona e contatore tra persone, annullamento al confine della persona e rerun incrementale; 9 test desktop; `cargo xtask check` exit 0 (199 core, 2 ignored, 3 CLI, 9 desktop, 1 Windows-volume, 2 macOS-volume, 8 xtask, 2 doctest, pubblicabilità 291 file, rustdoc); Codira 1 indicizzato, 226 riusati, 0 fallimenti, nessun rilievo desktop; [ricevuta](verification/2026-11-03-desktop-build-flow.md) |
| P11.03 | implementata su Linux; prova grafica, USB fisica e parità completa pending | Immagine USB multi-persona con manifest, SHA-256, link e file-tree validati; UI desktop collega build, volume Linux, conferma e report della cartella dedicata `SaniKey`; test sintetici core 203 totali (2 ignorati), desktop 9, USB immagine 2, copia 8; `cargo xtask check` exit 0, pubblicabilità 294 file, rustdoc; Codira 3 indicizzati, 225 riusati, 0 fallimenti; volume sintetico verificato, nessuna USB fisica; avvio Plasma host riuscito per 6 s, interazione GUI non eseguita; [ricevuta](verification/2026-11-03-desktop-usb-flow.md) |
| P11.04 | qualifica Linux headless parziale; prove native interattive e altre piattaforme pending | GUI Plasma avviata e ridimensionata a 460×360; rilevato taglio del pulsante profilo e corretto il layout; avvisi adattati al tema per contrasto; test headless egui verifica Tab/Shift+Tab verso controlli distinti, temi, scaling, viewport stretto senza clip, tree AccessKit e click preflight; due avvii nativi isolati sul desktop 4 hanno mantenuto attivi i desktop utente; KWin ha negato la cattura mirata e l'AT-SPI non ha elencato la finestra inattiva, esito inconclusivo; test mirato focus superato (1/1); gate completo exit 0 al commit `30d111a`; screen reader, input fisico, Windows/macOS e USB fisica pending; [ricevuta](verification/2026-11-03-desktop-usability-linux.md) |

Le schede non registrate sopra sono da eseguire; l'indice completo è in
[tasks/README.md](tasks/README.md). La parità per capability è mantenuta in
[parity.toml](parity.toml); lo stato `implemented` richiede ancora verifiche
sui sistemi non provati prima di dichiarare la parità completa.

## Risultati del campione

- Gate Python: exit 0, 359 passed, 1 skipped, copertura complessiva 92%.
- Documentazione MkDocs strict: exit 0.
- Hook pre-commit e commit-msg: superati.
- Nessuna prova USB fisica e nessuna qualifica Python Windows/macOS.
- Nessuna push del Python effettuata.
- Dettagli e limiti nella [ricevuta](verification/2026-10-26-python-baseline.md).

## Recuperabilità remota della baseline

P01.03 ha verificato il fetch diretto dello SHA dal repository Python remoto.
La baseline è recuperabile senza pubblicare una nuova ref. La CI remota potrà
usare il commit esistente; ogni push futuro del Python resta soggetto ad
autorizzazione specifica.

## Checkpoint

| Checkpoint | Stato |
| --- | --- |
| G1 — toolkit GUI | Approvato il 2026-10-27: egui/eframe 0.37.0; [ADR](../decisions/0002-confronto-toolkit-gui.md) |
| G2 — cambiamenti materiali | Approvato il 2026-10-28: `usb_uuid` identifica filesystem/volume secondo la baseline, non un ID di deploy; eventuale `deployment_id` resta distinto. Approvato anche `pulldown-cmark 0.13.5` per CommonMark in P09.02. Adattatori USB e qualifica multiOS restano da fare; [ADR-0003](../decisions/0003-identita-usb.md), [P04.04](verification/2026-10-26-volume-identity-feasibility.md), [P09.02](verification/2026-10-28-exports-checkpoint.md) |
| G3 — transizione operativa | Non raggiunto |
| G4 — phase-out Python | Non raggiunto |

## Prossima sessione

Lavoro in corso sul [piano log multilivello](../process/piano-log-multilivello.md):
GUI, CLI, core e adattatori usano sessioni correlate e livelli attivati
esplicitamente. La diagnostica acquisisce il testo della presentazione; il testo
non classificabile è registrabile come privato, mentre i segreti identificati
sono esclusi. Una password inserita in un campo generico non è distinguibile
con certezza da altri dati. Le fixture sintetiche verificano anche redazione,
propagazione tra thread, chiusura e segnalazione di registrazione incompleta.

Il log dichiara la copertura incompleta e segnala omissioni ai confini non
osservabili. `cargo xtask log-inventory` produce un inventario sintattico con
hash sorgente; macro, codice generato e condizioni di piattaforma richiedono
verifiche separate. L'albero di accessibilità egui non dimostra tutto il testo
visibile e le finestre native non sono integralmente osservabili. Le prove
sintetiche Linux degli adattatori non qualificano esecuzioni native Windows o
macOS. La [misura sintetica](verification/2026-11-14-log-benchmark.md) riporta
dimensioni e tempi del logger, senza stimare le prestazioni delle build reali.
Il 2026-11-16 `cargo xtask check`, con directory temporanea del workspace, ha superato Clippy, test, doctest,
build e controlli di pubblicabilità su Linux: 355 test core passati e 2
ignorati, 72 desktop e 20 CLI passati, oltre ai test degli adattatori. Codira
ha indicizzato 258 file supportati senza errori e l'audit Rustdoc, ripetuto
dopo la documentazione dei simboli rilevati, non ha prodotto ulteriori rilievi;
12 asset senza analyzer restano fuori dalla copertura. L'implementazione e le
modifiche preesistenti sono nel commit `ed96e00`; `e86b8dc` aggiunge la
[ricognizione delle span e delle eccezioni](verification/2026-11-14-log-inventory.md)
e `c892a05` protegge anche le sequenze non UTF-8 con segreti riconoscibili.
Il gate completo è stato ripetuto dopo questi interventi. Restano da dimostrare
la copertura funzione per funzione e le qualifiche native separate. Il registro
di revisione associa le prove agli hash del sorgente e del file di evidenza:
nello snapshot corrente 161 voci sono segnate coperte, sei sono eccezioni
motivate e 3.126 elementi,
incluse macro e closure, restano da revisionare. I picker nativi ora registrano in Diagnostica e Traccia
un'omissione esplicita del testo di sistema non osservabile.
Le operazioni di produzione proiettano in Traccia il risultato rappresentabile
e la sequenza di eventi; il wrapper compatibile senza proiettore dichiara
esplicitamente l'omissione del valore riuscito. Le prove coprono successo,
errore e annullamento del wrapper. La GUI attende l'annullamento del worker
alla chiusura e consente l'uscita forzata con marker di log incompleto; i test
di questa interazione sono sintetici e non qualificano una finestra nativa.
La proiezione dei warning DICOM redige i segreti identificati nei percorsi.
Le azioni di attesa e chiusura forzata sono registrate come eventi; in Trace
i confini Linux `findmnt` e `statvfs` espongono esiti e dati disponibili.
La richiesta di annullamento build è un evento distinto dal suo esito; Trace
registra anche gli stream e lo stato di Tesseract, inclusi gli errori. Il test
di integrazione TXT è stato eseguito separatamente dal gate standard.
Il click per ripetere il preflight è registrato come azione; Trace conserva
lo stato di uscita degli estrattori di archivi e dichiara le omissioni. Il test
di integrazione della configurazione è stato eseguito separatamente.
La selezione del volume USB è registrata anche quando il picker viene annullato;
Trace conserva gli esiti dei tentativi di caricamento di PDFium. La prova del
loader usa sostituti sintetici e non qualifica la libreria reale.
I picker dei percorsi per-persona registrano la richiesta anche se annullata;
Trace distingue i segnali Unix nei processi Office. Il test di integrazione
della copia USB è stato eseguito separatamente.
Il click iniziale del preflight è registrato anche se la validazione si arresta.
Il dettaglio HTTP/trasporto AIFA è previsto in Trace; il test verifica il
record del client mediante risposte sintetiche, senza richiesta reale. Il click
di conferma dello stato non AIFA è registrato come azione distinta. Il test
di integrazione DICOM è stato eseguito separatamente dal gate standard.
Trace distingue gli esiti di lettura DICOMDIR; il conteggio indica studi
distinti. L’attivazione del log è registrata nella sessione appena creata.
Le voci DICOM rivalidate puntano alle funzioni, non alle macro adiacenti;
il test di integrazione di scoperta parametri è stato eseguito separatamente.
La verifica dei riferimenti dell’inventario ha confrontato simboli, tipi, hash
e presenza dei test; non sostituisce un’analisi semantica esaustiva. Trace
registra il foglio XLSX selezionato e la modalità di selezione; il test
sintetico non verifica ancora i casi di workbook o foglio mancanti.

Il manutentore ha approvato l'aggregazione della verifica: la proposta, il
campione di misura e le fasi operative sono nel
[piano di verifica aggregata](../process/piano-verifica-log-aggregata.md).
Il piano è documentato e il primo campione è avviato; resta da completare la
misurazione delle prove e delle eccezioni sui moduli selezionati.
Rimangono validi gli ID e le evidenze individuali; nessuna voce è promossa a
coperta per la sola appartenenza a un gruppo.

Il 2026-11-21 è iniziato un campione sul modulo dei volumi Linux:
[censimento, tempi e limiti](verification/2026-11-21-log-campione-linux-volume.md).
Il triage e i test esistenti sono stati misurati; le prove mancanti e le
eccezioni non sono ancora completate, quindi la stima non è stata ricalcolata.
Successivamente una prova sintetica aggiunge i casi overflow, payload non
UTF-8 e `usb_error` (11 test mirati superati); la ricevuta conserva tempi e
limiti. La vista `compact_view` dell'inventario raggruppa closure e macro per
proprietario lessicale, conserva ID e stati e non assegna copertura: sul
censimento corrente 3.293 voci sono ripartite in 1.115 gruppi. Il confronto
con il censimento precedente non rileva variazioni nelle voci salvo l'hash
del file contenente il nuovo test. Test xtask 17/17 e `cargo xtask check`
superati su Linux. `codira index` e `audit` non hanno rilevato documentazione
mancante nei file supportati; 12 asset non sono supportati. La revisione ha
individuato un limite preesistente sulle esclusioni `cfg(test)`, documentato
nel piano. Rimangono da completare le verifiche del campione e le prove fisiche.
Un successivo lotto del campione aggiunge tre test: 14 test mirati superati,
inclusi il fallimento del wrapper e un flusso in sola lettura sul filesystem
locale, che non qualifica una USB. Tre funzioni hanno ora un record individuale
con prove circoscritte; le altre voci restano pendenti. La proiezione di errore
`statvfs` è verificata sinteticamente, non la propagazione di un errore reale
della syscall. Tempi e hash sono nella ricevuta del campione.
Anche per questo lotto `cargo xtask check` è superato e l'audit Codira, dopo
reindicizzazione, non riporta documentazione mancante nei file supportati.
I proiettori `trace_statvfs_result` e `trace_findmnt_payload` dispongono ora
di span proprie e prove sintetiche individuali; 16 test mirati e
`cargo xtask check` sono superati. I tre record già associati al modulo sono
stati rivalidati sul nuovo hash e sono stati aggiunti i due record dei
proiettori. L'audit Codira non ha rilevato documentazione mancante nei file
supportati; la ricevuta del campione conserva i limiti della verifica.
Una prova batch aggiunge verifiche individuali per UUID, classificazione del
percorso e validazione dei metadati del volume; 17 test mirati superati. I
record precedenti sono rivalidati sul nuovo hash e le tre funzioni hanno prove
associate. I rami non esercitati, l'errore reale di `statvfs` e la USB fisica
restano da verificare. `cargo xtask check` e audit Codira sui file supportati
sono superati. Il secondo campione previsto è il frontend condiviso,
con esecuzione Linux; è stata individuata una proiezione dell'errore di build
che richiede una riproduzione mirata e un'eventuale correzione.
Il difetto è stato riprodotto: la propagazione anticipata dell'errore lasciava
incompleta la span. La macro conclude ora la span e il frontend registra codice
e messaggio dell'errore; il [campione frontend](verification/2026-11-21-log-frontend-errors.md)
riporta prove, hash e limiti. Sono stati rivalidati gli otto record esistenti.
Il primo gate ha rilevato un lint sulla chiamata immediata della closure; dopo
la correzione, `cargo xtask check` è superato. Audit Codira senza risultati
sui file supportati; il test browser Chromium rimane ignorato.
Le prove di ispezione, wrapper e parsing completano i record individuali per
le 11 funzioni del campione volume, con claim limitate alle fixture provate.
Closure, macro, rami non esercitati, errore reale `statvfs` e USB fisica
restano da valutare. I 17 test mirati, `cargo xtask check` e audit Codira sui
file supportati sono superati; dettagli e tempi nella ricevuta del campione.
La revisione contestuale delle 37 closure e 30 macro del volume, con ordinali,
tempi e casi ancora non dimostrati, è riportata nella stessa ricevuta; gli
stati individuali non sono stati promossi automaticamente.
Nel frontend i quattro proiettori ora hanno span proprie, con prove per input,
risultati, omissioni e gerarchia; i 13 test mirati eseguiti, l'integrazione
Trace e `cargo xtask check` sono superati. La ricevuta frontend documenta gli
hash e il costo delle proiezioni duplicate a livello Trace. Audit Codira senza
rilievi sui file supportati; il test Chromium rimane ignorato.
Un nuovo test sintetico del volume verifica limiti numerici, UUID condiviso e
chiavi `findmnt` mancanti; 18 test mirati e `cargo xtask check` superati. La
revisione contestuale ha associato prove a 32 closure e 28 macro; sette voci
restano pendenti, senza span autonome o eccezioni automatiche. Il dettaglio è
nella ricevuta del campione volume.
Una prova sintetica successiva verifica l'assemblaggio dell'esito `findmnt`
correlato per successo, exit non zero e avvio fallito: 18 test volume superati,
macro ordinale 60 associata alla prova; rimangono pendenti gli ordinali 4–9.
`cargo xtask check` e audit Codira sui file supportati sono superati.
Un punto di iniezione privato consente prove deterministiche dell'errore
`statvfs` e dei metadati `findmnt`; il wrapper conserva lo schema della span.
La suite core e Clippy mirato sono passati; i record del campione sono stati
riconciliati e resta pendente la closure che avvia il comando reale. La
ricevuta distingue gli esiti sintetici dalla span pubblica e dalla USB fisica.
Anche il gate completo `cargo xtask check` e l'audit Codira sui file
supportati sono passati.
Il builder del comando `findmnt` è verificato su programma e argomenti e nel
percorso wrapper locale; tutte le 94 voci del campione hanno ora record con
prove circoscritte, senza qualificare ogni ramo, l'esito esterno o una USB
fisica. La ricevuta registra anche un primo fallimento `Text file busy` nel
test Tesseract, seguito da test isolato e suite core riusciti.
Il gate completo `cargo xtask check` e l'audit Codira sui file supportati
sono passati anche sul lotto del builder.
La revisione frontend distingue ora esplicitamente le otto funzioni dai
precedenti record delle macro adiacenti; le prove sono state rafforzate e le
13 eccezioni di compilazione motivate. Il censimento aggiornato e i limiti
della stima sono riportati nel piano di verifica aggregata: 1.117 gruppi,
1.086 con almeno una voce pendente, inclusi macOS e Windows.
La suite frontend ha 13 test passati e uno ignorato; `cargo xtask check` e
audit Codira sui file supportati sono passati per questo lotto.
Un lotto sui sottosistemi prioritari rafforza le prove Trace dei parser di
configurazione ingestion/USB, registra gli errori dei due wrapper DICOM e
distingue le span del wrapper e della seam JSON AIFA. La
[ricevuta AIFA, DICOM e configurazione](verification/2026-11-21-log-aifa-dicom-config.md)
documenta le fixture e i limiti: niente servizio AIFA, dati clinici o dispositivi
reali; il successo del wrapper AIFA tramite trasporto reale non è dimostrato.
Un successivo lotto verifica la cache FI/RCP e il riconoscimento di file DICOM
con fixture sintetiche, registrando nel censimento 13 elementi nel rispettivo
contesto; la ricevuta precisa i rami non esercitati. `cargo xtask check` e
l'audit Codira sui file supportati sono passati; 12 asset non sono indicizzati.
Un ulteriore lotto verifica parser AIFA, digest e anteprima DICOM e span CLI
di generazione con fixture sintetiche. La ricevuta documenta i limiti degli
oracoli e dei rami osservati; il gate completo e l'audit Codira sui file
supportati sono passati anche per questo lotto.
Il lotto successivo verifica il ritorno anticipato AIFA e i validatori persona,
e classifica le stringhe d'errore DICOM nella proiezione Trace. La ricevuta
riporta i rami non provati e il primo gate fallito durante la modifica del test;
dopo la correzione `cargo xtask check` e l'audit Codira sono passati.
Il lotto successivo verifica la proiezione candidati AIFA, il parser UI e la
span del decoder DICOM con fixture sintetiche; la ricevuta descrive i limiti.
`cargo xtask check` e audit Codira sui file supportati sono passati.
Il lotto successivo conserva nel Trace status e dettaglio di lettura del body
AIFA fallita e verifica percorso opzionale e wrapper immagine USB Linux con
fixture sintetiche. La ricevuta riporta i limiti; `cargo xtask check` e audit
Codira sui file supportati sono passati.
Un ulteriore lotto verifica selezione delle sezioni TOML e controllo della
radice immagine USB con directory e symlink temporanei. La ricevuta riporta i
limiti; `cargo xtask check` e audit Codira sui file supportati sono passati.
Un ulteriore lotto verifica i percorsi predefiniti di configurazione e USB con
fixture sintetiche; la ricevuta precisa i casi non coperti. Gate completo e
audit Codira sui file supportati sono passati.
Un ulteriore lotto verifica il rifiuto di una root TOML non tabellare e il
conteggio di byte di una sorgente USB sintetica. La ricevuta documenta i limiti;
gate completo e audit Codira sui file supportati sono passati.
La fixture del percorso USB è stata resa indipendente da una root temporanea
relativa; test mirato con `TMPDIR` relativa, gate completo e audit Codira sui
file supportati sono passati. Un primo percorso relativo errato nella fixture
si è arrestato nel setup ed è stato corretto prima della prova riuscita.
Un lotto successivo verifica i resolver dei percorsi configurazione e il
fallimento iniziale del wrapper USB Linux senza dispositivi fisici. Restano
fuori preflight, copia e postflight USB, come precisato nella ricevuta;
`cargo xtask check` e audit Codira sui file supportati sono passati.
Un ulteriore lotto rafforza le prove della persistenza AIFA, dei validatori
TOML e della copia DICOM fallita. La ricevuta distingue i rami non esercitati;
`cargo xtask check` e audit Codira sui file supportati sono passati.
Un lotto successivo integra l'input della fingerprint AIFA, il viewer DICOM
assente e i messaggi CLI di paziente assente o disabilitato e avanzamento;
la ricevuta distingue i casi ancora non provati. `cargo xtask check` e audit
Codira sui file supportati sono passati anche per queste fixture sintetiche.
Un ulteriore lotto completa la proiezione Trace del risultato di build CLI e
verifica query AIFA codificate e successo dei wrapper media DICOM sintetici;
la ricevuta riporta i limiti. `cargo xtask check` e audit Codira sui file
supportati sono passati anche per questo lotto.
Il gate `cargo xtask check` è passato con 374 test core e due ignorati;
l'audit Codira non rileva documentazione mancante nei file supportati.
Il lotto successivo aggiunge prove di span per ricerca/dizionario, catalogo
DICOM sintetico e rami JSON AIFA invalidi o non oggetto; le evidenze sono
collegate nel registro. Restano distinti il fallimento di lettura del body
AIFA, le prestazioni del log DICOM su cataloghi grandi e le prove reali.
`cargo xtask check` e audit Codira sui file supportati sono passati per questo
lotto; il registro mantiene i limiti di ciascuna prova.
Un successivo batch verifica nove primitive di validazione a Trace e una
ricerca AIFA sintetica con dati rappresentabili; una span AIFA è stata
rinominata per corrispondere alla funzione effettiva. Sette invocazioni macro
DICOM sono state revisionate nel contesto. La ricevuta conserva i limiti e un
fallimento di pulizia temporanea seguito da riesecuzione isolata riuscita.
`cargo xtask check` con `TMPDIR` dedicato e audit Codira globale sono passati;
le prove rimangono limitate ai casi sintetici riportati nella ricevuta.
Un successivo batch verifica profili di configurazione, viewer e filtri
DICOM, conferma e persistenza locale AIFA; le prove nel registro indicano i
soli casi esercitati. Restano separati gli errori filesystem e i servizi o
dispositivi reali non provati.
Il gate `cargo xtask check` con temporanei isolati e l'audit Codira globale
sono passati sul lotto profilo, viewer e persistenza.
Il proiettore del profilo ha ora una span propria; test sintetici verificano
anche i tag del DICOMDIR e il conflitto di aggiornamento AIFA senza scrittura.
La ricevuta distingue tag ed errori non provati e assenza di servizio reale.
Il gate completo `cargo xtask check` con temporanei isolati e l'audit Codira
globale sono passati anche su questo lotto.
Un batch successivo verifica scoring AIFA e riferimenti IMAGE DICOMDIR con
fixture sintetiche; i parser CLI registrano ora anche argomenti ed errori
rappresentabili. La ricevuta documenta le prove e i rami non esercitati.
Il gate completo `cargo xtask check` e l'audit Codira globale sono passati
sui file supportati anche per questo lotto.
Un lotto successivo verifica le span della persistenza atomica AIFA, del
merge DICOM e del dispatch CLI nei casi sintetici descritti nella ricevuta.
Il merge DICOM registra i vettori rappresentabili in formato Debug a Trace;
gli errori filesystem e gli altri rami rimangono distinti dalle prove riuscite.
Il gate completo `cargo xtask check` e l'audit Codira globale sono passati
per il lotto; gli stati restano riferiti alle sole prove documentate.
Un nuovo batch verifica dettagli di errore AIFA, reset/manifest DICOM e
risoluzione dei percorsi configurazione con fixture; la ricevuta indica i
rami e i messaggi non esercitati.
Il gate completo `cargo xtask check` con temporanei isolati e l'audit Codira
globale sono passati anche per questo batch.
Un successivo lotto verifica download AIFA con callback sintetiche, errore
`read_dir` DICOM e helper CLI di parsing; questi ultimi registrano anche stato
precedente e messaggi di errore rappresentabili. La ricevuta conserva i limiti
di rete e filesystem dei casi provati.
Il gate completo `cargo xtask check` con temporanei isolati e l'audit Codira
globale sono passati; la review dei 30 record non ha rilevato attribuzioni
false nei casi documentati.
La conferma del candidato AIFA ha un evento GUI distinto; Trace registra
l’esito e il percorso selezionato dal picker USB, senza attribuire una causa
a `None`. Il test di integrazione database è stato eseguito separatamente.
Il click di importazione osservazioni è registrato come azione distinta; il
test di integrazione dei report parametri è stato eseguito separatamente.
Il click di revisione riferimenti AIFA è un evento distinto dall’esito del
caricamento; il test sintetico copre il caso riuscito. Anche il click di
avvio della build incrementale è registrato come azione distinta.

Decisione G2 del 2026-11-10: applicare `--repo-root` al preflight privacy
dei comandi CLI `build-patient` e `build-all`, come descritto nella
[ricevuta CLI](verification/2026-11-10-cli-build.md). Entrambi i comandi sono
collegati al core e il gate Linux è passato; la CLI nel complesso rimane
pending per i comandi e le qualifiche mancanti. Prossimo lavoro nel perimetro
approvato: DICOMDIR sintetico e confronto con un lettore indipendente.

Aggiornamento 2026-11-10: il manutentore sospende per ora la qualifica sulle
altre piattaforme e dà priorità ad AIFA, USB, DICOM e configurazione/CLI.
Sottoscheda P08.03 desktop: revisione dei riferimenti AIFA nella GUI,
conferma esplicita, probe FI/RCP, persistenza con lock advisory e controlli
di conflitto; gate `cargo xtask check` exit 0 su Linux. Una prova diretta del
servizio pubblico ha risposto per ricerca e coppia FI/RCP su un campione;
non costituisce qualifica end-to-end. Restano pending GUI interattiva e
servizio tramite il programma. Dettagli e limiti nella
[ricevuta](verification/2026-11-10-aifa-desktop.md). Le prove USB fisiche richiedono un supporto identificato;
per DICOM resta da affrontare l'indice DICOMDIR assente. La differenza sulla
validazione di `background_opacity = NaN` richiede una decisione G2 prima di
dichiarare completa la parità della configurazione.

Aggiornamento 2026-11-15: il manutentore richiede, per la parità operativa
AIFA, che la GUI mostri e consenta di selezionare anche i candidati da rivedere
quando esistono candidati esatti. La GUI attuale mostra solo gli esatti in
quel caso. Lavoro e verifiche restano da eseguire in
[P08.03](tasks/P08.03-portare-riferimenti-e-fogli-aifa.md); la capability AIFA
rimane pending. La CLI Python della baseline fissata usa anch'essa il fallback
`search.exact or search.review`, quindi il requisito richiesto non è una
equivalenza già accertata con quella specifica interfaccia.

Leggere [START-HERE.md](START-HERE.md). P11.01–P11.03 sono implementate e
verificate automaticamente su Linux. P11.04 ha una qualifica Linux parziale,
con un difetto di layout corretto e coperto da un test di clip headless; il
manutentore eseguirà ora i test Windows. Restano pending le prove interattive
native Linux, macOS, tecnologie assistive e USB fisica.
G1 approvato per egui/eframe 0.37.0. P08.03 è completata al livello
core; la capability AIFA resta pending finché il servizio reale non viene
qualificato. P09.01 fornisce il builder completo; P09.02 esporta i dati e i
report richiesti; P09.03 genera il frontend offline e P09.04 aggiunge
l'orchestrazione incrementale nel core.
P08.02 è completata, incluse estrazione dei segni
vitali, merge e celle descritte per tipo di valore.
Le pipeline PDF e Office sono implementate e verificate su Linux; la qualifica
browser P09.03 è stata eseguita su Linux. La parità Office completa, la parità
containers completa e il confezionamento multipiattaforma restano da verificare. Il crate desktop di
prodotto resta pianificato per P11. P07.06 ha portato la catalogazione DICOM;
P07.07 ha portato media, viewer HTML statici e anteprime non diagnostiche. La
capability DICOM rimane pending per i limiti indicati nella ricevuta.
P08.01 ha portato l'importazione di osservazioni tabellari; la capability
resta pending per fogli di calcolo non qualificati, sistemi operativi non
provati e integrazione frontend/database.

A ogni scheda aggiungere data, commit, comandi ed esiti effettivi, eventuali
skip con motivazione, evidenze, blocchi e successiva attività.
Non modificare retroattivamente questa cronologia per nascondere tentativi falliti.

## Consegna della preparazione

- Repository pubblico: https://github.com/marco0560/sanikey-ng.
- Primo commit: `9eeafcc4ff3d31271cae3bf72bc1d4d773d23bfd`.
- Pubblicazione iniziale su main verificata con lettura della ref GitHub.
- 73 file di bootstrap; 53 schede; 20 capacità con parità ancora pending.
- Controlli documentali e git diff --cached --check: superati.
- SaniKey Python: commit preliminare presente e working tree pulito.
- Al bootstrap Rust, corpus e comparatori non erano avviati; P03.01 ha creato
  il workspace minimo e P02.02 ha fissato il corpus. GUI e comparatori restano
  da realizzare.
- Il toolkit rimane da scegliere in G1.
- Ripresa iniziale prevista: P01.03; completata il 2026-10-26. La scheda
  successiva è P02.01, come registrato sopra.

<!-- trace-gap-report:start -->
## Audit riproducibile delle indicazioni Trace — 2026-12-08

Il report usa l'inventario sintattico e il campo `coverage` dei record individuali. Una macro, un wrapper o `instrumented: true` sono indizi; non dimostrano che argomenti, risultati, errori e redazione siano corretti a runtime. Lo stato `covered` è la copertura registrata nell'inventario e non viene rivalutata da questo comando.

Funzioni e metodi nel perimetro: **1498**. Record per stato `coverage`: `covered` 134, `exception` 77, `unreviewed` 1287.
Record con condizioni `cfg`: **49**; sono inclusi nel perimetro e richiedono qualificazione sul target previsto.
Indizi sintattici senza stato `covered`: **1265**; non sono copertura runtime.
Lacune o eccezioni non verificabili: **22**.
Eccezioni approvate con ID individuale, motivazione e file prova presente: **77**.
Record marcati `exception` ma privi di prova completa: **0**; restano lacune.

### Lacune da correggere o qualificare

- `T004206` `crates/sanikey-macos-volume/src/ffi.rs::c_string_bytes`
- `T004200` `crates/sanikey-macos-volume/src/ffi.rs::inspect_statfs`
- `T004210` `crates/sanikey-macos-volume/src/lib.rs::inspect`
- `T004212` `crates/sanikey-macos-volume/src/lib.rs::inspect_with_observer`
- `T004209` `crates/sanikey-macos-volume/src/lib.rs::measure_call`
- `T005058` `crates/sanikey-macos-volume/src/lib.rs::measure_call_with_observer`
- `T004214` `crates/sanikey-macos-volume/src/lib.rs::parse_volume_uuid_plist`
- `T004216` `crates/sanikey-macos-volume/src/lib.rs::parse_volume_uuid_plist_with_observer`
- `T005060` `crates/sanikey-macos-volume/src/lib.rs::parse_volume_uuid_plist_xml_with_observer`
- `T004208` `crates/sanikey-macos-volume/src/lib.rs::impl:MacVolumeUuid::as_str`
- `T005056` `crates/sanikey-macos-volume/src/lib.rs::impl:MacVolumeUuid::as_str_with_observer`
- `T004229` `crates/sanikey-windows-volume/src/ffi.rs::encode_wide`
- `T004221` `crates/sanikey-windows-volume/src/ffi.rs::inspect`
- `T005065` `crates/sanikey-windows-volume/src/ffi.rs::inspect_inner`
- `T004233` `crates/sanikey-windows-volume/src/lib.rs::inspect`
- `T004235` `crates/sanikey-windows-volume/src/lib.rs::inspect_with_observer`
- `T004231` `crates/sanikey-windows-volume/src/lib.rs::measure_call`
- `T004236` `crates/sanikey-windows-volume/src/lib.rs::terminated_wide`
- `T004239` `crates/sanikey-windows-volume/src/lib.rs::wide_to_string`
- `T004230` `crates/sanikey-windows-volume/src/lib.rs::impl:WindowsVolumeGuidPath::as_str`
- `T005075` `crates/sanikey-windows-volume/src/lib.rs::impl:WindowsVolumeGuidPath::as_str_with_observer`
- `T004232` `crates/sanikey-windows-volume/src/lib.rs::impl:WindowsVolumeInfo::from_api_parts`

### Eccezioni approvate per singolo record

- `T002022` `crates/sanikey-core/src/logging.rs::timestamp_unix_ms`; prova registrata: `docs/process/verification/2026-11-29-logger-bootstrap-current-ids.md`
- `T002100` `crates/sanikey-core/src/logging.rs::impl:EventFile::finish_event`; prova registrata: `docs/process/verification/2026-11-29-logger-bootstrap-current-ids.md`
- `T002101` `crates/sanikey-core/src/logging.rs::impl:EventFile::write_json_inner`; prova registrata: `docs/process/verification/2026-11-29-logger-bootstrap-current-ids.md`
- `T002095` `crates/sanikey-core/src/logging.rs::impl:Operation::write_terminal`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002096` `crates/sanikey-core/src/logging.rs::impl:Operation::trait:Drop::drop`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002053` `crates/sanikey-core/src/logging.rs::impl:Session::create_in_directory`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002054` `crates/sanikey-core/src/logging.rs::impl:Session::create_in_directory_with_level`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002080` `crates/sanikey-core/src/logging.rs::impl:Session::finish`; prova registrata: `docs/process/verification/2026-11-29-logger-bootstrap-current-ids.md`
- `T002051` `crates/sanikey-core/src/logging.rs::impl:Session::from_file`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002077` `crates/sanikey-core/src/logging.rs::impl:Session::has_failed`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002074` `crates/sanikey-core/src/logging.rs::impl:Session::record`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002060` `crates/sanikey-core/src/logging.rs::impl:Session::record_display_snapshot`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002079` `crates/sanikey-core/src/logging.rs::impl:Session::shutdown_incomplete`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002078` `crates/sanikey-core/src/logging.rs::impl:Session::shutdown_pending`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002082` `crates/sanikey-core/src/logging.rs::impl:Session::start_control_action`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002081` `crates/sanikey-core/src/logging.rs::impl:Session::start_operation`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002083` `crates/sanikey-core/src/logging.rs::impl:Session::start_operation_with_target`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002076` `crates/sanikey-core/src/logging.rs::impl:Session::write_active_record`; prova registrata: `docs/process/verification/2026-11-29-logger-bootstrap-current-ids.md`
- `T002075` `crates/sanikey-core/src/logging.rs::impl:Session::write_record`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001907` `crates/sanikey-core/src/logging/context.rs::current_operation_id`; prova registrata: `docs/process/verification/2026-11-29-logger-bootstrap-current-ids.md`
- `T001906` `crates/sanikey-core/src/logging/context.rs::impl:Operation::scoped`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001898` `crates/sanikey-core/src/logging/context.rs::impl:ScopeGuard::trait:Drop::drop`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001903` `crates/sanikey-core/src/logging/context.rs::impl:Session::current`; prova registrata: `docs/process/verification/2026-11-29-logger-bootstrap-current-ids.md`
- `T001900` `crates/sanikey-core/src/logging/context.rs::impl:Session::scoped`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001901` `crates/sanikey-core/src/logging/context.rs::impl:Session::scoped_with_operation`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001938` `crates/sanikey-core/src/logging/trace.rs::decode_url_query_key`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001939` `crates/sanikey-core/src/logging/trace.rs::hex_digit`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001952` `crates/sanikey-core/src/logging/trace.rs::is_key_byte`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001971` `crates/sanikey-core/src/logging/trace.rs::is_secret_key`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001941` `crates/sanikey-core/src/logging/trace.rs::is_uri_scheme_byte`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001916` `crates/sanikey-core/src/logging/trace.rs::json_value_redacted`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001920` `crates/sanikey-core/src/logging/trace.rs::redact_secret_assignments`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001933` `crates/sanikey-core/src/logging/trace.rs::redact_url_query_secrets`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001928` `crates/sanikey-core/src/logging/trace.rs::redact_url_userinfo`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001943` `crates/sanikey-core/src/logging/trace.rs::redact_xml_secret_values`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001954` `crates/sanikey-core/src/logging/trace.rs::secret_assignment_end`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001969` `crates/sanikey-core/src/logging/trace.rs::toml_table_json`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001962` `crates/sanikey-core/src/logging/trace.rs::toml_value_json`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001996` `crates/sanikey-core/src/logging/trace.rs::trace_current`; prova registrata: `docs/process/verification/2026-11-29-logger-bootstrap-current-ids.md`
- `T001915` `crates/sanikey-core/src/logging/trace.rs::trace_json_value`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001914` `crates/sanikey-core/src/logging/trace.rs::trace_optional_toml_value`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001918` `crates/sanikey-core/src/logging/trace.rs::trace_sensitive_text`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001913` `crates/sanikey-core/src/logging/trace.rs::trace_toml_table`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001912` `crates/sanikey-core/src/logging/trace.rs::trace_toml_value`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001940` `crates/sanikey-core/src/logging/trace.rs::uri_authority_start_after_slashes`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001944` `crates/sanikey-core/src/logging/trace.rs::xml_value_element_end`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001986` `crates/sanikey-core/src/logging/trace.rs::impl:LinkLease::trait:Drop::drop`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001988` `crates/sanikey-core/src/logging/trace.rs::impl:ParentGuard::trait:Drop::drop`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002005` `crates/sanikey-core/src/logging/trace.rs::impl:Session::trace_call`; prova registrata: `docs/process/verification/2026-11-29-logger-bootstrap-current-ids.md`
- `T002004` `crates/sanikey-core/src/logging/trace.rs::impl:Session::trace_enabled`; prova registrata: `docs/process/verification/2026-11-29-logger-bootstrap-current-ids.md`
- `T001997` `crates/sanikey-core/src/logging/trace.rs::impl:Session::trace_link`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001991` `crates/sanikey-core/src/logging/trace.rs::impl:TraceLink::scoped`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002014` `crates/sanikey-core/src/logging/trace.rs::impl:TraceSpan::finish`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002015` `crates/sanikey-core/src/logging/trace.rs::impl:TraceSpan::write_exit`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T002017` `crates/sanikey-core/src/logging/trace.rs::impl:TraceSpan::trait:Drop::drop`; prova registrata: `docs/process/verification/2026-11-29-logger-bootstrap-current-ids.md`
- `T001973` `crates/sanikey-core/src/logging/trace.rs::impl:TraceValue::data`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001977` `crates/sanikey-core/src/logging/trace.rs::impl:TraceValue::path`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001974` `crates/sanikey-core/src/logging/trace.rs::impl:TraceValue::record`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T001981` `crates/sanikey-core/src/logging/trace.rs::impl:TraceValue::to_json`; prova registrata: `docs/process/verification/2026-11-29-logger-bootstrap-current-ids.md`
- `T005762` `crates/sanikey-core/src/macos_volume.rs::exit_adapter_span`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T005754` `crates/sanikey-core/src/macos_volume.rs::observer_span_scope`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T005756` `crates/sanikey-core/src/macos_volume.rs::impl:ObserverSpanScope::trait:Drop::drop`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T003587` `crates/sanikey-core/src/txt_pipeline.rs::redact_trace_json`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T003589` `crates/sanikey-core/src/txt_pipeline.rs::sanitize_trace_field`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T003588` `crates/sanikey-core/src/txt_pipeline.rs::sanitize_trace_value`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T005784` `crates/sanikey-core/src/windows_volume.rs::exit_adapter_span`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T005776` `crates/sanikey-core/src/windows_volume.rs::observer_span_scope`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T005778` `crates/sanikey-core/src/windows_volume.rs::impl:ObserverSpanScope::trait:Drop::drop`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T005808` `crates/sanikey-macos-volume/src/lib.rs::active_observer`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T005800` `crates/sanikey-macos-volume/src/lib.rs::has_active_observer`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T005796` `crates/sanikey-macos-volume/src/lib.rs::observer_scope`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T005803` `crates/sanikey-macos-volume/src/lib.rs::impl:ObserverScope::trait:Drop::drop`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T005824` `crates/sanikey-windows-volume/src/lib.rs::active_observer`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T005816` `crates/sanikey-windows-volume/src/lib.rs::has_active_observer`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T005077` `crates/sanikey-windows-volume/src/lib.rs::observe_function`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T005812` `crates/sanikey-windows-volume/src/lib.rs::observer_scope`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`
- `T005819` `crates/sanikey-windows-volume/src/lib.rs::impl:ObserverScope::trait:Drop::drop`; prova registrata: `docs/migration/verification/2026-12-08-trace-residue.md`

### Eccezioni registrate senza prova completa

- Nessuna.

### Indizi sintattici senza verifica runtime registrata

Record: **1265**. La presenza di un indizio non basta a marcare un record come coperto.

### Tipi fuori dal denominatore funzioni/metodi

Questi record non sono conteggiati come funzioni runtime dal report; restano visibili per revisione separata.

- `closure`: 1795
- `const_fn`: 1
- `const_method`: 20
- `macro_definition`: 44
- `macro_invocation`: 2163
- `trait_declaration`: 6
- `trait_default`: 1

### Macro non espanse

Le chiamate macro restano indizi; il report non deduce funzioni generate né comportamento espanso.

- `definition`: 44
- `invocation`: 2163

<!-- trace-gap-report:end -->
