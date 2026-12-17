#!/usr/bin/env fish
# Compila ed esegue Nimbus4Linux in foreground passando gli argomenti.
# Esempi:
#   ./run.fish --list
#   ./run.fish --dump
#   ./run.fish            (avvio normale)
cd (dirname (status filename))
cargo build --release
or exit 1
exec ./target/release/nimbus4linux $argv
