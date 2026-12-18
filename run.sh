#!/bin/bash
# Compila ed esegue Nimbus4Linux in foreground passando gli argomenti.
# Esempi:
#   ./run.sh --list      elenca i dispositivi HID
#   ./run.sh --layout    dump del report descriptor HID
#   ./run.sh --battery   legge i feature report (batteria)
#   ./run.sh --dump      stampa i report HID grezzi
#   ./run.sh             (avvio normale)
set -e
cd "$(dirname "$0")"
cargo build --release
exec ./target/release/nimbus4linux "$@"
