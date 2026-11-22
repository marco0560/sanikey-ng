# Verifica Trace: AIFA, DICOM e configurazione

Data: 2026-11-21. Prove Linux con fixture sintetiche; nessuna richiesta al
servizio AIFA e nessun dato sanitario reale.

## Configurazione ingestion e USB

Il test `ingestion_and_usb_parsers_trace_representable_arguments_results_ids_and_durations`
verifica argomenti, risultati, `call_id` e durata dei parser `parse_ingestion`
e `parse_usb`, con successi ed errori sintetici. Il test dei livelli verifica
che le span siano presenti a Trace e assenti a Events. Per gli errori si
controlla la forma generale `Err`, non ogni dettaglio del messaggio.

## DICOM

Le proiezioni d'errore di `prepare_dicom_media` e `generate_dicom_previews`
registrano stato, codice e messaggio invece di `null`, lasciando invariato
l'errore restituito all'applicazione. Una fixture con un file al posto della
directory di build verifica entrambe le span e la correlazione con gli helper
di filesystem. Sono passati 16 test unitari DICOM e il test di integrazione
`trace_dicom_media`; la prova non qualifica file clinici o supporti reali.

## AIFA

`get_json` e `get_json_with_request` hanno ora span distinte; il proiettore
degli errori JSON ha una propria span. Le prove usano callback e risposte
sintetiche: il wrapper è esercitato con uno schema non supportato che fallisce
localmente, mentre il successo JSON è esercitato nella seam. Non dimostrano il
servizio AIFA reale, i trasferimenti di rete o gli interni del client HTTP.

Gli hash e gli stati individuali delle prove sono nel registro
`docs/process/log-inventory-review.json`; una prova documenta soltanto i casi
esplicitamente indicati nel relativo record.

Il gate completo `cargo xtask check` è passato: 374 test unitari core
eseguiti, due ignorati, oltre ai test degli altri crate e alle integrazioni.
L'audit Codira non ha rilevato documentazione mancante nei 262 file supportati;
12 asset non hanno analyzer e non sono inclusi in tale risultato.

## Successive prove di ricerca e catalogazione

Un test con dizionario temporaneo verifica le span annidate di `parse_search`,
`load_search_dictionary` e `parse_dictionary_section`: argomenti, risultati
riusciti, forma generale degli errori, correlazione e durata. Il test verifica
anche l'assenza delle span a Events; non confronta i messaggi specifici degli
errori.

Per `catalog_dicom_studies`, tre documenti sintetici esercitano il
raggruppamento per UID e il fallback di un file danneggiato. Sono confrontati
la proiezione completa degli argomenti, il risultato e la span correlata. La
prova non misura dimensione o prestazioni del log su cataloghi grandi e non
qualifica DICOMDIR, documenti di supporto o dati clinici reali.

Le fixture JSON AIFA ora comprendono anche JSON invalido e risposta non oggetto,
con controlli su stage, body e span. Rimane non riprodotto il fallimento di
lettura del body; i casi non richiedono rete. Le prove individuali e
contestuali sono riportate nel registro con i rispettivi hash.

## Validatori e ricerca sintetica

Un test batch esercita a Trace nove primitive di validazione della
configurazione, con un successo e un errore sintetici per ciascuna, argomenti,
risultati, `call_id` numerici e durata. Non dimostra tutti i rami né il livello
Events; l'oracolo della tabella riusa il proiettore TOML di produzione.

Un primo tentativo della suite di configurazione ha fallito la pulizia di una
directory temporanea non vuota durante esecuzioni concorrenti. La stessa suite
è poi passata usando un `TMPDIR` dedicato; la causa precisa non è stata
accertata.

Per AIFA una fixture senza rete verifica i dati rappresentabili e la gerarchia
della ricerca sintetica, complementando il caso con dati sensibili. La span di
`lookup_candidate_search_with_classification` è stata rinominata per usare il
nome della funzione effettiva. La prova non qualifica il wrapper pubblico con
trasporto reale. Per DICOM il controllo della correlazione delle span richiede
ora un `call_id` numerico; sette invocazioni di macro hanno prove contestuali
limitate ai casi dei rispettivi test.

