#!/usr/bin/env bash
# Record docs/images/demo.gif in a disposable copy of examples/python.
# Run it with `mise run demo`, which builds `mh` and installs VHS.
set -euo pipefail

project=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
sandbox=$(mktemp -d "${TMPDIR:-/tmp}/mise-hooks-demo.XXXXXXXX")
trap 'rm -rf -- "$sandbox"' EXIT

# The configuration of whoever records must not change the result.
for key in ${!GIT_@}; do
  unset "$key"
done
unset BASH_ENV ENV PROMPT_COMMAND NO_COLOR MISE_ENV
export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
export GIT_AUTHOR_NAME="Ada Lovelace" GIT_AUTHOR_EMAIL=ada@example.com
export GIT_COMMITTER_NAME="$GIT_AUTHOR_NAME" GIT_COMMITTER_EMAIL="$GIT_AUTHOR_EMAIL"
export MISE_GLOBAL_CONFIG_FILE="$sandbox/global.toml" MISE_TRUSTED_CONFIG_PATHS="$sandbox"
export PATH="$project/target/debug:$PATH"
export DEMO_REPO="$sandbox/greeting"

cp -r "$project/examples/python" "$DEMO_REPO"
(
  cd "$DEMO_REPO"
  # Shorter patterns, so that the file fits on the screen.
  cat > mise.toml <<'CFG'
[tools]
ruff = "latest"

[tasks.format]
run = "ruff format"
sources = ["src/**/*.py"]
tags = ["hook:pre-commit"]

[tasks.lint]
run = "ruff check"
wait_for = "format"
sources = ["src/**/*.py"]
tags = ["hook:pre-commit"]

[tasks.tests]
run = "python -m unittest discover tests"
tags = ["hook:pre-commit", "hook:files:none"]
CFG
  # Slow enough to view the list of the running tasks.
  cat > tests/test_greeting.py <<'PY'
import sys
import time
import unittest

sys.path.insert(0, "src")


class GreetingTest(unittest.TestCase):
    def test_the_name_is_in_the_greeting(self):
        from greeting import greet

        time.sleep(3)
        self.assertIn("Ada", greet("Ada"))
PY
  git init --quiet --initial-branch=main
  git add .
  git commit --quiet -m "Initial commit"
  # Download the tools before the recording.
  mise install --quiet
  printf 'import os\n\n\ndef greet(name):\n    return f"Good morning {name}"\n' > src/greeting.py
)

cd "$project"
vhs validate docs/vhs/demo.tape
vhs docs/vhs/demo.tape
gifsicle -O3 --lossy=80 --colors 64 docs/images/demo.gif -o docs/images/demo.gif
