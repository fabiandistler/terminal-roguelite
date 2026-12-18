FROM ghcr.io/astral-sh/uv:0.13.4 AS uv
FROM python:3.14-slim AS build
COPY --from=uv /uv /usr/local/bin/uv
ENV UV_PYTHON_DOWNLOADS=never UV_LINK_MODE=copy
WORKDIR /app
COPY pyproject.toml uv.lock README.md ./
COPY src/ src/
RUN uv sync --locked --no-dev --no-editable

FROM build AS test
COPY ci.sh ./
COPY tests/ tests/
RUN bash ci.sh

FROM python:3.14-slim AS runtime
WORKDIR /app
COPY --from=build /app/.venv /app/.venv
USER 65532:65532
EXPOSE 8000
ENTRYPOINT ["/app/.venv/bin/terminal-roguelite-web", "--host", "0.0.0.0"]
