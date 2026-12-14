"""Portable developer entry points for the gpui-pd crate and shell host (no npm)."""
from pathlib import Path
import argparse
import json
import os
import platform
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
FEATURES = "shell-bindings,ext-else,ext-cyclone,mcp"
EMSDK_VERSION = "7.0.4"
BINDGEN_VERSION = "0.2.127"
EXE = ".exe" if os.name == "nt" else ""
MOBILE = {"android", "android-release", "android-install", "ios-simulator", "ios-device"}


def run(*args, cwd=ROOT, env=None):
    print("+ " + subprocess.list2cmdline([str(a) for a in args]), flush=True)
    subprocess.run([str(a) for a in args], cwd=cwd, env=env, check=True)


def tool(name, local=None):
    if local and Path(local).is_file():
        return str(local)
    found = shutil.which(name)
    if found:
        return found
    raise RuntimeError(f"Missing {name}; run just setup or install it on PATH")


def node():
    found = shutil.which("node")
    if found:
        return found
    candidates = sorted((ROOT / ".tools/emsdk/node").glob("*/bin/node" + EXE))
    if candidates:
        return str(candidates[-1])
    raise RuntimeError("Node is needed for tests, not for hosting; install Node or run just setup")


def prepare_upstream_examples():
    source = ROOT / "upstream/pure-data"
    revision = (ROOT / "engine/pure-data-revision.txt").read_text(encoding="utf-8").strip()
    if not (source / ".git").exists():
        if source.exists():
            raise RuntimeError(f"Not a Pure Data checkout: {source}")
        source.parent.mkdir(parents=True, exist_ok=True)
        run("git", "clone", "--filter=blob:none", "https://github.com/pure-data/pure-data.git", source)
        run("git", "-C", source, "checkout", "--detach", revision)
    actual = subprocess.check_output(["git", "-C", str(source), "rev-parse", "HEAD"], text=True).strip()
    if actual != revision:
        raise RuntimeError(f"Pure Data examples must use pinned revision {revision}; review {source}")


def setup():
    prepare_upstream_examples()
    sdk = ROOT / ".tools/emsdk"
    if not sdk.exists():
        run("git", "clone", "--depth", "1", "https://github.com/emscripten-core/emsdk.git", sdk)
    if not (sdk / "emsdk.py").is_file():
        raise RuntimeError(f"Not an Emscripten checkout: {sdk}")
    run(sys.executable, sdk / "emsdk.py", "install", EMSDK_VERSION)
    run(sys.executable, sdk / "emsdk.py", "activate", EMSDK_VERSION, "--embedded")
    run("rustup", "target", "add", "wasm32-unknown-unknown")
    run("cargo", "install", "wasm-bindgen-cli", "--version", BINDGEN_VERSION,
        "--locked", "--root", ROOT / ".tools")


