# Fork locale del motore di interfaccia

Le directory `egui` ed `epaint` derivano dai pacchetti upstream 0.37.0,
commit `7c0b40402271e8d40cda69f87cf3c2617c2e4382`. Il workspace usa queste
copie tramite `[patch.crates-io]`. Ogni copia conserva le licenze upstream MIT
e Apache-2.0; i font usati dalle prove sono quelli già distribuiti in
`crates/sanikey-desktop/assets` con la rispettiva licenza.

Il fork aggiunge analisi bidirezionale, shaping, mapping dei cursori,
selezione, IME e rappresentazione AccessKit per testo misto. I test nel crate
`sanikey-bidi-tests` coprono layout, ritorni a capo, editing, accessibilità in
memoria, troncamento e regressioni LTR; non sostituiscono le prove native di
IME e screen reader. Aggiornare le due copie insieme, confrontare le API
upstream e ripetere i test e il gate del workspace prima di cambiare versione.
Il file `ltr-upstream-geometry.txt` nel crate di test è una fixture sintetica:
registra la geometria prodotta da epaint 0.37.0 non modificato con il font
distribuito dal progetto, per individuare regressioni dei testi LTR.

Rispetto ai pacchetti pubblicati, il link alla guida accessibilità di egui
punta al repository upstream, un percorso di esempio è stato reso generico e
un riferimento deprecato a `f32` è stato aggiornato.
