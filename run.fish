#!/usr/bin/env fish
# Compila ed esegue Nimbus4Linux in foreground passando gli argomenti.
# Esempi:
#   ./run.fish --list      elenca i dispositivi HID
#   ./run.fish --layout    dump del report descriptor HID
#   ./run.fish --battery   legge i feature report (batteria)
#   ./run.fish --dump      stampa i report HID grezzi
#   ./run.fish             (avvio normale)
cd (dirname (status filename))
cargo build --release
or exit 1
exec ./target/release/nimbus4linux $argv
