from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

# The repository now also carries executable spike code (spikes/), which brings third-party
# dependencies and binary assets. This check is about authored text being valid UTF-8, so it must
# skip dependency trees and known binary formats instead of failing on a PNG icon.
SKIP_DIRS = {".git", "node_modules", "target", "gen", ".pnpm", "dist"}
BINARY_SUFFIXES = {
    ".png", ".jpg", ".jpeg", ".gif", ".webp", ".ico", ".bmp", ".tif", ".tiff",
    ".woff", ".woff2", ".ttf", ".otf", ".eot",
    ".exe", ".dll", ".so", ".dylib", ".pdb", ".lib", ".a", ".rlib", ".obj", ".o",
    ".zip", ".gz", ".7z", ".tar", ".pdf", ".mp3", ".mp4", ".mov", ".wav", ".bin", ".node",
}

checked = 0
skipped_binary = 0
for p in ROOT.rglob("*"):
    if not p.is_file():
        continue
    if SKIP_DIRS & set(p.parts):
        continue
    if p.suffix.lower() in BINARY_SUFFIXES:
        skipped_binary += 1
        continue
    try:
        data = p.read_bytes()
        text = data.decode("utf-8")
    except UnicodeDecodeError as e:
        raise AssertionError(f"not UTF-8: {p}: {e}")
    if "\ufffd" in text:
        raise AssertionError(f"replacement character in {p}")
    checked += 1
print(f"PASS UTF-8 strict decode: {checked} files (skipped {skipped_binary} binary assets)")
