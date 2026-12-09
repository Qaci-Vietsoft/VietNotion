#!/usr/bin/env python3
"""Rà soát mọi `#### Scenario:` trong specs/ có một bài kiểm Rust tương ứng.

Chạy: uv run --quiet tools/scenario-coverage/check.py
"""

from __future__ import annotations

import argparse
import re
import sys
import unicodedata
from dataclasses import dataclass
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
DEFAULT_SPECS_DIR = REPO_ROOT / "openspec" / "specs"
DEFAULT_RUST_DIR = REPO_ROOT / "vietnotion"

SCENARIO_RE = re.compile(r"^####\s*Scenario:\s*(.+?)\s*$")
TEST_ATTR_RE = re.compile(r"^#\[\s*test\s*\]$")
TOKIO_TEST_ATTR_RE = re.compile(r"^#\[\s*tokio::test(\(.*\))?\s*\]$")
OTHER_ATTR_RE = re.compile(r"^#\[.*\]$")
FN_RE = re.compile(r"^(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)\s*[(<]")


def strip_diacritics(text: str) -> str:
    """Bỏ dấu tiếng Việt, kể cả đ/Đ không tách được bằng NFD."""
    text = text.replace("đ", "d").replace("Đ", "D")
    decomposed = unicodedata.normalize("NFD", text)
    without_marks = "".join(ch for ch in decomposed if unicodedata.category(ch) != "Mn")
    return unicodedata.normalize("NFC", without_marks)


def slugify(text: str) -> str:
    """Chuyển một chuỗi bất kỳ (có dấu, có dấu câu) thành snake_case ascii ổn định."""
    ascii_text = strip_diacritics(text).lower()
    slug = re.sub(r"[^a-z0-9]+", "_", ascii_text)
    slug = slug.strip("_")
    slug = re.sub(r"_+", "_", slug)
    return slug


def scenario_key(group_path: str, scenario_title: str) -> str:
    """Khóa ổn định: <đường dẫn nhóm chức năng>__<tên tình huống bỏ dấu, gạch dưới>."""
    return f"{slugify(group_path)}__{slugify(scenario_title)}"


@dataclass(frozen=True)
class ScenarioEntry:
    key: str
    title: str
    group_path: str
    file: Path
    line: int


@dataclass(frozen=True)
class TestEntry:
    name: str
    file: Path
    line: int


def find_scenarios(specs_dir: Path) -> list[ScenarioEntry]:
    entries: list[ScenarioEntry] = []
    if not specs_dir.is_dir():
        return entries
    for spec_file in sorted(specs_dir.glob("*/*/spec.md")):
        group_path = "/".join(spec_file.relative_to(specs_dir).parts[:-1])
        lines = spec_file.read_text(encoding="utf-8").splitlines()
        for line_no, line in enumerate(lines, start=1):
            match = SCENARIO_RE.match(line)
            if not match:
                continue
            title = match.group(1)
            entries.append(
                ScenarioEntry(
                    key=scenario_key(group_path, title),
                    title=title,
                    group_path=group_path,
                    file=spec_file,
                    line=line_no,
                )
            )
    return entries


def find_rust_tests(rust_dir: Path) -> list[TestEntry]:
    entries: list[TestEntry] = []
    if not rust_dir.is_dir():
        return entries
    for rs_file in sorted(rust_dir.rglob("*.rs")):
        if "/target/" in str(rs_file):
            continue
        lines = rs_file.read_text(encoding="utf-8").splitlines()
        pending_test = False
        for line_no, raw_line in enumerate(lines, start=1):
            line = raw_line.strip()
            if not line:
                continue
            if TEST_ATTR_RE.match(line) or TOKIO_TEST_ATTR_RE.match(line):
                pending_test = True
                continue
            if OTHER_ATTR_RE.match(line) or line.startswith("//"):
                continue
            fn_match = FN_RE.match(line)
            if fn_match:
                if pending_test:
                    entries.append(TestEntry(name=fn_match.group(1), file=rs_file, line=line_no))
                pending_test = False
                continue
            pending_test = False
    return entries


def run(specs_dir: Path, rust_dir: Path, allow_missing: int) -> int:
    scenarios = find_scenarios(specs_dir)
    if not scenarios:
        print(f"Không thấy tình huống nào trong {specs_dir} — kiểm lại đường dẫn specs/.")
        return 1

    if not rust_dir.is_dir():
        print(f"Chưa có mã nguồn Rust ở {rust_dir} — coi như 0 bài kiểm được tìm thấy.\n")

    tests = find_rust_tests(rust_dir)
    test_names = {t.name for t in tests}

    scenario_keys = {s.key for s in scenarios}
    missing = [s for s in scenarios if s.key not in test_names]
    orphan_tests = [t for t in tests if t.name not in scenario_keys]

    covered = len(scenarios) - len(missing)

    print(f"=== Tình huống chưa có bài kiểm ({len(missing)}) ===")
    if missing:
        for s in missing:
            rel = s.file.relative_to(REPO_ROOT) if s.file.is_relative_to(REPO_ROOT) else s.file
            print(f"  {s.key}")
            print(f"    tình huống: \"{s.title}\" ({rel}:{s.line})")
    else:
        print("  (không có)")
    print()

    print(f"=== Bài kiểm không ứng với tình huống nào ({len(orphan_tests)}) ===")
    if orphan_tests:
        for t in orphan_tests:
            rel = t.file.relative_to(REPO_ROOT) if t.file.is_relative_to(REPO_ROOT) else t.file
            print(f"  {t.name} ({rel}:{t.line})")
    else:
        print("  (không có)")
    print()

    print(f"phủ {covered}/{len(scenarios)} tình huống")

    if len(missing) > allow_missing:
        print(
            f"\nThiếu {len(missing)} bài kiểm, vượt mức cho phép --allow-missing {allow_missing}."
        )
        return 1
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--specs-dir",
        type=Path,
        default=DEFAULT_SPECS_DIR,
        help="Thư mục chứa <nhóm>/<capability>/spec.md (mặc định: openspec/specs/)",
    )
    parser.add_argument(
        "--rust-dir",
        type=Path,
        default=DEFAULT_RUST_DIR,
        help="Thư mục mã nguồn Rust cần quét (mặc định: vietnotion/)",
    )
    parser.add_argument(
        "--allow-missing",
        type=int,
        default=0,
        help="Số tình huống chưa có bài kiểm được tạm chấp nhận mà không fail CI",
    )
    args = parser.parse_args(argv)
    return run(args.specs_dir, args.rust_dir, args.allow_missing)


if __name__ == "__main__":
    sys.exit(main())
