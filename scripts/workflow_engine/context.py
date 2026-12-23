"""Evaluation context for the built-in workflow gate engine.

The 76 built-in check expressions (and the 15 gate veto triggers) are evaluated
against a plain item package directory.  Nothing here imports Tauri or the
Desktop runtime: the engine is a read-mostly offline evaluator plus the writers
in ``engine.py``.

Root objects available to expressions
-------------------------------------
``item``          ``item.yaml`` (level, sensitivity.*, channel, data_change,
                  irreversible_action, debt, external_notice, status, gate_options ...)
``gate_options``  ``item.gate_options`` (e.g. ``gate_options.G5.skipped``)
``smoke``         ``S5/smoke.yaml``
``test``          ``S6/test-report.md`` front matter (executed_rate, regression_coverage,
                  performance_passed, security_passed ...)
``defects``       ``S6/defects.yaml`` (fallback: S6/test-report.md)
``branch``        ``S5/branch.txt`` (simple ``key: value`` text) or item.branch
``ci``            ``S5/ci.log`` (simple ``key: value`` text) or item.ci
``exec``          ``S6/exec.yaml``
``cases``         ``S2/cases.yaml`` ``cases`` list (Collection view)
``clauses``       ``D/clauses.yaml`` ``clauses`` list (ClauseView)
``evidence``      ``D/evidence/index.yaml`` ``items`` list (EvidenceView)
``ledger``        ``D/ledger.yaml`` ``entries`` list (LedgerView)
``capabilities``  ``process/capabilities.yaml`` (7 boolean keys)
``approvals``     human approvals for the gate being judged (ApprovalView)
``incident``      ``C/incident.yaml`` (+ graded / impact_complete / reviewers / notified_minutes)
``prd``           ``S2/prd.md`` (+ derived veto flags)
``design``        ``S3/design-review.md`` (+ contract_missing / review_rejected / downstream_started)
``metrics``       observed_hours + computed metric values

Free functions: exists, has_fields, field, has_sections, notified_within, hours_since.
Element predicates (used inside every/any/where/none): measurable, has_owner,
has_decision_and_reason, has_given_when_then, has_measurable_assertion, vague_words,
minute_precision, has_owner_due_verify, has_evidence_mapping, readable,
overdue_unreviewed.

Every document the evaluator touches is recorded in ``ctx.accessed`` so the engine
can apply T18 (ts/version/producer) only to the files a check actually relied on.
"""
from __future__ import annotations

import datetime as dt
import re
from pathlib import Path
from typing import Any

import yaml

from . import documents
from .documents import get_field, normalize_key

VALID_GRADES = ("P0", "P1", "P2", "P3")
NOTIFY_LIMIT_MINUTES = {"P0": 30, "P1": 120}
NO_NOTIFY_SENTINEL = 10**9


def parse_ts(value: Any) -> dt.datetime | None:
    if isinstance(value, dt.datetime):
        parsed = value
    elif isinstance(value, dt.date):
        parsed = dt.datetime(value.year, value.month, value.day, tzinfo=dt.timezone.utc)
    elif isinstance(value, str) and value.strip():
        text = value.strip()
        if text.endswith("Z"):
            text = text[:-1] + "+00:00"
        try:
            parsed = dt.datetime.fromisoformat(text)
        except ValueError:
            return None
    else:
        return None
    if parsed.tzinfo is None:
        parsed = parsed.replace(tzinfo=dt.timezone.utc)
    return parsed.astimezone(dt.timezone.utc)


def _parse_date(value: Any) -> dt.date | None:
    if isinstance(value, dt.datetime):
        return value.date()
    if isinstance(value, dt.date):
        return value
    if isinstance(value, str) and value.strip():
        try:
            return dt.date.fromisoformat(value.strip()[:10])
        except ValueError:
            return None
    return None


# --------------------------------------------------------------------------- #
# value helpers
# --------------------------------------------------------------------------- #
VAGUE_WORDS = (
    "友好",
    "美观",
    "合理",
    "适当",
    "合适",
    "尽快",
    "尽量",
    "良好",
    "较好",
    "等等",
    "大概",
    "可能",
    "差不多",
    "方便",
    "易用",
    "流畅",
    "user-friendly",
    "reasonable",
    "as soon as possible",
    "etc.",
)

