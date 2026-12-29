# Verifica del branding del frontend offline

La modifica richiesta identifica il generatore come SaniKey-ng nei titoli,
nelle informazioni e nel collegamento al repository delle pagine generate.
I nomi tecnici dei file e le interfacce JavaScript esistenti sono conservati.
La baseline Python registrata in `baseline.toml` non è stata modificata.
La vecchia ricevuta P09.03 documenta un confronto storico e non attesta che
gli asset attuali siano identici alla baseline Python.

La fixture Rust degli asset viene aggiornata per i tre file intenzionalmente
modificati; le altre impronte e i file vendorizzati rimangono invariati.

| File | SHA-256 precedente | SHA-256 aggiornato |
| --- | --- | --- |
| `index.html.template` | `b735be71fbe0a98164e8f93df7afe635ad718c4ad665aa30db194c9c96c5e57d` | `112c8f1c8ef65ca1ba6ede54e02da0aef1dbb187443a7df7089eba1dcc070d91` |
| `app.js` | `fc81d9e181a0c79ce80f27884273c3b5e47df175e3670a0c9264b9aa21450a7a` | `b41177a9e603ef83e1914d2b792b5edc89fbe46d0aa73f1286b45e8b95e32eee` |
| `style.css` | `973b350730657d86fa97d4ecedfbeacc1cac17f7b9669ed9b55cdc3e29e75f79` | `8043f0326e83452f35787d757e7f9df30fa30d3b2ba41dacefb437b62a39c2b4` |

Il test browser sintetico `frontend::tests::chromium_opens_offline_pages_and_exercises_chart_flows`
ha verificato il funzionamento offline, titolo, nome e collegamento del
frontend oltre ai grafici. Il primo avvio nel sandbox non ha creato la directory
temporanea del profilo Chrome; la stessa prova fuori sandbox è passata. Questa
prova automatica non qualifica l'aspetto visivo, altri browser o supporti USB
fisici.

L'icona PNG senza testo è la stessa del desktop e viene aggiunta agli asset
del frontend; il marchio testuale visualizzato è SaniKey-ng.
