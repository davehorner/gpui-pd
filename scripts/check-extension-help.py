"""Verify the pinned help release in the local developer cache."""
import subprocess,sys
from pathlib import Path
raise SystemExit(subprocess.call([sys.executable,str(Path(__file__).with_name('fetch-help.py')),'--profile','default','--offline']))
