# Redazione delle credenziali negli URL — 2026-11-29

Una revisione ha riprodotto con valori sintetici una fuga nel Trace: passando
come configurazione CLI un percorso con forma `https://utente:password@host`,
il testo dell'errore e le rappresentazioni dei percorsi conservavano l'userinfo.
Il comando falliva correttamente perché la configurazione non esisteva; il
problema riguardava il log, non l'esito del comando.

Il redattore comune oscura l'userinfo negli URL e nei riferimenti di autorità
riconoscibili (`scheme://` e `//` con delimitatore `@`); gestisce anche slash
escapati nel testo JSON. Oscurando l'intero userinfo protegge i componenti
percent-encoded. `TraceValue::path` omette il percorso che contiene un segreto
riconosciuto, preservando invece i percorsi non Unicode che non lo contengono.
Il valore effettivamente usato dall'applicazione rimane invariato.

I test sintetici del modulo `logging::trace` verificano testo, JSON, TOML,
slash escapati, URL ordinari, percorsi con userinfo e, su Unix, percorsi con
byte non UTF-8 sia con sia senza segreto. Il test CLI
`trace_redacts_url_userinfo_across_cli_and_core_config_boundaries` verifica la
propagazione della redazione attraverso CLI e core. La ripetizione della
riproduzione originale restituisce l'errore atteso per configurazione assente e
non contiene il marker sintetico nel log.

Questa regola riconosce una struttura specifica; non identifica credenziali
arbitrarie prive di una chiave o struttura riconoscibile. Le prove non
certificano ogni possibile serializzazione o sistema operativo.

Una revisione successiva ha riprodotto un'altra fuga sintetica: il valore di
un parametro URL la cui chiave `api_key` era percent-encoded compariva nel
Trace. Il redattore decodifica ora la chiave della query per classificarla e
oscura soltanto il valore sensibile, preservando i parametri non segreti. I
test coprono testo, JSON e path con codifica mista; la riproduzione CLI→core
con configurazione inesistente termina con l'errore atteso e senza marker nel
log. Questa prova non certifica tutte le possibili serializzazioni o codifiche.
