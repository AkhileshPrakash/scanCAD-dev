#!/usr/bin/env python3
"""Independent Python ezdxf structural & apparel-dialect validator (QA-only).

NEVER bundled into the desktop runtime or installers. Requires `ezdxf` (MIT, e.g. 1.4.5)
installed inside an isolated QA virtualenv (`python3 -m venv .venv-qa && .venv-qa/bin/pip install ezdxf==1.4.5`).

Usage:
  python3 qa/dxf/verify_dxf.py path/to/sample.dxf [--dialect aama|astm|generic] [--expected-pieces N] [--strict] [--json out.json]
  python3 qa/dxf/verify_dxf.py --self-test

Exit codes:
  0: audit passed
  1: audit/contract failure
  2: invalid CLI arguments or missing input file
  3: ezdxf not installed (BLOCKED / NOT_RUN)
"""

from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path
from typing import Any

# Starting provisional layer conventions matching crates/apparel-dxf/src/{aama,astm}.rs
# (UNVERIFIED against licensed Optitex PDS 25 until owner sample testing completes).
EXPECTED_CORE_LAYERS = {
    "aama": {"1"},
    "astm": {"1"},
    "generic": set(),
}
KNOWN_APPAREL_LAYERS = {"1", "4", "7", "8", "11", "13", "14", "15", "19"}
SCALE_TOL = 1e-6


def _is_finite_pt(pt: Any) -> bool:
    try:
        return math.isfinite(float(pt[0])) and math.isfinite(float(pt[1]))
    except (TypeError, ValueError, IndexError):
        return False


def _update_bounds(bounds: list[float] | None, x: float, y: float) -> list[float]:
    if bounds is None:
        return [x, y, x, y]
    return [min(bounds[0], x), min(bounds[1], y), max(bounds[2], x), max(bounds[3], y)]


def _check_entity_geometry(entity: Any, bounds: list[float] | None, errors: list[str]) -> list[float] | None:
    etype = entity.dxftype()
    dxf = entity.dxf
    if etype == "LINE":
        for attr in ("start", "end"):
            pt = getattr(dxf, attr)
            if not _is_finite_pt(pt):
                errors.append(f"NON_FINITE_COORD: LINE {attr} is non-finite")
                continue
            bounds = _update_bounds(bounds, float(pt[0]), float(pt[1]))
    elif etype == "POLYLINE":
        for v in entity.vertices:
            pt = v.dxf.location
            if not _is_finite_pt(pt):
                errors.append("NON_FINITE_COORD: POLYLINE vertex is non-finite")
                continue
            bounds = _update_bounds(bounds, float(pt[0]), float(pt[1]))
    elif etype == "LWPOLYLINE":
        for pt in entity.get_points("xy"):
            if not _is_finite_pt(pt):
                errors.append("NON_FINITE_COORD: LWPOLYLINE vertex is non-finite")
                continue
            bounds = _update_bounds(bounds, float(pt[0]), float(pt[1]))
    elif etype == "CIRCLE":
        c = dxf.center
        r = float(dxf.radius)
        if not _is_finite_pt(c) or not math.isfinite(r) or r <= 0.0:
            errors.append(f"INVALID_CIRCLE: center={c} radius={r}")
        else:
            cx, cy = float(c[0]), float(c[1])
            bounds = _update_bounds(bounds, cx - r, cy - r)
            bounds = _update_bounds(bounds, cx + r, cy + r)
    elif etype == "POINT":
        pt = dxf.location
        if not _is_finite_pt(pt):
            errors.append("NON_FINITE_COORD: POINT location is non-finite")
        else:
            bounds = _update_bounds(bounds, float(pt[0]), float(pt[1]))
    elif etype == "TEXT":
        pt = dxf.insert
        if not _is_finite_pt(pt):
            errors.append("NON_FINITE_COORD: TEXT insert is non-finite")
    return bounds