def target_dir():
    info = subprocess.check_output(["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=ROOT, text=True)
    return Path(json.loads(info)["target_directory"])


def build_native(features, release=False, shell_only=False):
    args = ["cargo", "build", "--locked", "--features", features]
    args += ["--bin", "gpui-pd-shell"] if shell_only else ["--bin", "gpui-pd", "--bin", "gpui-pd-shell"]
    if release:
        args.append("--release")
    run(*args)
    directory = target_dir() / ("release" if release else "debug")
    return directory


def shell(mode, app, features):
    app = Path(app).resolve()
    if not (app / "gpui-shell.json").is_file():
        raise RuntimeError(f"Expected a JavaScript shell app containing gpui-shell.json: {app}")
    directory = build_native(features, shell_only=True)
    environment = os.environ.copy()
    info = Path(environment.get("GPUI_PD_MCP_INFO_FILE", str(ROOT / "target/mcp-runtime.json")))
    if "mcp" in features.split(","):
        info.parent.mkdir(parents=True, exist_ok=True)
        environment.setdefault("GPUI_PD_MCP_PORT", "0")
        environment["GPUI_PD_MCP_INFO_FILE"] = str(info)
    binary = directory / ("gpui-pd-shell" + EXE)
    child = subprocess.Popen([str(binary), mode, "-d", str(app)], cwd=ROOT, env=environment)
    try:
        code = child.wait()
        if code:
            raise RuntimeError(f"Pd shell exited with status {code}")
    finally:
        if info.is_file():
            try:
                if json.loads(info.read_text())["pid"] == child.pid:
                    info.unlink()
            except (OSError, ValueError, KeyError):
                pass


def web(debug=False, skip_engine=False, help_none=False):
    run(sys.executable, ROOT / "scripts/package-library.py")
    if not skip_engine:
        run(sys.executable, ROOT / "scripts/build-engine.py", "--extensions", "all")
    binder = tool("wasm-bindgen", ROOT / ".tools/bin" / ("wasm-bindgen" + EXE))
    optimizer = None if debug else tool("wasm-opt", ROOT / ".tools/emsdk/upstream/bin" / ("wasm-opt" + EXE))
    args = ["cargo", "rustc", "--locked", "--lib", "--target", "wasm32-unknown-unknown"]
    if not debug:
        args.append("--release")
    run(*args, "--", "-C", "link-arg=-zstack-size=8388608")
    run(binder, target_dir() / "wasm32-unknown-unknown" / ("debug" if debug else "release") / "gpui_pd.wasm",
        "--target", "web", "--out-dir", ROOT / "web/wasm")
    wasm = ROOT / "web/wasm/gpui_pd_bg.wasm"
    if optimizer:
        optimized = wasm.with_suffix(".opt.wasm")
        run(optimizer, wasm, "-Oz", "--enable-mutable-globals", "--enable-sign-ext", "--enable-bulk-memory",
            "--enable-reference-types", "--enable-multivalue", "--enable-nontrapping-float-to-int", "--enable-simd",
            "--strip-debug", "--strip-producers", "-o", optimized)
        optimized.replace(wasm)
    dist = ROOT / "dist"
    # Only replace this generated artifact directory; never resolve through a link.
    if dist.is_symlink() or dist.resolve() != ROOT.resolve() / "dist":
        raise RuntimeError(f"Unexpected distribution path: {dist}")
    if dist.exists():
        shutil.rmtree(dist)
    (dist / "web").mkdir(parents=True)
    shutil.copy2(ROOT / "index.html", dist / "index.html")
    os.utime(dist / "index.html", None)
    for name in ["main.js", "startup.js", "download-status.js", "editor-host.js", "canvas-pan.js", "help-library.js",
                 "mcp-bridge.js", "fullscreen.js", "user-pointer.js", "screenshot.js", "help-audition.js", "pd-worklet.js", "music-library.js"]:
        shutil.copy2(ROOT / "web" / name, dist / "web" / name)
    shutil.copy2(ROOT / "crates/pd-runtime/web/live-engine.js", dist / "web/live-engine.js")
    for name in ["wasm", "engine"]:
        shutil.copytree(ROOT / "web" / name, dist / "web" / name)
    shutil.copytree(ROOT / "public/licenses", dist / "licenses")
    (dist / "library").mkdir()
    shutil.copy2(ROOT / "public/library/core-manifest.json", dist / "library/manifest.json")
    shutil.copy2(ROOT / "public/library/core-assets.bin", dist / "library/assets.bin")
    pin = json.loads((ROOT / "help-release.json").read_text(encoding="utf-8"))
    (dist / "help-source.json").write_text(json.dumps({"enabled": not help_none, "release": pin}, indent=2), encoding="utf-8")
    run(sys.executable, ROOT / "scripts/package-assets.py")


def doctor(features):
    print(f"Project: {ROOT}\nPlatform: {platform.system()} / {platform.machine()}\nPython: {sys.executable}\nNative features: {features}")
    for name in ["cargo", "rustup", "git", "node", "just", "adb", "java"]:
        print(f"{name}: {shutil.which(name) or 'not on PATH'}")
    for name, path in [("wasm-bindgen", ROOT / ".tools/bin" / ("wasm-bindgen" + EXE)),
                       ("wasm-opt", ROOT / ".tools/emsdk/upstream/bin" / ("wasm-opt" + EXE))]:
        print(f"{name}: {path if path.is_file() else shutil.which(name) or 'not installed (just setup)'}")
    print("Native builds require the platform GPUI/audio development libraries. Mobile packaging requires an app checkout.")


def consumer(command, app):
    if not app:
        raise RuntimeError(f"{command} needs --app pointing to a chord-bank/tutorial-style app checkout")
    if command.startswith("ios-") and platform.system() != "Darwin":
        raise RuntimeError("Native iOS packaging requires macOS with Xcode")
    app = Path(app).resolve()
    script = app / "scripts/build.py"
    if not script.is_file() or script.resolve() == Path(__file__).resolve():
        raise RuntimeError(f"Expected an application checkout with scripts/build.py: {app}")
    environment = dict(os.environ, PD_ROOT=str(ROOT))
    # Refresh the shared web runtime first, then let the application own its IDs,
    # patches, signing and platform wrappers. No assets are copied by this driver.
    run(sys.executable, script, "refresh-web-runtime", "--local-pd", cwd=app, env=environment)
    run(sys.executable, script, command, "--local-pd", cwd=app, env=environment)


def main():
    commands = ["doctor", "setup", "run", "dev", "editor", "check", "host", "native", "windows", "macos", "linux",
                "web", "web-ui", "web-debug", "engine", "serve", "test", "test-native", "test-web", "audit",
                "verify-web", "pages", "release-check", "sizes", "mcp-info", "all", "iphone-web", *sorted(MOBILE)]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=commands)
    parser.add_argument("--features", default=FEATURES)
    parser.add_argument("--app", help="Shell directory for run/dev; consumer checkout for mobile packaging")
    parser.add_argument("--port", type=int, default=0)
    parser.add_argument("--bind", default="127.0.0.1")
    parser.add_argument("--debug", action="store_true")
    parser.add_argument("--skip-engine", action="store_true")
    parser.add_argument("--help-none", action="store_true")
    args = parser.parse_args()
    if args.help_none and "help-none" not in args.features.split(","):
        args.features += ",help-none"
    if args.command == "doctor":
        doctor(args.features)
    elif args.command == "setup":
        setup()
    elif args.command in {"run", "dev"}:
        shell(args.command, args.app or ROOT / "scripts/help-browser", args.features)
    elif args.command == "editor":
        run("cargo", "run", "--locked", "--features", args.features, "--bin", "gpui-pd")
    elif args.command == "check":
        run("cargo", "check", "--locked", "--features", args.features, "--all-targets")
    elif args.command in {"host", "native", "windows", "macos", "linux", "all"}:
        host = {"Windows": "windows", "Darwin": "macos", "Linux": "linux"}.get(platform.system())
        if args.command in {"windows", "macos", "linux"} and args.command != host:
            raise RuntimeError(f"Build {args.command} on that OS; this machine is {host}")
        directory = build_native(args.features, release=True, shell_only=args.command == "host")
        print(f"Native output: {directory}")
        if args.command == "all":
            web(help_none=args.help_none)
    elif args.command in {"web", "web-ui", "web-debug", "iphone-web"}:
        web(debug=args.debug or args.command == "web-debug", skip_engine=args.skip_engine or args.command == "web-ui", help_none=args.help_none)
    elif args.command == "pages":
        web(help_none=args.help_none)
        run(sys.executable, ROOT / "scripts/verify-web-dist.py")
    elif args.command == "engine":
        run(sys.executable, ROOT / "scripts/build-engine.py", "--extensions", "all")
    elif args.command == "serve":
        if not (ROOT / "dist/index.html").is_file():
            raise RuntimeError("No built site; run just web first")
        run(sys.executable, ROOT / "scripts/serve.py", "--port", args.port, "--bind", args.bind)
    elif args.command in {"test", "test-native"}:
        if args.command == "test":
            run(sys.executable, ROOT / "scripts/test-record-android.py")
        run("cargo", "test", "--locked", "-p", "pd-runtime", "--features", "native", "--lib", "--", "--test-threads=1")
        if args.command == "test":
            features = ",".join(dict.fromkeys([*args.features.split(","), "bundled-library", "help-none"]))
            run("cargo", "test", "--locked", "--no-default-features", "--features", features, "--lib", "--", "--test-threads=1")
    elif args.command == "test-web":
        run(node(), "--test", *[ROOT / "scripts" / name for name in ["test-startup.mjs", "test-download-status.mjs",
            "test-editor-host.mjs", "test-mcp-bridge.mjs", "test-canvas-pan.mjs", "test-script-schedule.mjs", "test-screenshot.mjs", "test-fullscreen.mjs"]])
        run(node(), ROOT / "scripts/test-engine.mjs")
    elif args.command == "audit":
        run(sys.executable, ROOT / "scripts/audit-licenses.py")
    elif args.command == "verify-web":
        run(sys.executable, ROOT / "scripts/verify-web-dist.py")
    elif args.command == "release-check":
        run(sys.executable, ROOT / "scripts/release-preflight.py", "--publishing")
    elif args.command == "sizes":
        print((ROOT / "dist/build-info.json").read_text(encoding="utf-8"))
    elif args.command == "mcp-info":
        path = Path(os.environ.get("GPUI_PD_MCP_INFO_FILE", str(ROOT / "target/mcp-runtime.json")))
        if not path.is_file():
            raise RuntimeError("No MCP endpoint file; start just run or just dev with the mcp feature")
        print(path.read_text(encoding="utf-8"))
    elif args.command in MOBILE:
        consumer(args.command, args.app)


if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, subprocess.CalledProcessError, OSError) as error:
        print(error, file=sys.stderr)
        sys.exit(1)