MEASURABLE_RE = re.compile(
    r"\d|[=<>]|返回|显示|状态为|状态变为|退出码|输出|包含|等于|小于|大于|至少|不超过|"
    r"报错|error|status|passed|failed|success|denied|allowed",
    re.IGNORECASE,
)


def _strings(value: Any) -> list[str]:
    if isinstance(value, str):
        return [value]
    if isinstance(value, dict):
        out: list[str] = []
        for item in value.values():
            out.extend(_strings(item))
        return out
    if isinstance(value, (list, tuple)):
        out = []
        for item in value:
            out.extend(_strings(item))
        return out
    if value is None:
        return []
    return [str(value)]


def _primary_text(value: Any) -> str:
    if isinstance(value, str):
        return value
    if isinstance(value, dict):
        for key in ("text", "content", "assertion", "then", "title", "finding", "desc", "description"):
            found = value.get(key)
            if isinstance(found, str) and found.strip():
                return found
        return " ".join(_strings(value))
    return "" if value is None else str(value)


def _filled(value: Any) -> bool:
    if value is None:
        return False
    if isinstance(value, str):
        return bool(value.strip())
    if isinstance(value, (list, tuple, dict, set)):
        return len(value) > 0
    return True


def has_vague_words(value: Any) -> bool:
    text = " ".join(_strings(value)).lower()
    return any(word.lower() in text for word in VAGUE_WORDS)


def is_measurable(value: Any) -> bool:
    text = _primary_text(value)
    if not text.strip():
        return False
    if has_vague_words(value):
        return False
    return bool(MEASURABLE_RE.search(text))


def _pred_measurable(item: Any) -> bool:
    if isinstance(item, dict):
        for key in ("assertion", "then", "acceptance", "text", "content"):
            if key in item:
                return is_measurable(item.get(key))
        return is_measurable(item)
    return is_measurable(item)


def _pred_has_owner(item: Any) -> bool:
    if isinstance(item, dict):
        return _filled(item.get("owner"))
    return _filled(item)


def _pred_has_decision_and_reason(item: Any) -> bool:
    if not isinstance(item, dict):
        return False
    decision = item.get("decision", item.get("conclusion", item.get("disposition", item.get("result"))))
    reason = item.get("reason", item.get("rationale", item.get("comment")))
    return _filled(decision) and _filled(reason)


def _pred_has_given_when_then(item: Any) -> bool:
    if not isinstance(item, dict):
        return False
    return _filled(item.get("given")) and _filled(item.get("when")) and _filled(item.get("then"))


def _pred_has_measurable_assertion(item: Any) -> bool:
    if not isinstance(item, dict):
        return is_measurable(item)
    assertion = item.get("assertion", item.get("then"))
    return is_measurable(assertion)


def _pred_minute_precision(item: Any) -> bool:
    if isinstance(item, dict):
        for key in ("at", "time", "ts", "when", "started_at", "occurred_at"):
            value = item.get(key)
            if isinstance(value, str) and value.strip():
                return bool(re.search(r"(?<!\d)\d{1,2}:\d{2}(?!\d)", value))
        text = _primary_text(item)
    else:
        text = _primary_text(item)
    return bool(re.search(r"(?<!\d)\d{1,2}:\d{2}(?!\d)", text or ""))


def _pred_has_owner_due_verify(item: Any) -> bool:
    if not isinstance(item, dict):
        return False
    return _filled(item.get("owner")) and _filled(item.get("due")) and _filled(item.get("verify"))


def _pred_has_evidence_mapping(item: Any) -> bool:
    if not isinstance(item, dict):
        return False
    for key in ("evidence", "evidence_ref", "evidence_mapping", "evidence_index", "evidence_id"):
        if _filled(item.get(key)):
            return True
    return False


def _pred_vague_words(item: Any) -> bool:
    return has_vague_words(item)


BUILTIN_PREDICATES = {
    "measurable": _pred_measurable,
    "has_owner": _pred_has_owner,
    "has_decision_and_reason": _pred_has_decision_and_reason,
    "has_given_when_then": _pred_has_given_when_then,
    "has_measurable_assertion": _pred_has_measurable_assertion,
    "minute_precision": _pred_minute_precision,
    "has_owner_due_verify": _pred_has_owner_due_verify,
    "has_evidence_mapping": _pred_has_evidence_mapping,
    "vague_words": _pred_vague_words,
}