def run_self_test() -> int:
    """Zero-dependency check verifying helper logic and argument parsing."""
    assert _is_finite_pt((1.0, 2.0))
    assert not _is_finite_pt((float("nan"), 0.0))
    assert not _is_finite_pt((float("inf"), 1.0))
    b = _update_bounds(None, 10.0, 20.0)
    b = _update_bounds(b, 110.0, 220.0)
    assert b == [10.0, 20.0, 110.0, 220.0], b
    assert EXPECTED_CORE_LAYERS["aama"] == {"1"}
    assert EXPECTED_CORE_LAYERS["astm"] == {"1"}
    print("OK: verify_dxf.py self-test passed (ezdxf parser not exercised here).")
    return 0


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Independent ezdxf validator for scanCAD by Nexvora")
    parser.add_argument("dxf_file", nargs="?", help="Path to DXF file to validate")
    parser.add_argument("--dialect", choices=["aama", "astm", "generic"], default="generic")
    parser.add_argument("--expected-pieces", type=int, default=None)
    parser.add_argument("--strict", action="store_true", help="Fail if auditor.fixes is non-empty")
    parser.add_argument("--json", dest="json_out", default=None, help="Optional JSON report path")
    parser.add_argument("--self-test", action="store_true", help="Run zero-dependency helper self-test")
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(sys.argv[1:] if argv is None else argv)
    if args.self_test:
        return run_self_test()
    if not args.dxf_file:
        print("usage: verify_dxf.py <file.dxf> [--dialect aama|astm|generic] [--expected-pieces N] [--strict] [--json out.json]", file=sys.stderr)
        return 2

    target = Path(args.dxf_file)
    if not target.exists():
        print(f"error: file not found: {target}", file=sys.stderr)
        return 2

    try:
        import ezdxf  # type: ignore
    except ImportError:
        print("BLOCKED: ezdxf is not installed in this Python environment.", file=sys.stderr)
        print("Install in isolated QA venv: python3 -m venv .venv-qa && .venv-qa/bin/pip install ezdxf==1.4.5", file=sys.stderr)
        return 3

    doc = ezdxf.readfile(str(target))
    auditor = doc.audit()
    block_map = {b.name: b for b in doc.blocks if not b.name.startswith("*")}
    blocks = sorted(block_map.keys())
    inserts = list(doc.modelspace().query("INSERT"))

    errors: list[str] = []
    warnings: list[str] = []
    layers_seen: set[str] = set()
    bounds: list[float] | None = None
    insert_summaries: list[dict[str, Any]] = []

    if args.dialect in ("aama", "astm") and doc.dxfversion != "AC1009":
        warnings.append(f"Expected AC1009 (R12) for {args.dialect.upper()} draft, got {doc.dxfversion}")

    for err in auditor.errors:
        errors.append(f"AUDIT_ERROR: {err}")
    if args.strict and auditor.fixes:
        for fix in auditor.fixes:
            errors.append(f"AUDIT_FIX_STRICT: {fix}")

    if args.expected_pieces is not None and len(blocks) != args.expected_pieces:
        errors.append(f"PIECE_COUNT_MISMATCH: expected {args.expected_pieces}, found {len(blocks)}")
    if not inserts:
        errors.append("NO_MODELSPACE_INSERTS: expected at least one piece INSERT")

    for ins in inserts:
        name = str(ins.dxf.name)
        sx = float(getattr(ins.dxf, "xscale", 1.0))
        sy = float(getattr(ins.dxf, "yscale", 1.0))
        sz = float(getattr(ins.dxf, "zscale", 1.0))
        ins_pt = getattr(ins.dxf, "insert", (0.0, 0.0, 0.0))
        tx, ty = float(ins_pt[0]), float(ins_pt[1])
        ok_scale = (
            abs(sx - 1.0) <= SCALE_TOL
            and abs(sy - 1.0) <= SCALE_TOL
            and abs(sz - 1.0) <= SCALE_TOL
        )
        if not ok_scale:
            errors.append(f"NON_UNIT_SCALE: INSERT '{name}' has scale=({sx}, {sy}, {sz})")
        if name not in block_map:
            errors.append(f"DANGLING_INSERT: INSERT '{name}' references missing block")
        insert_summaries.append({"block": name, "insert_mm": [tx, ty], "scale": [sx, sy, sz], "unit_scale": ok_scale})

    world_bounds: list[float] | None = None
    block_local_bounds: dict[str, list[float] | None] = {}
    for bname, blk in block_map.items():
        if len(blk) == 0:
            errors.append(f"EMPTY_BLOCK: block '{bname}' has zero entities")
        lb: list[float] | None = None
        for ent in blk:
            layers_seen.add(str(ent.dxf.layer))
            lb = _check_entity_geometry(ent, lb, errors)
        block_local_bounds[bname] = lb
        if lb is not None:
            bounds = _update_bounds(bounds, lb[0], lb[1])
            bounds = _update_bounds(bounds, lb[2], lb[3])

    for ins_info in insert_summaries:
        lb = block_local_bounds.get(ins_info["block"])
        if lb is not None:
            tx, ty = ins_info["insert_mm"]
            sx, sy, _ = ins_info["scale"]
            world_bounds = _update_bounds(world_bounds, lb[0] * sx + tx, lb[1] * sy + ty)
            world_bounds = _update_bounds(world_bounds, lb[2] * sx + tx, lb[3] * sy + ty)

    for ent in doc.modelspace():
        if ent.dxftype() != "INSERT":
            layers_seen.add(str(ent.dxf.layer))
            bounds = _check_entity_geometry(ent, bounds, errors)
            world_bounds = _check_entity_geometry(ent, world_bounds, [])

    req_layers = EXPECTED_CORE_LAYERS.get(args.dialect, set())
    missing_layers = sorted(req_layers - layers_seen)
    if missing_layers:
        errors.append(f"MISSING_REQUIRED_LAYERS: {missing_layers} for dialect={args.dialect}")

    unknown_apparel = sorted(l for l in layers_seen if args.dialect in ("aama", "astm") and l not in KNOWN_APPAREL_LAYERS and l != "0")
    if unknown_apparel:
        warnings.append(f"NON_STANDARD_LAYERS: {unknown_apparel}")

    width_mm = (bounds[2] - bounds[0]) if bounds else None
    height_mm = (bounds[3] - bounds[1]) if bounds else None
    world_w_mm = (world_bounds[2] - world_bounds[0]) if world_bounds else None
    world_h_mm = (world_bounds[3] - world_bounds[1]) if world_bounds else None

    report = {
        "schema": 1,
        "tool": "qa/dxf/verify_dxf.py",
        "ezdxf_version": getattr(ezdxf, "__version__", "unknown"),
        "file": str(target),
        "dialect": args.dialect,
        "dxfversion": doc.dxfversion,
        "strict": args.strict,
        "valid": len(errors) == 0,
        "audit_errors": len(auditor.errors),
        "audit_fixes": len(auditor.fixes),
        "piece_blocks": blocks,
        "piece_count": len(blocks),
        "modelspace_inserts": len(inserts),
        "inserts": insert_summaries,
        "layers_seen": sorted(layers_seen),
        "bounds_mm": bounds,
        "width_mm": width_mm,
        "height_mm": height_mm,
        "world_bounds_mm": world_bounds,
        "world_width_mm": world_w_mm,
        "world_height_mm": world_h_mm,
        "block_local_bounds_mm": block_local_bounds,
        "warnings": warnings,
        "errors": errors,
        "optitex_status": "UNVERIFIED (independent ezdxf audit is NOT equivalent to licensed Optitex PDS 25 import)",
    }

    print(f"file: {target}")
    print(f"ezdxf_version: {report['ezdxf_version']}")
    print(f"dialect: {args.dialect} | dxfversion: {doc.dxfversion}")
    print(f"audit_errors: {len(auditor.errors)} | audit_fixes: {len(auditor.fixes)} | strict: {args.strict}")
    print(f"piece_blocks: {len(blocks)} -> {blocks}")
    print(f"modelspace_inserts: {len(inserts)}")
    print(f"layers_seen: {sorted(layers_seen)}")
    if width_mm is not None and height_mm is not None:
        print(f"bounds_mm: {bounds} ({width_mm:.3f} x {height_mm:.3f} mm)")
    if world_w_mm is not None and world_h_mm is not None:
        print(f"world_bounds_mm: {world_bounds} ({world_w_mm:.3f} x {world_h_mm:.3f} mm)")
    for w in warnings:
        print(f"WARN: {w}")
    for e in errors:
        print(f"ERROR: {e}", file=sys.stderr)

    if args.json_out:
        out_path = Path(args.json_out)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")

    return 0 if report["valid"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