## Profili, viewer e persistenza

Un test di profilo sintetico verifica span e risultati di importazione,
accessori, esportazione e riapertura, oltre agli errori per percorso relativo e
destinazione già esistente. L'accessor `accounts` è `const`: il registro ne
documenta l'eccezione alla span runtime e la prova nel flusso del profilo.

Le fixture DICOM verificano scoperta di viewer offline, fallback e filtri di
percorsi con span correlate; i risultati sono confrontati come insiemi. Non
dimostrano errori di lettura delle directory o indici della raccolta ricorsiva.
La fixture AIFA conferma un candidato e persiste/aggiorna un riferimento in
directory temporanea; controlla campi, risultati e gerarchia delle span nei
casi riusciti. Non qualifica errori di filesystem, tutti gli helper annidati o
il servizio remoto. Il test controlla chiamata riuscita, percorso e metadati
restituiti; non rilegge il contenuto TOML dopo l'aggiornamento.

## Profilo, DICOMDIR e conflitto AIFA

`trace_profile` ha una span propria che registra i dati rappresentabili del
profilo o dell'errore. Una prova sintetica verifica ingresso, uscita,
correlazione e comportamento Events. Gli accessor chiamati nella proiezione
sono figli della nuova span; la proiezione restituita resta invariata.

Nel DICOMDIR sintetico riuscito il test verifica quattro span figlie
`element_text`, con tag, valori, parent, `call_id` e durata. Non prova tag
mancanti o vuoti né tutte le modalità di errore del parser.

Un conflitto AIFA sintetico verifica la catena di aggiornamento e lock, l'errore
e il file delle reference invariato byte per byte. Non verifica il ramo di
fingerprint obsoleto né il servizio remoto.

## Scoring AIFA, DICOMDIR e parser CLI

Un test sintetico AIFA confronta input e risultati delle nove funzioni di
scoring e parte da candidati in ordine inverso per verificare il riordino.
Non prova tutte le forme di input, i componenti attivi multipli o la rete.

Una fixture DICOMDIR IMAGE verifica validazione riuscita, rifiuto di `..` e
file mancante; una prova separata controlla la span di fallback per un DICOM
danneggiato. Restano fuori altre forme di record corrotti e la validazione di
DICOMDIR reali.

I parser CLI `build-patient` e `build-all` conservano il conteggio degli
argomenti e registrano quelli rappresentabili, oltre allo stato e al messaggio
degli errori. Un test controlla i record JSON e la correlazione nei casi
sintetici di successo e errore. `serde_json` è una sola dev-dependency CLI,
già presente nel lockfile tramite il core; nessun nuovo pacchetto è stato
introdotto. Il test non copre tutte le opzioni o tutti i possibili errori.

## Persistenza atomica, merge DICOM e dispatch CLI

Una prova sintetica AIFA verifica le span della scrittura atomica e del file
temporaneo, inclusi contenuto, percorsi e correlazione; rilegge i campi
persistiti dopo l'aggiornamento. Non copre collisioni o errori filesystem.

Il merge DICOM registra ora a Trace i vettori rappresentabili prima e dopo
`append_unique`, come testo `Debug` classificato, oltre alle lunghezze. Il
test verifica merge e deduplicazione; non esercita il successivo ramo di
linking né prova qui la codifica nativa di percorsi non UTF-8.

Un test CLI strutturato verifica dispatch e factory dei risultati per help,
comando sconosciuto e errore sintetico, con parent, `call_id` e durata. Non
attesta tutti i rami del dispatcher o una condizione reale di errore operativo.

## Dettagli errore e percorsi

Le prove AIFA senza rete verificano la catena di proiezione dell'errore HTTP e
di trasporto, inclusi dettagli JSON e fallback. Non coprono tutti i body
malformati o il troncamento del dettaglio.

Le fixture DICOM verificano reset di una directory, scrittura del manifest e
un fallimento filesystem sintetico; non esauriscono gli errori di scrittura o
lettura. Per la configurazione, test dei percorsi relativi e assoluti
controllano argomenti, risultati e span correlate. Restano fuori espansione
`~`, percorsi non UTF-8 e il ramo di errore di `resolve_person_path`, perché
nel caso con campo mancante la validazione si arresta prima della chiamata.