ROOT_NAMES = {
    "item",
    "gate_options",
    "smoke",
    "test",
    "defects",
    "branch",
    "ci",
    "exec",
    "cases",
    "clauses",
    "evidence",
    "ledger",
    "capabilities",
    "approvals",
    "incident",
    "prd",
    "design",
    "metrics",
}

RESULT_WORDS = {"pass", "fail", "skipped", "blocked", "conditional", "reject", "terminate", "missing"}

CASE_KIND_ALIASES = {
    "happy": "happy",
    "normal": "happy",
    "positive": "happy",
    "正例": "happy",
    "正常": "happy",
    "boundary": "boundary",
    "edge": "boundary",
    "边界": "boundary",
    "error": "error",
    "exception": "error",
    "negative": "error",
    "异常": "error",
    "permission": "permission",
    "permission_combo": "permission",
    "权限": "permission",
    "权限组合": "permission",
}

ROLE_ALIASES = {
    "product": "product",
    "product_manager": "product",
    "pm": "product",
    "产品": "product",
    "产品经理": "product",
    "qa": "qa",
    "quality": "qa",
    "test": "qa",
    "测试": "qa",
    "qa_engineer": "qa",
    "engineering": "engineering",
    "engineer": "engineering",
    "dev": "engineering",
    "development": "engineering",
    "研发": "engineering",
    "开发": "engineering",
    "engineering_manager": "engineering",
}


def normalize_case_kind(kind: Any) -> str:
    text = str(kind or "").strip().lower()
    return CASE_KIND_ALIASES.get(text, text)


def normalize_role(role: Any) -> str:
    text = str(role or "").strip().lower()
    return ROLE_ALIASES.get(text, text)


# --------------------------------------------------------------------------- #
# collection views
# --------------------------------------------------------------------------- #
class View:
    """List view with every / any / where / none / count methods."""

    def __init__(self, items: list[Any]):
        self.items = list(items)

    def get_member(self, name: str) -> Any:
        if name in ("count", "total", "length"):
            return len(self.items)
        return None

    def method(self, name: str, args: list[Any]) -> Any:
        if name == "count":
            return len(self.items)
        if name == "every":
            pred = args[0]
            return all(bool(pred(item)) for item in self.items)
        if name == "any":
            pred = args[0]
            return any(bool(pred(item)) for item in self.items)
        if name == "none":
            pred = args[0]
            return not any(bool(pred(item)) for item in self.items)
        if name == "where":
            pred = args[0]
            return View([item for item in self.items if bool(pred(item))])
        if name == "kinds_superset":
            required = {str(x).strip().lower() for x in (args[0] or [])}
            present = set()
            for item in self.items:
                if isinstance(item, dict):
                    kind = item.get("kind", item.get("type"))
                    if kind is not None:
                        present.add(str(kind).strip().lower())
            return required <= present
        raise KeyError(name)


class CasesView(View):
    def __init__(self, items: list[Any], *, deleted_for_pass: bool = False):
        super().__init__(items)
        self.deleted_for_pass = bool(deleted_for_pass)

    def _kinds(self) -> set[str]:
        kinds = set()
        for item in self.items:
            if isinstance(item, dict):
                kinds.add(normalize_case_kind(item.get("kind", item.get("type"))))
        return kinds

    def get_member(self, name: str) -> Any:
        if name == "normal_only":
            kinds = self._kinds()
            return bool(self.items) and kinds <= {"happy"}
        if name == "boundary_missing":
            return "boundary" not in self._kinds()
        if name == "deleted_for_pass":
            return self.deleted_for_pass
        return super().get_member(name)

    def method(self, name: str, args: list[Any]) -> Any:
        if name == "kinds_superset":
            required = {normalize_case_kind(x) for x in (args[0] or [])}
            return required <= self._kinds()
        return super().method(name, args)


class ClausesView(View):
    def __init__(self, items: list[Any], *, out_of_scope: Any = None, out_of_scope_signed: Any = False):
        super().__init__(items)
        self.out_of_scope = out_of_scope
        self.out_of_scope_signed = out_of_scope_signed

    def _clauses(self) -> list[dict[str, Any]]:
        return [item for item in self.items if isinstance(item, dict)]

    def get_member(self, name: str) -> Any:
        if name == "any_unmapped":
            return any(not _filled(c.get("mapped_to")) for c in self._clauses())
        if name == "must_without_owner":
            return any(
                normalize_key(str(c.get("kind", ""))) == "must" and not _filled(c.get("owner"))
                for c in self._clauses()
            )
        if name == "out_of_scope_nonempty":
            return _filled(self.out_of_scope)
        if name == "out_of_scope_signed":
            return bool(self.out_of_scope_signed)
        return super().get_member(name)

    def method(self, name: str, args: list[Any]) -> Any:
        if name == "kinds_superset":
            required = {normalize_key(str(x)) for x in (args[0] or [])}
            present = {normalize_key(str(c.get("kind", ""))) for c in self._clauses()}
            return required <= present
        return super().method(name, args)


