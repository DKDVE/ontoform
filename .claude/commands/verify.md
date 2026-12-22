---
description: Run the full quality gate (fmt, clippy, tests) and fix what fails.
---

Run `bash .claude/scripts/verify.sh` from the repository root.

- If it passes, reply with its summary line and stop.
- If it fails, read the first failing step's output, fix the cause in the code (never by weakening a test, adding `#[allow(...)]`, or re-recording a committed replay cache), and run it again. Stop after three rounds and report what still fails.