## Download sintetico e helper CLI

Una fixture AIFA senza rete verifica download FI/RCP riuscito e fallimento del
secondo documento, URL ricevuti dalle callback, span correlate e preservazione
di file e manifest preesistenti. Non qualifica il servizio remoto né tutti gli
errori filesystem.

Una fixture DICOM passa un file come directory e verifica l'errore `read_dir`
e la lista invariata. Restano fuori gli errori di iterazione e di `file_type`.
Gli helper CLI di parsing registrano stato precedente, argomenti rappresentabili
e messaggi di errore nei casi verificati; le funzioni mantengono gli stessi
risultati operativi.

## Cache AIFA e riconoscimento DICOM

Un test offline verifica a Trace date del manifest e percorsi FI/RCP nella
cache, con input, risultati e span correlate dei wrapper e delle rispettive
implementazioni. Non verifica a Trace manifest assente o illeggibile né PDF
mancanti o non validi.

Un test sintetico del riconoscimento DICOM verifica file valido, assente,
troppo corto e con marker errato, insieme a input e risultato registrati.
Non esercita errori di seek o di permesso; il controllo del parent accetta
anche una chiave assente. I record delle closure e macro sono verificati nel
contesto della funzione proprietaria, non come span autonome.

## Parser AIFA, anteprima DICOM e comandi CLI

Fixture sintetiche verificano a Trace tre parser di stringhe AIFA, il digest
DICOM con byte UTF-8 e non UTF-8 e la generazione di HTML di anteprima. Alcune
aspettative riusano i proiettori di produzione e non li verificano quindi in
modo indipendente. Restano fuori i rami numerici e nulli di `json_string`,
`optional_string` vuoto o assente e il rendering dell'anteprima nel browser.

Le span CLI di `build-patient` e `build-all` sono verificate per successi
sintetici ed errori di parsing, con input, status e correlazione dei parser.
Non sono dimostrati gli errori operativi né tutte le varianti di configurazione.

## Fingerprint, viewer assente e messaggi CLI

La prova AIFA confronta anche l'input della fingerprint con JSON esplicito e
indipendente dal proiettore; riguarda un solo farmaco sintetico. La verifica
del viewer DICOM include un file assente e la relativa omissione nel trace,
ma non altre cause di errore I/O né tutti i marker di sorgenti esterne.

Per `build-patient` fixture sintetiche verificano i messaggi per paziente
assente e disabilitato e l'avviso di avanzamento effettivamente emesso, oltre
alle span correlate. Non coprono tutti gli errori operativi della build.

## Query AIFA, media DICOM e risultato CLI

Una ricerca AIFA simulata verifica la codifica della query con spazi,
punteggiatura e UTF-8, e la span correlata; non interroga il servizio remoto.
La preparazione media e le anteprime DICOM sono verificate anche nel percorso
di successo con una fixture sintetica, senza qualificare altri codec o dati
clinici reali. L'output Trace atteso riusa i proiettori di produzione, mentre
conteggi e presenza di istanze sono controllati separatamente.

Il formatter CLI registra a Trace tutti i campi rappresentabili del risultato
di build; il testo visibile resta invariato. Il test controlla output, input e
span figlie; alcuni valori attesi riusano il redattore di produzione. Non sono
coperti i path non UTF-8 né il ramo di avviso sui duplicati.

## Ritorno anticipato AIFA e validatori persona

Un payload AIFA senza `content` verifica il ritorno anticipato e la chiusura
delle span annidate; non attesta ogni ramo della macro. Fixture di configurazione
verificano ID validi e invalidi, duplicati e conflitto con UUID globale; i
payload dei validatori sono controllati solo parzialmente e restano fuori i
conflitti senza UUID globale e il filtro delle persone disabilitate.

La proiezione Trace degli errori di raccolta DICOM usa ora la classificazione
delle stringhe, senza cambiare la raccolta dei file. Il test copre l'errore
`read_dir`, non il ramo concorrente di errore `file_type` né direttamente un
percorso con valore sensibile; l'atteso riusa il proiettore di produzione.

