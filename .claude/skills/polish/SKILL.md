---
name: polish
description: Clean up the current change, then check it for bugs.
disable-model-invocation: true
---

Run these skills in order, on the current change:

1. `simplify`
2. `code-review` with `--fix`, after `simplify` so that it also checks what that
   changed.
