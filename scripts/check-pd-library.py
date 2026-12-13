"""Run isolated native load/render/GOP checks on a local tutorial repository tree."""
import argparse
import json
from pathlib import Path
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--engine", type=Path, required=True)
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument("--allow-pd-errors",action="store_true",help="Keep a diagnostic report without requiring full compatibility")
    args = parser.parse_args()
    engine = args.engine.resolve(strict=True)
    results = []
    for patch in sorted(args.directory.rglob("*.pd")):
        if not patch.is_file():
            continue
        try:
            process = subprocess.run([str(engine), str(patch.resolve())],
                                     capture_output=True, timeout=30)
            output = process.stdout.decode("utf8", errors="replace")
            records = [line.removeprefix("PD_CHECK_RESULT:")
                       for line in output.splitlines()
                       if line.startswith("PD_CHECK_RESULT:")]
            result = json.loads(records[-1]) if records else {
                "loaded": False, "error": f"No result; exit {process.returncode}"}
        except (subprocess.TimeoutExpired, ValueError) as error:
            result = {"loaded": False, "error": str(error)}
        lines=result.get("prints","").splitlines()
        result["pd_errors"]=sorted(set(line for line in lines if line.startswith("error:")))
        result["missing_objects"]=sorted(set(lines[i-1].split(": ",1)[-1] for i,line in enumerate(lines) if "couldn't create" in line and i))
        result["compatible"]=bool(result.get("loaded") and result.get("finite") and not result["pd_errors"])
        result["path"] = patch.relative_to(args.directory).as_posix()
        results.append(result)
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(results, indent=2), encoding="utf8")
    failures = [r for r in results if not r.get("loaded") or not r.get("finite")]
    print(f"{len(results) - len(failures)}/{len(results)} load/render/GOP checks passed")
    for result in failures:
        print(result["path"], result.get("error", "Nonfinite output"))
    incompatible=[r for r in results if not r["compatible"]]
    print(f"{len(results)-len(incompatible)}/{len(results)} patches without Pd errors")
    for result in incompatible:
        print(result["path"]+": "+"; ".join(result["pd_errors"][:4]))
    raise SystemExit(bool(failures) or (bool(incompatible) and not args.allow_pd_errors) or not results)


if __name__ == "__main__":
    main()
