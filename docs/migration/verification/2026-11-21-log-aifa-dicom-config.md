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
