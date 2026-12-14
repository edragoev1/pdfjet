#!/usr/bin/env python3
"""Compares the public API of the four ports at a tag and in this checkout,
the lists check-api.sh writes, and prints what is gone (-), changed (~) and
added (+) in each. A line marked deprecated, [Obsolete] or [deprecated], or a
Swift initializer made a convenience one of the same signature, or a Go
function whose last parameter was made variadic (gap float32 now gap
...float32, which every call of it still compiles with), is changed rather
than gone and added, and does not fail the check.

    python3 util/compare-api.py build/check-api v9.1.5
"""
import os
import re
import sys

work, base = sys.argv[1], sys.argv[2]

# The removals CHANGELOG.md records as made on purpose, each as "port: line"
# as this script prints it after its "- ": they are listed, and do not fail
# the check.
ALLOWED = os.path.join(os.path.dirname(os.path.abspath(__file__)), "api-removed.txt")
allowed = set()
if os.path.exists(ALLOWED):
    with open(ALLOWED, encoding="utf-8") as f:
        allowed = {line.rstrip("\n") for line in f if line.strip() and not line.startswith("#")}


def key(line, port):
    """The line without the marks that change no signature."""
    line = re.sub(r"^\[(Obsolete|deprecated)\] |\bconvenience ", "", line)
    if port == "go":
        # The last parameter made variadic: a call with it, or with one more
        # value, compiles as before (TextFlow.AddParagraphs, 9.2.6)
        line = re.sub(r"(\w+ )\.\.\.([^,()]+\)[^()]*)$", r"\1\2", line)
    return line


gone = False
for port in ["java", "go", "dotnet", "swift"]:
    with open(f"{work}/base-api/{port}.txt") as f:
        old = set(f.read().splitlines()) - {""}
    with open(f"{work}/head-api/{port}.txt") as f:
        new = set(f.read().splitlines()) - {""}
    old_keys = {key(line, port): line for line in old - new}
    new_keys = {key(line, port): line for line in new - old}
    changed = sorted(k for k in old_keys if k in new_keys)
    removed = sorted(old_keys[k] for k in old_keys if k not in new_keys)
    added = sorted(new_keys[k] for k in new_keys if k not in old_keys)
    print(f"\n=== {port}: {len(removed)} gone (-), {len(changed)} changed (~), {len(added)} added (+) since {base}")
    for line in removed:
        print(("- (recorded in api-removed.txt) " if f"{port}: {line}" in allowed else "- ") + line)
    for k in changed:
        print("~ " + old_keys[k])
        print("    now " + new_keys[k])
    for line in added:
        print("+ " + line)
    gone = gone or any(f"{port}: {line}" not in allowed for line in removed)

print()
if gone:
    print(f"Some of the API of {base} is gone (-): goal 6 allows none.")
    sys.exit(1)
print(f"Nothing of {base} is gone. Hold what is added (+) and changed (~) against what CHANGELOG.md lists (see 'The public API' in TODO.md).")
