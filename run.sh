#!/bin/bash
# Compila ed esegue Nimbus4Linux in foreground passando gli argomenti.
# Esempi:
#   ./run.sh --list
#   ./run.sh --dump
#   ./run.sh            (avvio normale)
set -e
cd "$(dirname "$0")"
cargo build --release
exec ./target/release/nimbus4linux "$@"
