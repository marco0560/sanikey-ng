#!/bin/sh
# Esegue i controlli documentali di sviluppo dalla radice del repository.
set -eu

python3 -B -m unittest scripts.test_check_publishable
python3 scripts/check_publishable.py
