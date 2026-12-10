#!/usr/bin/env python3
"""Chạy xác minh tự động bốn tầng cho VietNotion:
1. Functional Testing (unit, integration, scenario coverage, OpenSpec)
2. System Testing (migrate up, chạy server thật, /api/health, GET /, pii-shield-report release)
3. UI/UX Testing (kiểm cấu trúc HTML/a11y/UTF-8, và nếu có Orca browser thì kiểm trình duyệt thật ở desktop + mobile)
4. Red-Teaming baseline (chạy bộ red_team của pii-shield)

Ví dụ:
    uv run --quiet tools/verify/verify.py
    uv run --quiet tools/verify/verify.py --ci
    uv run --quiet tools/verify/verify.py --with-orca-browser --screenshot-out reports/ui-smoke.png
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.request
from dataclasses import dataclass
from html.parser import HTMLParser
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
VIETNOTION_DIR = REPO_ROOT / "vietnotion"
DEFAULT_ALLOW_MISSING = 156
MAX_P95_LATENCY_US = 5000.0


@dataclass
class CheckResult:
    layer: str
    name: str
    passed: bool
    detail: str


class HtmlAuditParser(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.lang: str | None = None
        self.in_title = False
        self.in_h1 = False
        self.titles: list[str] = []
        self.h1s: list[str] = []
        self.text_chunks: list[str] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        attr_map = dict(attrs)
        if tag == "html":
            self.lang = attr_map.get("lang")
        elif tag == "title":
            self.in_title = True
        elif tag == "h1":
            self.in_h1 = True

    def handle_endtag(self, tag: str) -> None:
        if tag == "title":
            self.in_title = False
        elif tag == "h1":
            self.in_h1 = False

    def handle_data(self, data: str) -> None:
        stripped = data.strip()
        if not stripped:
            return
        self.text_chunks.append(stripped)
        if self.in_title:
            self.titles.append(stripped)
        if self.in_h1:
            self.h1s.append(stripped)


def build_env() -> dict[str, str]:
    env = os.environ.copy()
    cargo_bin = str(Path.home() / ".cargo" / "bin")
    local_bin = str(Path.home() / ".local" / "bin")
    env["PATH"] = f"{cargo_bin}:{local_bin}:{env.get('PATH', '')}"

    if sys.platform == "darwin" and "SDKROOT" not in env:
        candidate = Path("/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk")
        if candidate.is_dir():
            env["SDKROOT"] = str(candidate)

    dotenv_path = VIETNOTION_DIR / ".env"
    if "DATABASE_URL" not in env and dotenv_path.is_file():
        for line in dotenv_path.read_text(encoding="utf-8").splitlines():
            line = line.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            k, v = line.split("=", 1)
            env.setdefault(k.strip(), v.strip().strip('"').strip("'"))
    return env


def run_cmd(cmd: list[str], cwd: Path, env: dict[str, str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(cmd, cwd=str(cwd), env=env, capture_output=True, text=True)


def find_free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def summarize_test_counts(output: str) -> str:
    passed = sum(int(m.group(1)) for m in re.finditer(r"(\d+) passed", output))
    failed = sum(int(m.group(1)) for m in re.finditer(r"(\d+) failed", output))
    return f"{passed} passed, {failed} failed"


def run_functional(env: dict[str, str], allow_missing: int, ci_mode: bool) -> list[CheckResult]:
    results: list[CheckResult] = []

    res = run_cmd(["cargo", "test", "--workspace"], VIETNOTION_DIR, env)
    summary = summarize_test_counts(res.stdout + res.stderr)
    results.append(
        CheckResult(
            "Functional",
            "cargo test --workspace",
            res.returncode == 0,
            summary if res.returncode == 0 else (res.stderr or res.stdout)[-400:],
        )
    )

    res = run_cmd(
        ["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"],
        VIETNOTION_DIR,
        env,
    )
    results.append(
        CheckResult(
            "Functional",
            "cargo clippy -- -D warnings",
            res.returncode == 0,
            "0 cảnh báo" if res.returncode == 0 else (res.stderr or res.stdout)[-400:],
        )
    )

    res = run_cmd(
        [
            "uv",
            "run",
            "--quiet",
            "tools/scenario-coverage/check.py",
            "--allow-missing",
            str(allow_missing),
        ],
        REPO_ROOT,
        env,
    )
    last_line = (res.stdout.strip().splitlines() or [""])[-1]
    results.append(
        CheckResult(
            "Functional",
            f"scenario-coverage (--allow-missing {allow_missing})",
            res.returncode == 0,
            last_line if res.returncode == 0 else (res.stderr or res.stdout)[-400:],
        )
    )

    if shutil.which("openspec", path=env["PATH"]):
        res = run_cmd(["openspec", "validate", "--all", "--strict"], REPO_ROOT, env)
        results.append(
            CheckResult(
                "Functional",
                "openspec validate --strict",
                res.returncode == 0,
                (res.stdout or res.stderr).strip().splitlines()[-1],
            )
        )
    elif not ci_mode:
        results.append(
            CheckResult("Functional", "openspec validate --strict", False, "openspec không có trong PATH")
        )

    return results


def wait_for_health(url: str, timeout_s: float = 15.0) -> tuple[int, dict[str, str]]:
    deadline = time.monotonic() + timeout_s
    last_err: Exception | None = None
    while time.monotonic() < deadline:
        try:
            with urllib.request.urlopen(url, timeout=2.0) as resp:
                body = json.loads(resp.read().decode("utf-8"))
                return resp.status, body
        except (urllib.error.URLError, TimeoutError, json.JSONDecodeError) as exc:
            last_err = exc
            time.sleep(0.2)
    raise RuntimeError(f"Không kết nối được {url}: {last_err}")


def run_orca_browser_audit(
    orca_bin: str, base_url: str, env: dict[str, str], screenshot_out: Path | None
) -> CheckResult:
    page_id: str | None = None
    try:
        tab = run_cmd([orca_bin, "tab", "create", "--url", base_url, "--json"], REPO_ROOT, env)
        if tab.returncode != 0:
            return CheckResult(
                "UI/UX",
                "Orca browser E2E",
                False,
                f"tab create lỗi: {(tab.stderr or tab.stdout).strip()}",
            )
        tab_data = json.loads(tab.stdout)
        page_id = tab_data["result"]["browserPageId"]

        wait_res = run_cmd(
            [orca_bin, "wait", "--page", page_id, "--load", "load", "--json"], REPO_ROOT, env
        )
        if wait_res.returncode != 0:
            return CheckResult("UI/UX", "Orca browser E2E", False, wait_res.stderr.strip())

        checks: list[str] = []
        for label, vw, vh, extra in [
            ("desktop", "1280", "800", []),
            ("mobile", "390", "844", ["--mobile"]),
        ]:
            vp = run_cmd(
                [orca_bin, "viewport", "--page", page_id, "--width", vw, "--height", vh, *extra, "--json"],
                REPO_ROOT,
                env,
            )
            if vp.returncode != 0:
                return CheckResult("UI/UX", "Orca browser E2E", False, vp.stderr.strip())

            js = (
                "JSON.stringify((() => {"
                " const h1 = document.querySelector('h1');"
                " const bodyText = (document.body && document.body.innerText || '').trim();"
                " return {"
                "  lang: document.documentElement.lang,"
                "  title: document.title,"
                "  h1: h1 ? h1.innerText.trim() : '',"
                "  overflow: document.documentElement.scrollWidth > window.innerWidth,"
                "  hasReplacementChar: bodyText.includes('\\uFFFD'),"
                "  bodyLen: bodyText.length"
                " };"
                "})())"
            )
            ev = run_cmd(
                [orca_bin, "eval", "--page", page_id, "--expression", js, "--json"],
                REPO_ROOT,
                env,
            )
            if ev.returncode != 0:
                return CheckResult("UI/UX", "Orca browser E2E", False, ev.stderr.strip())
            raw_eval = json.loads(ev.stdout)["result"]["result"]
            payload = json.loads(raw_eval) if isinstance(raw_eval, str) else raw_eval
            if payload.get("lang") != "vi" or not payload.get("title") or not payload.get("h1"):
                return CheckResult("UI/UX", "Orca browser E2E", False, f"{label} thiếu metadata/h1: {payload}")
            if payload.get("overflow"):
                return CheckResult("UI/UX", "Orca browser E2E", False, f"{label} tràn ngang: {payload}")
            if payload.get("hasReplacementChar") or payload.get("bodyLen", 0) == 0:
                return CheckResult("UI/UX", "Orca browser E2E", False, f"{label} lỗi chữ UTF-8: {payload}")
            checks.append(f"{label}({vw}x{vh}) OK")

            if label == "desktop" and screenshot_out is not None:
                screenshot_out.parent.mkdir(parents=True, exist_ok=True)
                ss = run_cmd([orca_bin, "screenshot", "--page", page_id, "--json"], REPO_ROOT, env)
                if ss.returncode == 0:
                    ss_data = json.loads(ss.stdout)
                    src_path = Path(ss_data.get("result", {}).get("path", ""))
                    if src_path.is_file():
                        shutil.copy2(src_path, screenshot_out)

        console_res = run_cmd(
            [orca_bin, "console", "--page", page_id, "--limit", "50", "--json"], REPO_ROOT, env
        )
        if console_res.returncode == 0:
            entries = json.loads(console_res.stdout).get("result", {}).get("entries", [])
            errors = [e for e in entries if e.get("level") == "error"]
            if errors:
                return CheckResult("UI/UX", "Orca browser E2E", False, f"console errors: {errors}")

        net_res = run_cmd(
            [orca_bin, "network", "--page", page_id, "--limit", "50", "--json"], REPO_ROOT, env
        )
        if net_res.returncode == 0:
            reqs = json.loads(net_res.stdout).get("result", {}).get("requests", [])
            bad = [r for r in reqs if (r.get("status") or 0) >= 400]
            if bad:
                return CheckResult("UI/UX", "Orca browser E2E", False, f"HTTP >= 400: {bad}")

        return CheckResult(
            "UI/UX",
            "Orca browser E2E (desktop + mobile)",
            True,
            ", ".join(checks) + ", 0 console errors, 0 failed requests",
        )
    finally:
        if page_id is not None:
            tabs = run_cmd([orca_bin, "tab", "list", "--json"], REPO_ROOT, env)
            if tabs.returncode == 0:
                for idx, item in enumerate(json.loads(tabs.stdout).get("result", {}).get("tabs", [])):
                    if item.get("browserPageId") == page_id:
                        run_cmd([orca_bin, "tab", "close", "--index", str(idx), "--json"], REPO_ROOT, env)
                        break


def run_system_and_ui(
    env: dict[str, str], with_orca_browser: bool, screenshot_out: Path | None
) -> list[CheckResult]:
    results: list[CheckResult] = []

    if "DATABASE_URL" in env:
        mig = run_cmd(["cargo", "run", "--quiet", "--bin", "migrate", "--", "up"], VIETNOTION_DIR, env)
        results.append(
            CheckResult(
                "System",
                "migrate up (PostgreSQL)",
                mig.returncode == 0,
                "sạch" if mig.returncode == 0 else (mig.stderr or mig.stdout)[-300:],
            )
        )
    else:
        results.append(CheckResult("System", "migrate up (PostgreSQL)", False, "thiếu DATABASE_URL"))

    build = run_cmd(["cargo", "build", "--quiet", "--bin", "server"], VIETNOTION_DIR, env)
    if build.returncode != 0:
        results.append(
            CheckResult("System", "build & run server", False, (build.stderr or build.stdout)[-300:])
        )
        return results

    port = find_free_port()
    srv_env = env.copy()
    srv_env["LISTEN_ADDR"] = f"127.0.0.1:{port}"
    server_bin = VIETNOTION_DIR / "target" / "debug" / "server"
    proc = subprocess.Popen(
        [str(server_bin)],
        cwd=str(VIETNOTION_DIR),
        env=srv_env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    base_url = f"http://127.0.0.1:{port}"
    try:
        status, health_json = wait_for_health(f"{base_url}/api/health")
        expected_db = "connected" if "DATABASE_URL" in env else "not_configured"
        health_ok = (
            status == 200
            and health_json.get("status") == "ok"
            and health_json.get("database") == expected_db
        )
        results.append(
            CheckResult("System", "live /api/health", health_ok, json.dumps(health_json, ensure_ascii=False))
        )

        with urllib.request.urlopen(f"{base_url}/", timeout=3.0) as resp:
            html_status = resp.status
            html_bytes = resp.read()
        html_text = html_bytes.decode("utf-8", errors="strict")
        parser = HtmlAuditParser()
        parser.feed(html_text)
        dom_ok = (
            html_status == 200
            and parser.lang == "vi"
            and bool(parser.titles)
            and bool(parser.h1s)
            and "\ufffd" not in html_text
        )
        results.append(
            CheckResult(
                "UI/UX",
                "HTML/UTF-8/a11y static audit",
                dom_ok,
                f"HTTP {html_status}, lang={parser.lang}, title={parser.titles}, h1={parser.h1s}",
            )
        )

        if with_orca_browser:
            orca_bin = env.get("ORCA_CLI_COMMAND") or shutil.which("orca", path=env["PATH"])
            if orca_bin:
                results.append(run_orca_browser_audit(orca_bin, base_url, env, screenshot_out))
            else:
                results.append(CheckResult("UI/UX", "Orca browser E2E", False, "không tìm thấy orca CLI"))
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=5)

    rel = run_cmd(["cargo", "run", "--quiet", "--release", "--bin", "pii-shield-report"], VIETNOTION_DIR, env)
    if rel.returncode == 0:
        out = rel.stdout
        leak_m = re.search(r"Tỉ lệ lọt tổng thể:\s*([0-9.]+)%", out)
        rt_m = re.search(r"Khôi phục nguyên văn chính xác:\s*(\d+)/(\d+)", out)
        p95_m = re.search(r"P95:\s*([0-9.]+)\s*µs", out)
        leak = float(leak_m.group(1)) if leak_m else 100.0
        rt_ok = bool(rt_m and rt_m.group(1) == rt_m.group(2))
        p95 = float(p95_m.group(1)) if p95_m else 999999.0
        slo_ok = leak == 0.0 and rt_ok and p95 <= MAX_P95_LATENCY_US
        results.append(
            CheckResult(
                "System",
                "pii-shield-report (release SLO)",
                slo_ok,
                f"leak={leak:.2f}%, roundtrip={rt_m.group(1)}/{rt_m.group(2) if rt_m else '?'}, P95={p95:.2f} µs",
            )
        )
    else:
        results.append(
            CheckResult("System", "pii-shield-report (release SLO)", False, (rel.stderr or rel.stdout)[-300:])
        )

    return results


def run_red_team(env: dict[str, str]) -> list[CheckResult]:
    res = run_cmd(
        ["cargo", "test", "--release", "-p", "pii-shield", "--test", "red_team"],
        VIETNOTION_DIR,
        env,
    )
    summary = summarize_test_counts(res.stdout + res.stderr)
    return [
        CheckResult(
            "Red-Team",
            "pii-shield adversarial suite (release)",
            res.returncode == 0,
            summary if res.returncode == 0 else (res.stderr or res.stdout)[-400:],
        )
    ]


def main() -> int:
    parser = argparse.ArgumentParser(description="Chạy xác minh tự động VietNotion.")
    parser.add_argument("--allow-missing", type=int, default=DEFAULT_ALLOW_MISSING)
    parser.add_argument("--ci", action="store_true", help="Chạy ở chế độ CI (bỏ qua check chỉ có trên máy cá nhân).")
    parser.add_argument("--with-orca-browser", action="store_true", help="Chạy thêm kiểm thử UI/UX qua Orca browser.")
    parser.add_argument("--screenshot-out", type=Path, default=None)
    args = parser.parse_args()

    env = build_env()
    all_results: list[CheckResult] = []
    all_results.extend(run_functional(env, args.allow_missing, args.ci))
    all_results.extend(run_system_and_ui(env, args.with_orca_browser, args.screenshot_out))
    all_results.extend(run_red_team(env))

    print("=== KẾT QUẢ XÁC MINH VIETNOTION ===")
    for item in all_results:
        status = "PASS" if item.passed else "FAIL"
        print(f"[{status}] [{item.layer}] {item.name}: {item.detail}")

    failed = [r for r in all_results if not r.passed]
    print(f"\nTổng kết: {len(all_results) - len(failed)}/{len(all_results)} hạng mục đạt.")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
