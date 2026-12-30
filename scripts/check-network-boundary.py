#!/usr/bin/env python3
"""Static network-boundary and permission audit for Sado.

Fails if:
  * any Rust crate/app other than crates/model-manager performs network I/O;
  * any Cargo manifest other than crates/model-manager depends on an HTTP stack;
  * apps/android/app/src/main/AndroidManifest.xml requests permissions outside
    the tiny allowlist (or any forbidden permission);
  * Kotlin sources import network APIs, WebView, or dynamic class loaders;
  * the model allowlist is missing pinned sources/revisions.

Run: python scripts/check-network-boundary.py
Exit: 0 on success, 1 on any violation.
"""
from __future__ import annotations

import pathlib
import re
import sys
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parents[1]
errors: list[str] = []


def rel(p: pathlib.Path) -> str:
    return str(p.relative_to(ROOT)).replace("\\", "/")


# --- 1. Rust source scan (all first-party crates and shells) -----------------
RUST_NET_PATTERNS = [
    (r"\bureq::", "ureq HTTP client"),
    (r"\breqwest::", "reqwest HTTP client"),
    (r"\bhyper::", "hyper HTTP stack"),
    (r"\bcurl::", "curl HTTP client"),
    (r"\bTcpStream\b", "raw TCP socket"),
    (r"\bUdpSocket\b", "raw UDP socket"),
    (r"\bstd::net::", "std::net"),
    (r"\btokio::net", "tokio::net"),
    (r"\bWebSocket\b", "WebSocket"),
    (r"https?://", "URL literal"),
]

rust_roots = [
    ROOT / "crates",
    ROOT / "apps" / "windows" / "src",
    ROOT / "apps" / "android" / "rust-bridge" / "src",
]
for base in rust_roots:
    if not base.exists():
        continue
    for path in base.rglob("*.rs"):
        # The single allowed network chokepoint.
        if (ROOT / "crates" / "model-manager") in path.parents:
            continue
        text = path.read_text(encoding="utf-8", errors="ignore")
        for pattern, label in RUST_NET_PATTERNS:
            if re.search(pattern, text):
                errors.append(f"Rust network use outside crates/model-manager: {label} in {rel(path)}")

# --- 2. Cargo dependency scan ------------------------------------------------
HTTP_DEPS = ["ureq", "reqwest", "hyper", "curl", "isahc", "surf", "native-tls", "rustls", "openssl", "tokio"]
cargo_files = [
    ROOT / "Cargo.toml",
    *sorted((ROOT / "apps" / "windows" / "src").parent.glob("Cargo.toml")),
    *sorted((ROOT / "apps" / "android" / "rust-bridge").glob("Cargo.toml")),
    *sorted((ROOT / "crates").glob("*/Cargo.toml")),
]
allowed_cargo = ROOT / "crates" / "model-manager" / "Cargo.toml"
for cargo in cargo_files:
    if cargo.resolve() == allowed_cargo.resolve():
        continue
    text = cargo.read_text(encoding="utf-8", errors="ignore")
    for dep in HTTP_DEPS:
        if re.search(rf"(?m)^\s*{re.escape(dep)}\s*=", text):
            errors.append(f"HTTP-capable dependency '{dep}' in {rel(cargo)}")

# --- 3. Android manifest permission audit ------------------------------------
MANIFEST = ROOT / "apps" / "android" / "app" / "src" / "main" / "AndroidManifest.xml"
ALLOWED_PERMISSIONS = {
    "RECORD_AUDIO",
    "INTERNET",
    "FOREGROUND_SERVICE",
    "FOREGROUND_SERVICE_MICROPHONE",
    "POST_NOTIFICATIONS",
    "SYSTEM_ALERT_WINDOW",
}
if not MANIFEST.exists():
    errors.append("missing AndroidManifest.xml")
