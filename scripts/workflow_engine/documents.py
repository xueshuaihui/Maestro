"""Evidence / document reading with YAML front matter and T18 metadata."""
from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

import yaml

T18_FIELDS = ("ts", "version", "producer")
_MISSING = object()


class DocumentError(Exception):
    pass


def normalize_key(text: str) -> str:
    return re.sub(r"[^a-z0-9]+", "_", str(text).lower()).strip("_")


def _parse_markdown(text: str) -> dict[str, Any]:
    doc: dict[str, Any] = {}
    lines = text.splitlines()
    if lines and lines[0].strip() == "---":
        for idx in range(1, len(lines)):
            if lines[idx].strip() in ("---", "..."):
                front = "\n".join(lines[1:idx])
                try:
                    loaded = yaml.safe_load(front)
                except yaml.YAMLError as exc:
                    raise DocumentError(f"invalid front matter: {exc}") from exc
                if isinstance(loaded, dict):
                    doc.update(loaded)
                break
    sections: dict[str, str] = {}
    current: str | None = None
    buf: list[str] = []
    for line in lines:
        m = re.match(r"^#{1,6}\s+(.*)$", line)
        if m:
            if current is not None:
                sections[current] = "\n".join(buf).strip()
            heading = m.group(1).strip()
            current = normalize_key(heading)
            buf = []
        elif current is not None:
            buf.append(line)
    if current is not None:
        sections[current] = "\n".join(buf).strip()
    doc["_sections"] = sections
    doc["_raw"] = text
    doc["_headings"] = list(sections.keys())
    return doc


def load_doc(item_dir: Path | str, rel_path: str) -> dict[str, Any] | None:
    path = Path(item_dir) / rel_path.split("#", 1)[0]
    if not path.is_file():
        return None
    try:
        raw = path.read_bytes()
    except OSError:
        return None
    suffix = path.suffix.lower()
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        return None
    try:
        if suffix in (".yaml", ".yml"):
            loaded = yaml.safe_load(text)
            if isinstance(loaded, dict):
                loaded.setdefault("_raw", text)
                return loaded
            if isinstance(loaded, list):
                return {"items": loaded, "_list": loaded, "_raw": text}
            return {"value": loaded, "_raw": text}
        if suffix == ".json":
            loaded = json.loads(text)
            if isinstance(loaded, dict):
                return loaded
            if isinstance(loaded, list):
                return {"items": loaded, "_list": loaded}
            return {"value": loaded}
        if suffix in (".md", ".markdown"):
            return _parse_markdown(text)
    except (yaml.YAMLError, json.JSONDecodeError, DocumentError):
        return None
    parsed: dict[str, Any] = {"_raw": text, "_text": text}
    for line in text.splitlines():
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        sep = ":" if ":" in stripped else ("=" if "=" in stripped else None)
        if sep is None:
            continue
        key, _, value = stripped.partition(sep)
        key = key.strip().lstrip("-*").strip()
        if key and key not in parsed:
            parsed[key] = value.strip()
    return parsed


def load_meta(item_dir: Path | str, rel_path: str) -> dict[str, dict[str, Any]]:
    """Return T18 metadata for a file: embedded top-level keys, sidecar, or map."""
    path = Path(item_dir) / rel_path
    meta: dict[str, Any] = {}
    text_map = Path(item_dir) / "process" / "evidence-meta.yaml"
    if text_map.is_file():
        try:
            mapped = yaml.safe_load(text_map.read_text(encoding="utf-8")) or {}
            entry = mapped.get(rel_path) or mapped.get(rel_path.replace("\\", "/"))
            if isinstance(entry, dict):
                meta.update(entry)
        except yaml.YAMLError:
            pass
    sidecar = path.with_name(path.name + ".meta.yaml")
    if sidecar.is_file():
        try:
            loaded = yaml.safe_load(sidecar.read_text(encoding="utf-8"))
            if isinstance(loaded, dict):
                meta.update(loaded)
        except yaml.YAMLError:
            pass
    doc = load_doc(item_dir, rel_path)
    if doc:
        for key in T18_FIELDS:
            value = doc.get(key)
            if value not in (None, ""):
                meta[key] = value
    return meta


def file_readable(item_dir: Path | str, rel_path: str) -> bool:
    path = Path(item_dir) / rel_path.split("#", 1)[0]
    if not path.is_file():
        return False
    try:
        path.read_bytes().decode("utf-8")
        return True
    except (OSError, UnicodeDecodeError):
        return False


def t18_check(item_dir: Path | str, rel_path: str) -> tuple[bool, list[str], bool]:
    base = rel_path.split("#", 1)[0]
    readable = file_readable(item_dir, base)
    if not readable:
        return False, ["file"], False
    meta = load_meta(item_dir, base)
    missing = [field for field in T18_FIELDS if meta.get(field) in (None, "")]
    return (len(missing) == 0), missing, True


def exists(item_dir: Path | str, spec: str) -> bool:
    base, _, fragment = spec.partition("#")
    path = Path(item_dir) / base
    if not fragment:
        return path.is_file()
    doc = load_doc(item_dir, base)
    if doc is None:
        return False
    if doc.get("_sections") is not None:
        if normalize_key(fragment) in doc["_sections"]:
            return True
        return get_field(doc, fragment) not in (None, "", _MISSING)
    return lookup(doc, fragment) is not _MISSING


def lookup(data: Any, dotted: str) -> Any:
    if not dotted:
        return data
    cur = data
    for part in dotted.split("."):
        if isinstance(cur, dict) and part in cur:
            cur = cur[part]
        elif isinstance(cur, list) and part.isdigit() and int(part) < len(cur):
            cur = cur[int(part)]
        else:
            return _MISSING
    return cur


def get_field(doc: dict[str, Any], key: str) -> Any:
    value = lookup(doc, key)
    if value is _MISSING or value is None or value == "":
        sections = doc.get("_sections")
        if isinstance(sections, dict):
            norm = normalize_key(key)
            section = sections.get(norm)
            if section:
                return section
    if value is _MISSING or value is None:
        return ""
    return value


def field(item_dir: Path | str, rel_path: str, key: str) -> Any:
    doc = load_doc(item_dir, rel_path)
    if doc is None:
        return ""
    return get_field(doc, key)


def has_fields(item_dir: Path | str, rel_path: str, fields: list[str]) -> bool:
    doc = load_doc(item_dir, rel_path)
    if doc is None:
        return False
    for name in fields:
        value = get_field(doc, name)
        if value == "" or value == [] or value == {}:
            return False
    return True


def has_sections(item_dir: Path | str, rel_path: str, sections: list[str]) -> bool:
    doc = load_doc(item_dir, rel_path)
    if doc is None:
        return False
    headings = [normalize_key(h) for h in doc.get("_headings", [])] if doc.get("_sections") is not None else []
    keys = {normalize_key(k) for k in doc.keys() if not str(k).startswith("_")}
    for wanted in sections:
        norm = normalize_key(wanted)
        if norm in keys:
            continue
        if any(norm in h or h in norm for h in headings):
            continue
        return False
    return True
