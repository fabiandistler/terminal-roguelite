#!/usr/bin/env bash
# CI glue, exercised directly by the GitHub workflow.
set -euo pipefail

uv sync --locked
uv run --locked ruff check .
uv run --locked ruff format --check .
uv run --locked ty check
uv run --locked pytest -q
