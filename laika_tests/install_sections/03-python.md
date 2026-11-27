# Python

## Install & download

[Python](https://www.python.org/downloads/) 3.10+, then uv.

**Windows:**

```bash
winget install astral-sh.uv
```

**macOS / Linux:**

```bash
curl -LsSf https://astral.sh/uv/install.sh | sh
```

## Create env & run tests

**Windows:**

```bash
uv venv uvlaika
uvlaika\Scripts\activate
uv pip install -e laika_py pytest
python -m laika_py.point_test
```

**macOS / Linux:**

```bash
uv venv uvlaika
source uvlaika/bin/activate
uv pip install -e laika_py pytest
python -m laika_py.point_test
```
