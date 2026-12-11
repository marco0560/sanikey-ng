# Verifiche indipendenti DICOM

Le fixture DICOM di questa procedura sono sintetiche. I test Rust verificano
la generazione, la conservazione dei documenti e le regole locali per i record;
lo script aggiunge controlli separati con il lettore DICOM indipendente
`pydicom` 3.0.2. Lo script non fa parte del binario distribuito e i test Rust
non lo avviano né saltano verifiche in base alla sua disponibilità.

Dal checkout del repository, con `uv` installato:

```bash
SANIKEY_FIXTURES="$(mktemp -d)"
SANIKEY_DICOM_INTEROP_FIXTURE_DIR="$SANIKEY_FIXTURES" cargo test -p sanikey-core media_
uv run --with pydicom==3.0.2 -- python scripts/dev/verify_dicom_interop.py --fixtures "$SANIKEY_FIXTURES"
```

Il primo comando crea una cartella temporanea nuova. Il secondo esegue i test
Rust il cui nome contiene `media_` e vi conserva le fixture sintetiche. Il
terzo esegue tre
controlli indipendenti: apertura del DICOMDIR generato e del riferimento
sintetico, comportamento del recorder `ENCAP DOC` quando manca il MIME type,
e comportamento del recorder `STUDY` con e senza `StudyTime`.

Esito atteso:

```text
Controlli DICOM indipendenti superati.
```

Se il secondo comando fallisce, risolvere prima il fallimento Rust: le fixture
potrebbero essere assenti o incomplete. Se il terzo fallisce, conservare
l'errore prodotto e verificare la versione installata (`pydicom` deve essere
3.0.2) e i file nella directory indicata da `SANIKEY_FIXTURES`. Eliminare la directory
temporanea solo dopo aver conservato eventuali evidenze necessarie.
