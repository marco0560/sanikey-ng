# SaniKey-ng

SaniKey-ng è un programma scritto in Rust per organizzare documenti e dati
sanitari, preparare archivi per più persone e creare una consultazione offline
su chiavetta USB. Il repository del progetto è
[marco0560/sanikey-ng](https://github.com/marco0560/sanikey-ng).

Il generatore comprende un'applicazione desktop e una riga di comando. Le
pagine generate si aprono tramite `index.html`, senza richiedere un servizio
online o l'installazione del generatore sul computer di consultazione.
Le copie e le anteprime non sostituiscono i documenti originali; le anteprime
DICOM non sono diagnostiche.

## Uso e installazione

La guida integrata descrive la configurazione, l'organizzazione dei dati, la
build e la preparazione della chiavetta. Le istruzioni per installazione,
dipendenze esterne e dati locali sono in [Distribuzione](docs/deployment.md).
Le funzionalità e le verifiche disponibili differiscono fra sistemi: la
preparazione e la copia USB integrate nella GUI sono attualmente per Linux;
Windows e macOS richiedono ulteriori prove operative. Non è stata dimostrata
una qualifica generale su tutte le piattaforme o su chiavette fisiche.

## Documentazione tecnica

- [Contratto del prodotto](docs/product-contract.md) e [architettura](docs/architecture.md).
- [Contribuire e verificare](CONTRIBUTING.md).
- [Stato delle attività di sviluppo](docs/migration/ledger.md).
- [Decisioni architetturali](docs/decisions/README.md).

## Dati e licenza

Il repository pubblico contiene codice, documentazione e dati di prova
sintetici. Documenti sanitari, configurazioni personali, build e log operativi
devono restare privati.

Il programma è distribuito con [licenza MIT](LICENSE); gli asset e le
dipendenze mantengono le rispettive licenze e attribuzioni.
