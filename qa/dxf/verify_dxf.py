#!/usr/bin/env python3
"""Independent Python ezdxf structural audit (QA-only — NEVER bundled into desktop runtime).

Usage:
  python3 qa/dxf/verify_dxf.py path/to/sample.dxf

Requires `ezdxf` installed inside an isolated QA virtualenv.
Never treat writer self-checks as equivalent to this independent parser or Optitex PDS 25 import.
"""
import sys
from pathlib import Path


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: verify_dxf.py <file.dxf>", file=sys.stderr)
        return 1

    target = Path(sys.argv[1])
    if not target.exists():
        print(f"error: file not found: {target}", file=sys.stderr)
        return 2

    try:
        import ezdxf  # type: ignore
    except ImportError:
        print("BLOCKED: ezdxf is not installed in this Python environment.", file=sys.stderr)
        print("Install in isolated QA venv: python3 -m venv .venv && .venv/bin/pip install ezdxf", file=sys.stderr)
        return 3

    doc = ezdxf.readfile(str(target))
    auditor = doc.audit()
    blocks = [b.name for b in doc.blocks if not b.name.startswith("*")]
    inserts = list(doc.modelspace().query("INSERT"))

    print(f"file: {target}")
    print(f"dxfversion: {doc.dxfversion}")
    print(f"audit_errors: {len(auditor.errors)}")
    print(f"audit_fixes: {len(auditor.fixes)}")
    print(f"piece_blocks: {len(blocks)} -> {blocks}")
    print(f"modelspace_inserts: {len(inserts)}")

    for err in auditor.errors:
        print(f"AUDIT_ERROR: {err}", file=sys.stderr)

    return 1 if auditor.errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
