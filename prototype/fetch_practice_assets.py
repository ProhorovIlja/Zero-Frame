"""One-time, explicit development setup; never runs from the game."""
import hashlib
from pathlib import Path
import tempfile
import urllib.request

URL = "https://github.com/WaviestSun/atelier-packs/releases/download/characters-1/UAL1_Standard.glb"
SHA = "69591853d817488edaa8fd9bf8fc1d821eaeaf789f8627b3cd23b41c4ed67997"
target = Path(__file__).resolve().parent / "client/assets/UAL1_Standard.glb"
target.parent.mkdir(parents=True, exist_ok=True)
if target.exists() and hashlib.sha256(target.read_bytes()).hexdigest() == SHA:
    print("Verified existing CC0 mannequin"); raise SystemExit(0)
with urllib.request.urlopen(URL, timeout=60) as response:
    data = response.read(8_000_000)
if hashlib.sha256(data).hexdigest() != SHA:
    raise SystemExit("Asset integrity check failed; no file installed")
with tempfile.NamedTemporaryFile(dir=target.parent, delete=False) as temp:
    temp.write(data)
Path(temp.name).replace(target)
print("Installed verified CC0 mannequin. No internet required at runtime.")
