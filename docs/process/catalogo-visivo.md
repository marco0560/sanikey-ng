# Catalogo visivo della GUI

La GUI usa il catalogo in `crates/sanikey-desktop/src/visual_style.rs` e lo
stile condiviso di egui. La dimensione dell'interfaccia e i colori scelti nelle
preferenze costituiscono la base. Il testo ordinario usa `Body`; intestazioni,
spiegazioni, gruppi di navigazione, risultati, avvisi ed errori hanno ruoli
specifici che ereditano dimensione e colore di base, modificando soltanto le
proprietà necessarie. Gli esempi di codice usano il carattere e la dimensione
dell'editor.

I controlli derivano da token comuni: pulsanti, input, scelte e indicatori
specializzano dimensioni e spaziatura. Lo stile egui condiviso applica i
valori predefiniti anche ai widget standard; i casi con semantica particolare,
come gruppi di navigazione, risultati e stati, usano il ruolo esplicito. La
barra di avanzamento usa la geometria della classe indicatore. Le preferenze di
colore restano applicate ai temi chiaro e scuro.

La geometria di base distingue i contenitori Windows, con raggio 8 e controlli
con raggio 4, coerentemente con le [indicazioni Microsoft per Windows 11](https://learn.microsoft.com/en-us/windows/apps/design/style/rounded-corner).
Su Linux e macOS si usano i valori comuni del catalogo. I controlli sono
disegnati da egui: le prove automatiche verificano stile, dimensioni e
contrasto, ma non dimostrano l'equivalenza visiva con i controlli nativi KDE,
Windows o macOS. Le verifiche visive native restano distinte dal gate.
