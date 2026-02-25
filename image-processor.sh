#!/bin/sh
cd "$(readlink -e "$(dirname "$0")")" && cargo run --release --bin image-processor -- "$@"
