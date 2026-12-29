# Font sintetico per la prova del colore

`synthetic-han-ebdt.ttf` è una fixture creata da zero: associa il carattere
`中` a un semplice contorno rettangolare e contiene una bitmap monocromatica
EBDT di 8 × 8 pixel. Non contiene glifi o dati di font installati dall'utente.
Serve a riprodurre il caso in cui una bitmap monocromatica viene scambiata per
un glifo a colori, senza dipendere dai font presenti sul sistema di test.

`synthetic-color-cbdt.ttf` è una seconda fixture creata da zero: contiene una
bitmap PNG rossa associata a un carattere emoji. Il test verifica che il
trattamento delle bitmap monocromatiche non colori le emoji già a colori.

Il sorgente è `synthetic-han-ebdt.ttx`. Per rigenerare il file con FontTools:

```sh
ttx --no-recalc-timestamp -o synthetic-han-ebdt.ttf synthetic-han-ebdt.ttx
ttx --no-recalc-timestamp -o synthetic-color-cbdt.ttf synthetic-color-cbdt.ttx
```

FontTools serve soltanto a rigenerare la fixture; i test Rust usano il TTF già
presente e non richiedono Python o FontTools a runtime.