else:
    raw = MANIFEST.read_text(encoding="utf-8", errors="ignore")
    try:
        tree = ET.parse(MANIFEST)
        root = tree.getroot()
    except ET.ParseError as exc:
        root = None
        errors.append(f"AndroidManifest.xml parse error: {exc}")
    if root is not None:
        ns = "{http://schemas.android.com/apk/res/android}"
        for perm in root.findall("uses-permission"):
            name = perm.attrib.get(ns + "name", "")
            short = name.rsplit(".", 1)[-1]
            if short not in ALLOWED_PERMISSIONS:
                errors.append(f"manifest requests non-allowlisted permission: {name}")
        for perm in root.findall("uses-permission-sdk-23"):
            name = perm.attrib.get(ns + "name", "")
            errors.append(f"unexpected uses-permission-sdk-23: {name}")
        # No accessibility service hooks.
        for elem in root.iter():
            if "accessibility" in (elem.attrib.get(ns + "name", "") or "").lower():
                errors.append(f"manifest references accessibility: {elem.attrib}")
        if "BIND_ACCESSIBILITY_SERVICE" in raw or "AccessibilityService" in raw:
            errors.append("manifest references AccessibilityService")
        if "android:debuggable=\"true\"" in raw:
            errors.append("manifest must not set android:debuggable=true")
    for forbidden in [
        "READ_SMS", "RECEIVE_SMS", "SEND_SMS", "READ_CONTACTS", "READ_CALL_LOG", "CALL_PHONE",
        "ACCESS_FINE_LOCATION", "ACCESS_COARSE_LOCATION", "CAMERA", "READ_MEDIA_", "MANAGE_EXTERNAL_STORAGE",
        "QUERY_ALL_PACKAGES", "REQUEST_INSTALL_PACKAGES", "READ_PHONE_STATE", "RECEIVE_BOOT_COMPLETED",
        "BIND_ACCESSIBILITY_SERVICE",
    ]:
        if re.search(rf"<uses-permission[^>]*{re.escape(forbidden)}", raw):
            errors.append(f"forbidden permission in manifest: {forbidden}")

# --- 4. Kotlin static scan ---------------------------------------------------
KOTLIN_PATTERNS = [
    (r"\bjava\.net\.", "java.net"),
    (r"\bHttpURLConnection\b", "HttpURLConnection"),
    (r"\bokhttp\b", "OkHttp"),
    (r"\bretrofit\b", "Retrofit"),
    (r"\bWebView\b", "WebView"),
    (r"\bDexClassLoader\b", "DexClassLoader"),
    (r"\bPathClassLoader\b", "PathClassLoader"),
    (r"\bSocket\b", "Socket"),
    (r"\bURL\s*\(", "URL(...)"),
]
kotlin_root = ROOT / "apps" / "android" / "app" / "src" / "main" / "kotlin"
if kotlin_root.exists():
    for path in kotlin_root.rglob("*.kt"):
        text = path.read_text(encoding="utf-8", errors="ignore")
        for pattern, label in KOTLIN_PATTERNS:
            if re.search(pattern, text):
                errors.append(f"Kotlin network/dynamic-code use: {label} in {rel(path)}")
        if re.search(r"(?m)^\s*import\s+android\.webkit\.", text):
            errors.append(f"Kotlin WebView import in {rel(path)}")
else:
    errors.append("missing apps/android/app/src/main/kotlin")

# --- 5. Allowlist / pinned-source audit --------------------------------------
ALLOWLIST = ROOT / "crates" / "model-manager" / "src" / "allowlist.rs"
if not ALLOWLIST.exists():
    errors.append("missing crates/model-manager/src/allowlist.rs")
else:
    text = ALLOWLIST.read_text(encoding="utf-8", errors="ignore")
    for required in [
        "raw.githubusercontent.com",
        "huggingface.co",
        "c2e03f26442ab2e4b9e14c3919a85eede2f86d84",
        "0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239",
    ]:
        if required not in text:
            errors.append(f"allowlist missing required constant: {required}")

if errors:
    print("NETWORK BOUNDARY CHECK FAILED:")
    for err in errors:
        print(f" - {err}")
    sys.exit(1)

print("Network boundary check passed: only crates/model-manager may perform network I/O;")
print("Android permissions are minimal; Kotlin has no network/WebView/dynamic-code imports.")
print("Pinned sources: tinyasr@c2e03f26442ab2e4b9e14c3919a85eede2f86d84, HF@0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239.")