class EvidenceView(View):
    pass


class LedgerView(View):
    def __init__(self, items: list[Any], *, today: dt.date | None = None):
        super().__init__(items)
        self.today = today

    def _entry_overdue(self, entry: Any) -> bool:
        if not isinstance(entry, dict):
            return False
        if "overdue_unreviewed" in entry:
            return bool(entry.get("overdue_unreviewed"))
        due = _parse_date(entry.get("next_review_date"))
        if due is None:
            return False
        reviewed = entry.get("last_reviewed_at") or entry.get("reviewed_at")
        if _filled(reviewed):
            reviewed_date = _parse_date(reviewed)
            if reviewed_date is not None and reviewed_date >= due:
                return False
            if isinstance(reviewed, str) and reviewed.strip().lower() in ("true", "yes"):
                return False
        return due < (self.today or dt.date.today())

    def get_member(self, name: str) -> Any:
        if name == "overdue_unreviewed":
            return any(self._entry_overdue(e) for e in self.items)
        return super().get_member(name)


class ApprovalsView(View):
    def _approvals(self) -> list[dict[str, Any]]:
        return [a for a in self.items if isinstance(a, dict)]

    def get_member(self, name: str) -> Any:
        if name == "count":
            return len(self.items)
        if name == "roles":
            return [normalize_role(a.get("role")) for a in self._approvals()]
        return super().get_member(name)

    def method(self, name: str, args: list[Any]) -> Any:
        if name == "roles_superset":
            required = {normalize_role(r) for r in (args[0] or [])}
            present = {normalize_role(a.get("role")) for a in self._approvals() if _filled(a.get("role"))}
            return required <= present
        if name == "all_have_name_and_ts":
            return all(_filled(a.get("name")) and _filled(a.get("ts")) for a in self._approvals()) and bool(
                self._approvals()
            )
        return super().method(name, args)


# --------------------------------------------------------------------------- #
# contexts
# --------------------------------------------------------------------------- #
class _ElementContext:
    def __init__(self, parent: "Context", element: Any):
        self.parent = parent
        self.element = element

    def resolve(self, name: str) -> Any:
        element = self.element
        if isinstance(element, dict):
            if name in element:
                return element[name]
            if "." in name:
                head, rest = name.split(".", 1)
                if head in element:
                    return self.parent.path_lookup(element[head], rest)
        if name == "readable":
            if isinstance(element, dict) and "readable" in element:
                return bool(element["readable"])
            return self.parent.predicate_readable(element)
        if name == "overdue_unreviewed":
            if isinstance(element, dict) and "overdue_unreviewed" in element:
                return bool(element["overdue_unreviewed"])
            return self.parent.predicate_overdue(element)
        if name in BUILTIN_PREDICATES:
            return bool(BUILTIN_PREDICATES[name](element))
        return self.parent.resolve(name)

    def member(self, obj: Any, name: str) -> Any:
        return self.parent.member(obj, name)

    def call(self, name: str, args: list[Any]) -> Any:
        return self.parent.call(name, args)

    def method(self, obj: Any, name: str, args: list[Any]) -> Any:
        return self.parent.method(obj, name, args)

    def child_ctx(self, element: Any) -> "_ElementContext":
        return self.parent.child_ctx(element)