Un primo `cargo xtask check` è fallito sul test di configurazione in modifica:
un'asserzione USB era stata collocata nel blocco del validatore duplicati.
Corretta l'asserzione, la suite core e il gate completo sono passati.

## Proiezione candidati, UI e decoder

Un test offline confronta con JSON scritto a mano la proiezione dei candidati
AIFA e dei gruppi exact, review e all_candidates. I proiettori non hanno span
autonome; la prova verifica forma e valori, non parent o durata.

La configurazione UI è verificata a Trace per override, ereditarietà ed errore
di opacità. Alcuni valori attesi riusano i serializer di produzione; restano
fuori path non UTF-8, errori di path e altri validator.

La span manuale del decoder DICOM è verificata per successo e file sintetico
senza pixel. Non sono qualificati altri codec o dati clinici; il test errore
controlla un messaggio non vuoto, non il suo contenuto esatto.

## Persistenza AIFA, validazione TOML e copia DICOM

La prova della persistenza AIFA confronta anche tutti gli argomenti della span
`write_confirmed_references_unlocked_impl`, nel caso sintetico di successo.
Gli helper TOML sono verificati su tabelle valide e invalide, campi sconosciuti
e stringhe richieste; alcuni risultati Debug sono confrontati solo in parte e
restano fuori stringhe vuote, chiavi multiple e ordinamento degli errori.

La copia DICOM con sorgente mancante verifica risultato, warning e span; non
simula errori reali USB né un fallimento di creazione della directory.

## Percorsi configurazione e wrapper USB Linux

Fixture con percorsi relativi e assoluti verificano le span annidate di
`resolve_path` ed `expand_user_path`, senza leggere la home; l'espansione `~`
resta fuori dalla prova.

Il wrapper di copia USB Linux è verificato con sorgente sintetica mancante:
il fallimento avviene in `symlink_metadata`, prima della validazione del
volume. Le span figlie di errore sono correlate, ma non tutti i loro input e
risultati sono confrontati. Non sono provati volume fisico, preflight, copia
né verifica post-copia; l'assert del parent root accetta anche chiave assente.

## Risposta AIFA, percorso opzionale e immagine USB Linux

In caso di lettura fallita del body AIFA, il Trace conserva ora status HTTP,
tipo e messaggio dell'errore; la funzione continua a restituire `None`. Una
risposta chunked malformata sintetica verifica il caso senza rete; non simula
ogni possibile errore del trasporto.

Fixture UI verificano il percorso opzionale con default, override e errori di
tipo, stringa vuota e file mancante. Il test associa la span al parser UI per
nome e ID, senza confrontare il contesto del parent; default assente ed Events
non sono coperti.

Il wrapper Linux per copia immagine USB è verificato con sorgente mancante e
span di errore correlate. Il test non raggiunge validazione immagine, volume,
preflight, copia o postflight; l'assert del parent root accetta chiave assente.

## Sezioni TOML e radice immagine

Un test sintetico verifica la span di selezione di una sezione TOML presente e
assente, con risultato e correlazione. Non prova altri tipi di sezione né una
chiamata annidata.

Su Unix, directory temporanea e link simbolico verificano il controllo della
radice immagine USB e le rispettive span. Non sono provati file radice o un
volume fisico; il testo completo dell'errore non è confrontato.

## Percorsi predefiniti

Un test verifica il percorso di configurazione predefinito a partire da una
root esplicita; non copre root assente o errore della directory corrente.
Un altro verifica la normalizzazione di un percorso USB assoluto sintetico,
con temporanei assoluti nel gate; non verifica separatamente la span `normalize`
né il ramo relativo della funzione. La fixture è creata sotto una root
temporanea canonicalizzata; il test mirato passa anche con `TMPDIR` relativa.

## Root configurazione e dimensioni sorgente USB

Una root TOML non tabellare verifica errore funzionale di configurazione e
span del parser; il codice è controllato sul risultato funzionale, non nel
Debug tracciato. Non sono provati parsing da file o altri errori.

Una directory sintetica con due file verifica il totale dei byte e la span
di `source_directory_bytes`; non sono verificati il parent, la span ricorsiva
interna, errori, overflow o dispositivi fisici.
