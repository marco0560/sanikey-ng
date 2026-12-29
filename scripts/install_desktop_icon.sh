#!/bin/sh
# Installa o verifica l'integrazione desktop Linux di SaniKey.
set -eu

usage() {
    cat <<'EOF'
Uso: scripts/install_desktop_icon.sh [--check | --dry-run] [--binary PERCORSO]

Senza opzioni compila la GUI in modalità release e installa in /usr/local
il programma, la voce desktop e l'icona SaniKey. Sono richiesti Cargo, la
toolchain del progetto e sudo, salvo esecuzione come root. I file SaniKey
eventualmente già presenti nei tre percorsi di destinazione sono sostituiti.

  --binary PERCORSO  Usa un eseguibile già compilato, senza avviare Cargo.
  --check            Controlla l'installazione senza modificarla. Se disponibile,
                     confronta anche il binario con quello release del checkout.
  --dry-run          Mostra cosa verrebbe eseguito, senza compilare o installare.
  -h, --help         Mostra questo aiuto.

Su KDE/Wayland chiudi le istanze già aperte e avvia SaniKey dal menu
applicazioni; verifica l'icona nella finestra e nella taskbar. --check non
può verificare l'aspetto grafico né dimostrare la corretta integrazione Plasma.
Se l'installazione si interrompe, correggi l'errore e ripeti il comando;
--check segnala file mancanti o diversi dal checkout.
EOF
}

fail() { printf 'Errore: %s\n' "$*" >&2; exit 1; }
require() { command -v "$1" >/dev/null 2>&1 || fail "comando richiesto non trovato: $1"; }

mode=install
binary_arg=
while [ "$#" -gt 0 ]; do
    case "$1" in
        -h|--help) usage; exit 0 ;;
        --check|--dry-run)
            [ "$mode" = install ] || fail 'scegliere una sola modalità tra --check e --dry-run'
            case "$1" in --check) mode=check ;; *) mode=dry-run ;; esac
            ;;
        --binary)
            [ "$#" -ge 2 ] || fail 'manca il percorso dopo --binary'
            [ -z "$binary_arg" ] || fail '--binary specificato più volte'
            [ -n "$2" ] || fail 'il percorso dopo --binary è vuoto'
            binary_arg=$2
            shift
            ;;
        *) fail "opzione sconosciuta: $1" ;;
    esac
    shift
done

require dirname
require uname
require cmp
require grep
[ "$(uname -s)" = Linux ] || fail 'questo script supporta solo Linux'
script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd -P)
repo_root=$(CDPATH= cd -- "$script_dir/.." && pwd -P)
desktop_source=$repo_root/packaging/linux/org.sanikey.SaniKeyNG.desktop
icon_source=$repo_root/crates/sanikey-desktop/assets/sanikey-icon.png
binary=${binary_arg:-$repo_root/target/release/sanikey-desktop}
desktop_target=/usr/local/share/applications/org.sanikey.SaniKeyNG.desktop
icon_target=/usr/local/share/icons/hicolor/256x256/apps/org.sanikey.SaniKeyNG.png
binary_target=/usr/local/bin/sanikey-desktop

[ -r "$desktop_source" ] || fail 'file desktop sorgente non leggibile'
[ -r "$icon_source" ] || fail 'icona sorgente non leggibile'
grep -Fxq "Exec=$binary_target" "$desktop_source" || fail 'Exec nella voce desktop non coincide con il percorso di installazione'
grep -Fxq 'Icon=org.sanikey.SaniKeyNG' "$desktop_source" || fail "nome dell'icona nella voce desktop non coerente"
if command -v desktop-file-validate >/dev/null 2>&1; then
    desktop-file-validate "$desktop_source" || fail 'file desktop sorgente non valido'
else
    printf '%s\n' 'Nota: desktop-file-validate non disponibile; validazione formale saltata.'
fi

check_installed() {
    [ -x "$binary_target" ] || fail "eseguibile installato mancante o non eseguibile: $binary_target"
    [ -f "$desktop_target" ] || fail "voce desktop mancante: $desktop_target"
    [ -f "$icon_target" ] || fail "icona mancante: $icon_target"
    cmp -s "$desktop_source" "$desktop_target" || fail 'la voce desktop installata differisce dal checkout'
    cmp -s "$icon_source" "$icon_target" || fail "l'icona installata differisce dal checkout"
    if [ -f "$binary" ]; then
        [ -x "$binary" ] || fail "binario di confronto non eseguibile: $binary"
        cmp -s "$binary" "$binary_target" || fail "il binario installato differisce da $binary"
        printf '%s\n' 'Binario installato identico al binario di confronto.'
    elif [ -n "$binary_arg" ]; then
        fail "binario di confronto non trovato: $binary"
    else
        printf '%s\n' 'Binario release del checkout assente: confronto del binario non eseguito.'
    fi
    if command -v desktop-file-validate >/dev/null 2>&1; then
        desktop-file-validate "$desktop_target" || fail 'voce desktop installata non valida'
    fi
    printf '%s\n' 'File installati verificati. Verifica ora finestra e taskbar dal menu Plasma.'
}

if [ "$mode" = check ]; then
    check_installed
    exit 0
fi

require install
require id
if [ -n "$binary_arg" ]; then
    [ -f "$binary" ] && [ -x "$binary" ] || fail "binario non trovato o non eseguibile: $binary"
else
    require cargo
fi
if [ "$(id -u)" -eq 0 ]; then
    use_sudo=false
else
    require sudo
    use_sudo=true
fi

if [ "$mode" = dry-run ]; then
    if [ -z "$binary_arg" ]; then
        printf 'Compilazione: cargo build --release --locked -p sanikey-desktop (in %s)\n' "$repo_root"
    fi
    printf 'Installazione: %s -> %s\n' "$binary" "$binary_target"
    printf 'Installazione: %s -> %s\n' "$desktop_source" "$desktop_target"
    printf 'Installazione: %s -> %s\n' "$icon_source" "$icon_target"
    printf '%s\n' 'Nessun file è stato modificato.'
    exit 0
fi

if [ -z "$binary_arg" ]; then
    (cd "$repo_root" && cargo build --release --locked -p sanikey-desktop)
fi
[ -f "$binary" ] && [ -x "$binary" ] || fail "binario compilato non trovato o non eseguibile: $binary"
if [ "$use_sudo" = true ]; then
    sudo -v
    sudo install -Dm755 "$binary" "$binary_target"
    sudo install -Dm644 "$desktop_source" "$desktop_target"
    sudo install -Dm644 "$icon_source" "$icon_target"
else
    install -Dm755 "$binary" "$binary_target"
    install -Dm644 "$desktop_source" "$desktop_target"
    install -Dm644 "$icon_source" "$icon_target"
fi
check_installed
if [ "$use_sudo" = true ] && command -v kbuildsycoca6 >/dev/null 2>&1; then
    kbuildsycoca6 --noincremental || printf '%s\n' 'Aggiornamento cache Plasma fallito: riprovare come utente grafico.' >&2
else
    printf '%s\n' 'Se necessario, aggiorna la cache come utente grafico: kbuildsycoca6 --noincremental'
fi