class Context:
    def __init__(
        self,
        item_dir: Path | str,
        *,
        gate_id: str | None = None,
        workflow_key: str | None = None,
        check_states: dict[str, str] | None = None,
        approvals: list[Any] | None = None,
        now: dt.datetime | None = None,
    ):
        self.item_dir = Path(item_dir)
        self.gate_id = gate_id
        self.workflow_key = workflow_key
        self.check_states = dict(check_states or {})
        self._approvals = list(approvals or [])
        self.now = now or dt.datetime.now(dt.timezone.utc)
        if self.now.tzinfo is None:
            self.now = self.now.replace(tzinfo=dt.timezone.utc)
        self.accessed: set[str] = set()
        self._docs: dict[str, Any] = {}
        self._roots: dict[str, Any] = {}

    # -- bookkeeping -------------------------------------------------------- #
    def begin_check(self) -> None:
        self.accessed.clear()

    def _doc(self, rel: str) -> Any:
        key = str(rel).replace("\\", "/").lstrip("./")
        self.accessed.add(key.split("#", 1)[0])
        if key not in self._docs:
            self._docs[key] = documents.load_doc(self.item_dir, key)
        return self._docs[key]

    def _yaml_doc(self, rel: str) -> dict[str, Any]:
        doc = self._doc(rel)
        return doc if isinstance(doc, dict) else {}

    def _exists_raw(self, rel: str) -> bool:
        self.accessed.add(str(rel).replace("\\", "/").split("#", 1)[0])
        return documents.exists(self.item_dir, rel)

    def fs_exists(self, rel: str) -> bool:
        """File existence probe without adding to the accessed trace (derived flags)."""
        return documents.exists(self.item_dir, rel)

    def child_ctx(self, element: Any) -> _ElementContext:
        return _ElementContext(self, element)

    # -- root providers ----------------------------------------------------- #
    def root(self, name: str) -> Any:
        if name not in self._roots:
            self._roots[name] = getattr(self, f"_root_{name}")()
        return self._roots[name]

    def _item(self) -> dict[str, Any]:
        return self._yaml_doc("item.yaml")

    def _root_item(self) -> dict[str, Any]:
        return self._item()

    def _root_gate_options(self) -> dict[str, Any]:
        options = self._item().get("gate_options")
        return options if isinstance(options, dict) else {}

    def _root_smoke(self) -> dict[str, Any]:
        return self._yaml_doc("S5/smoke.yaml")

    def _root_exec(self) -> dict[str, Any]:
        doc = dict(self._yaml_doc("S6/exec.yaml"))
        total = doc.get("total")
        passed = doc.get("passed")
        if "pass_rate" not in doc and isinstance(total, (int, float)) and total and isinstance(passed, (int, float)):
            doc["pass_rate"] = passed / total
        return doc

    def _root_test(self) -> dict[str, Any]:
        doc = dict(self._yaml_doc("S6/test-report.md"))
        if not doc and self.fs_exists("S6/test-report.yaml"):
            doc = dict(self._yaml_doc("S6/test-report.yaml"))
        if "executed_rate" not in doc:
            executed = doc.get("executed", doc.get("passed"))
            total = doc.get("total", doc.get("cases_total"))
            if isinstance(executed, (int, float)) and isinstance(total, (int, float)) and total:
                doc["executed_rate"] = executed / total
        if "regression_coverage" not in doc:
            covered = doc.get("regression_passed", doc.get("regression_covered"))
            total = doc.get("regression_total")
            if isinstance(covered, (int, float)) and isinstance(total, (int, float)) and total:
                doc["regression_coverage"] = covered / total
        return doc

    def _root_defects(self) -> dict[str, Any]:
        if documents.exists(self.item_dir, "S6/defects.yaml"):
            return dict(self._yaml_doc("S6/defects.yaml"))
        return dict(self._root_test())

    def _parse_keyvalue_text(self, rel: str) -> dict[str, Any]:
        if not documents.exists(self.item_dir, rel):
            return {}
        doc = self._doc(rel)
        if isinstance(doc, dict) and "_raw" in doc and isinstance(doc["_raw"], str):
            text = doc["_raw"]
            parsed: dict[str, Any] = {}
            try:
                loaded = yaml.safe_load(text)
                if isinstance(loaded, dict):
                    return {str(k): v for k, v in loaded.items()}
            except yaml.YAMLError:
                pass
            for line in text.splitlines():
                if ":" in line:
                    key, _, value = line.partition(":")
                    parsed[key.strip()] = value.strip()
                elif "=" in line:
                    key, _, value = line.partition("=")
                    parsed[key.strip()] = value.strip()
            return parsed
        return doc if isinstance(doc, dict) else {}

    def _root_branch(self) -> dict[str, Any]:
        parsed = self._parse_keyvalue_text("S5/branch.txt")
        if parsed:
            return parsed
        branch = self._item().get("branch")
        return branch if isinstance(branch, dict) else {}

    def _root_ci(self) -> dict[str, Any]:
        parsed = self._parse_keyvalue_text("S5/ci.log")
        if parsed:
            return parsed
        ci = self._item().get("ci")
        return ci if isinstance(ci, dict) else {}

    def _root_cases(self) -> CasesView:
        doc = self._yaml_doc("S2/cases.yaml")
        items = doc.get("cases")
        if not isinstance(items, list):
            items = doc.get("items") if isinstance(doc.get("items"), list) else []
        return CasesView(items, deleted_for_pass=bool(doc.get("deleted_for_pass")))

    def _root_clauses(self) -> ClausesView:
        doc = self._yaml_doc("D/clauses.yaml")
        items = doc.get("clauses")
        if not isinstance(items, list):
            items = doc.get("items") if isinstance(doc.get("items"), list) else []
        return ClausesView(
            items,
            out_of_scope=doc.get("out_of_scope"),
            out_of_scope_signed=bool(doc.get("out_of_scope_signed")),
        )

    def _root_evidence(self) -> EvidenceView:
        doc = self._yaml_doc("D/evidence/index.yaml")
        items = doc.get("items")
        if not isinstance(items, list):
            items = doc.get("evidence") if isinstance(doc.get("evidence"), list) else []
        enriched: list[dict[str, Any]] = []
        for raw in items:
            if not isinstance(raw, dict):
                raw = {"text": str(raw)}
            entry = dict(raw)
            rel = entry.get("file") or entry.get("path")
            if isinstance(rel, str) and rel.strip():
                meta = documents.load_meta(self.item_dir, rel)
                for key in documents.T18_FIELDS:
                    if not _filled(entry.get(key)):
                        entry[key] = meta.get(key, "")
                entry["readable"] = (
                    bool(entry.get("readable"))
                    if "readable" in entry
                    else documents.file_readable(self.item_dir, rel)
                )
            else:
                entry["readable"] = bool(entry.get("readable"))
            entry.setdefault("screenshot_only", False)
            enriched.append(entry)
        return EvidenceView(enriched)

    def _root_ledger(self) -> LedgerView:
        doc = self._yaml_doc("D/ledger.yaml")
        items = doc.get("entries")
        if not isinstance(items, list):
            items = doc.get("items") if isinstance(doc.get("items"), list) else []
        return LedgerView(items, today=self.now.date())

    def _root_capabilities(self) -> dict[str, bool]:
        doc = self._yaml_doc("process/capabilities.yaml")
        result: dict[str, bool] = {}
        for key in (
            "branch_protection",
            "ci_pipeline",
            "env_matrix",
            "test_data",
            "gray_release",
            "monitoring",
            "artifact_version",
        ):
            value = doc.get(key)
            if isinstance(value, dict):
                value = value.get("enabled", value.get("present", value.get("value")))
            result[key] = bool(value)
        return result

    def _root_approvals(self) -> ApprovalsView:
        return ApprovalsView(self._approvals)

    def _root_incident(self) -> dict[str, Any]:
        raw = self._yaml_doc("C/incident.yaml")
        doc = dict(raw)
        grade = doc.get("grade")
        doc["graded"] = isinstance(grade, str) and grade in VALID_GRADES
        impact = doc.get("impact") if isinstance(doc.get("impact"), dict) else {}
        doc["impact"] = impact
        doc["impact_complete"] = all(k in impact and impact.get(k) is not None for k in ("users", "funds", "data", "duration"))
        reviewers_raw = doc.get("reviewers")
        reviewers: list[dict[str, Any]] = []
        if isinstance(reviewers_raw, list):
            for entry in reviewers_raw:
                if isinstance(entry, dict):
                    name = entry.get("reviewer", entry.get("name", entry.get("id")))
                    normalized = dict(entry)
                    normalized["reviewer"] = name
                    normalized["name"] = entry.get("name", name)
                    reviewers.append(normalized)
                elif isinstance(entry, str):
                    reviewers.append({"reviewer": entry, "name": entry})
        doc["reviewers"] = View(reviewers)
        incident_at = parse_ts(doc.get("incident_at"))
        notified_at = parse_ts(doc.get("notified_at"))
        if incident_at is None:
            minutes: Any = None
        elif notified_at is None:
            minutes = NO_NOTIFY_SENTINEL
        else:
            minutes = (notified_at - incident_at).total_seconds() / 60.0
        doc["notified_minutes"] = minutes
        doc["mitigation_verified"] = bool(doc.get("mitigation_verified"))
        doc["closed"] = bool(doc.get("closed"))
        doc["recovery_announced"] = bool(doc.get("recovery_announced"))
        doc["repeat_within_30d"] = bool(doc.get("repeat_within_30d"))
        doc["submitter"] = doc.get("submitter") or ""
        return doc

    def _root_prd(self) -> dict[str, Any]:
        raw = self._yaml_doc("S2/prd.md")
        doc = dict(raw)
        acceptance = get_field(doc, "acceptance")
        if "acceptance_unmeasurable" not in doc:
            if isinstance(acceptance, list):
                doc["acceptance_unmeasurable"] = not all(is_measurable(x) for x in acceptance) if acceptance else True
            else:
                text = str(acceptance or "")
                items = [ln.strip("-* ") for ln in text.splitlines() if ln.strip()]
                doc["acceptance_unmeasurable"] = not items or not all(is_measurable(x) for x in items)
        if "missing_field_permission_matrix" not in doc:
            doc["missing_field_permission_matrix"] = not (
                _filled(get_field(doc, "permissions")) and _filled(get_field(doc, "data"))
            )
        if "missing_tracking_plan" not in doc:
            has_tracking = _filled(get_field(doc, "tracking")) or _filled(get_field(doc, "tracking_plan"))
            if not has_tracking:
                has_tracking = any("tracking" in str(k).lower() or "埋点" in str(k) for k in doc.keys())
            if not has_tracking:
                has_tracking = "埋点" in str(doc.get("_raw", ""))
            doc["missing_tracking_plan"] = not has_tracking
        if "core_hypothesis_unverified" not in doc:
            doc["core_hypothesis_unverified"] = doc.get("core_hypothesis_verified") is False
        return doc

    def _root_design(self) -> dict[str, Any]:
        raw = self._yaml_doc("S3/design-review.md")
        doc = dict(raw)
        if "contract_missing" not in doc:
            doc["contract_missing"] = not self.fs_exists("S3/contract.md")
        if "review_rejected" not in doc:
            decision = str(doc.get("decision", "")).strip().lower()
            doc["review_rejected"] = decision in ("rejected", "reject", "不通过", "驳回", "failed")
        if "downstream_started" not in doc:
            doc["downstream_started"] = bool(self._item().get("downstream_started")) or self.fs_exists(
                "S4/plan.md"
            )
        return doc

    def _root_metrics(self) -> dict[str, Any]:
        doc: dict[str, Any] = {}
        item_metrics = self._item().get("metrics")
        if isinstance(item_metrics, dict):
            doc.update(item_metrics)
        if "observed_hours" not in doc:
            for rel in ("S7/gray.yaml", "S8/verify.md"):
                probe = self._yaml_doc(rel)
                if _filled(probe.get("observed_hours")):
                    doc["observed_hours"] = probe.get("observed_hours")
                    break
        if "observed_hours" not in doc:
            release = parse_ts(self._yaml_doc("S7/release.md").get("released_at"))
            if release is not None:
                doc["observed_hours"] = max(0.0, (self.now - release).total_seconds() / 3600.0)
        # read-only metric snapshot values (no write-back here)
        try:
            from . import metrics as _metrics

            snapshot = _metrics.compute_metrics(self.item_dir, now=self.now)
            for key, payload in snapshot.items():
                value = payload.get("value")
                if value is not None:
                    doc[key] = value
        except Exception:  # pragma: no cover - metrics must never break evaluation
            pass
        return doc

    # -- resolve / member / call / method ---------------------------------- #
    def path_lookup(self, obj: Any, dotted: str) -> Any:
        current = obj
        for part in dotted.split("."):
            current = self.member(current, part)
        return current

    def resolve(self, name: str) -> Any:
        if name in RESULT_WORDS:
            return name
        if name in self.check_states:
            return self.check_states[name]
        if "/" in name:
            return self._resolve_doc_style(name)
        if "." in name:
            head, rest = name.split(".", 1)
            if head in ROOT_NAMES:
                return self.path_lookup(self.root(head), rest)
        if name in ROOT_NAMES:
            return self.root(name)
        item = self._item()
        if name in item:
            return item[name]
        if name == "notified_minutes":
            return self.root("incident").get("notified_minutes")
        defaults = {
            "tested_commit": None,
            "head_commit": None,
            "released": False,
            "archived": False,
            "online_issues_open": 0,
        }
        if name in defaults:
            return defaults[name]
        return None

    def _resolve_doc_style(self, name: str) -> Any:
        ext_end = -1
        for ext in (".markdown", ".yaml", ".yml", ".json", ".md", ".txt", ".sql", ".sh", ".log"):
            idx = name.find(ext)
            if idx != -1:
                ext_end = idx + len(ext)
                break
        if ext_end == -1:
            path, tail = name, ""
        else:
            path, tail = name[:ext_end], name[ext_end:]
        if tail.startswith("."):
            tail = tail[1:]
        doc = self._doc(path)
        if not tail:
            return bool(doc)
        if tail.startswith("missing_"):
            key = tail[len("missing_") :]
            if doc is None:
                return True
            value = get_field(doc, key)
            return not _filled(value)
        if doc is None:
            return ""
        return get_field(doc, tail)

    def member(self, obj: Any, name: str) -> Any:
        if isinstance(obj, View):
            return obj.get_member(name)
        if isinstance(obj, dict):
            return obj.get(name)
        if isinstance(obj, list):
            if name in ("count", "total", "length"):
                return len(obj)
            if name.isdigit() and int(name) < len(obj):
                return obj[int(name)]
            return None
        if isinstance(obj, str):
            if name in ("count", "length"):
                return len(obj)
            return None
        return None

    def predicate_readable(self, element: Any) -> bool:
        if isinstance(element, dict):
            rel = element.get("file") or element.get("path")
            if isinstance(rel, str) and rel.strip():
                return documents.file_readable(self.item_dir, rel)
            return bool(element.get("readable"))
        if isinstance(element, str) and element.strip():
            return documents.file_readable(self.item_dir, element)
        return False

    def predicate_overdue(self, element: Any) -> bool:
        view = LedgerView([element], today=self.now.date())
        return view._entry_overdue(element)

    def call(self, name: str, args: list[Any]) -> Any:
        if name == "exists":
            return self._exists_raw(str(args[0]))
        if name == "has_fields":
            rel = str(args[0])
            doc = self._doc(rel)
            if not isinstance(doc, dict):
                return False
            for field_name in args[1] or []:
                if not _filled(get_field(doc, str(field_name))):
                    return False
            return True
        if name == "field":
            rel = str(args[0])
            doc = self._doc(rel)
            if not isinstance(doc, dict):
                return ""
            return get_field(doc, str(args[1]))
        if name == "has_sections":
            rel = str(args[0])
            doc = self._doc(rel)
            if not isinstance(doc, dict):
                return False
            return documents.has_sections(self.item_dir, rel, [str(x) for x in (args[1] or [])])
        if name == "notified_within":
            grade = str(args[0]) if args else ""
            limit = NOTIFY_LIMIT_MINUTES.get(grade)
            if limit is None:
                return True
            incident = self.root("incident")
            minutes = incident.get("notified_minutes")
            if not isinstance(minutes, (int, float)):
                return False
            return minutes <= limit
        if name == "hours_since":
            spec = str(args[0])
            rel, _, key = spec.partition("#")
            value = self.call("field", [rel, key])
            stamp = parse_ts(value)
            if stamp is None:
                return float("inf")
            return (self.now - stamp).total_seconds() / 3600.0
        raise KeyError(f"unknown function {name}")

    def method(self, obj: Any, name: str, args: list[Any]) -> Any:
        if isinstance(obj, View):
            return obj.method(name, args)
        if obj is None or (isinstance(obj, str) and not obj.strip()):
            if name == "count":
                return 0
            if name in ("every", "kinds_superset", "roles_superset", "all_have_name_and_ts"):
                return False
            if name in ("any", "none"):
                return False
            if name == "where":
                return View([])
            raise KeyError(name)
        if isinstance(obj, list):
            return View(obj).method(name, args)
        if isinstance(obj, str):
            lines = [ln.strip().lstrip("-*• ").strip() for ln in obj.splitlines() if ln.strip()]
            return View(lines).method(name, args)
        if isinstance(obj, dict):
            if name == "count":
                return len(obj)
            return View([obj]).method(name, args)
        raise KeyError(f"unsupported method {name} on {type(obj).__name__}")
