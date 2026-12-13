"""Compatibility entry point: fetch the separately published help release."""
import subprocess,sys
from pathlib import Path
raise SystemExit(subprocess.call([sys.executable,str(Path(__file__).with_name('fetch-help.py')),'--profile','default',*sys.argv[1:]]))
