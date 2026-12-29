#!/usr/bin/env python3
"""I2-T01 live SQLite guards for the member role qualification subset chain.

Loads the frozen `contracts/schema.sql` (no DDL change, no new migration) and
exercises the live triggers that enforce:

  workflow/node required role version ∈ team_member_role_qualifications
  team_member_role_qualifications ⊆ employee_role_qualifications

Positive and negative cases cover subset, non-subset, unknown role, empty
qualification, duplicate/idempotent writes, and role/employee asset independence.
This is a static guard on the schema; all runtime desktop behaviour stays
NOT_TESTED and is verified separately by the independent Client Verifier.
"""
from pathlib import Path
import sqlite3

ROOT = Path(__file__).resolve().parents[1]
sql = (ROOT / "contracts/schema.sql").read_text(encoding="utf-8")
conn = sqlite3.connect(":memory:")
conn.execute("PRAGMA foreign_keys=ON")
conn.executescript(sql)
now = "2026-12-29T00:00:00Z"


def ins(table, **kw):
    cols = ",".join(kw)
    qs = ",".join("?" for _ in kw)
    conn.execute(f"INSERT INTO {table} ({cols}) VALUES ({qs})", tuple(kw.values()))


def must_fail(label, fn, expected=None):
    try:
        fn()
    except sqlite3.IntegrityError as exc:
        assert expected is None or expected in str(exc), f"{label}: unexpected message {exc}"
        print("PASS reject:", label, "->", exc)
        return
    raise AssertionError("expected integrity rejection: " + label)


def must_pass(label, fn):
    fn()
    print("PASS accept:", label)


def columns(table):
    return {row[1] for row in conn.execute(f"PRAGMA table_info({table})").fetchall()}


# --- Baseline: two published roles, two employees, one qualified member ---
ins("projects", project_id="p1", name="P1", workspace_root="/tmp/p1", created_at=now, updated_at=now)
ins("project_repositories", repository_id="repo1", project_id="p1", name="main", canonical_root="/tmp/p1", created_at=now, updated_at=now)
for role_id, name in [("role1", "Engineer"), ("role2", "Reviewer")]:
    ins("role_definitions", role_id=role_id, name=name, status="published", current_version_id=f"rv-{role_id}", created_at=now, updated_at=now)
    ins("role_versions", role_version_id=f"rv-{role_id}", role_id=role_id, version_no=1, status="published", created_at=now)
ins("employee_profiles", employee_id="e1", display_name="E1", created_at=now, updated_at=now)
ins("employee_profiles", employee_id="e2", display_name="E2", created_at=now, updated_at=now)
ins("employee_role_qualifications", employee_id="e1", role_id="role1", qualification_source="profile", granted_at=now)
ins("team_definitions", team_id="team1", name="Team", created_at=now, updated_at=now)
ins("team_versions", team_version_id="tv1", team_id="team1", version_no=1, status="published", created_at=now)
ins("team_version_members", team_member_id="tm1", team_version_id="tv1", employee_id="e1")
ins("team_version_members", team_member_id="tm2", team_version_id="tv1", employee_id="e2")
ins("workflow_definitions", workflow_id="wf1", name="Workflow", created_at=now, updated_at=now)
ins("workflow_versions", workflow_version_id="wfv1", workflow_id="wf1", version_no=1, status="published", created_at=now)
ins("workflow_nodes", node_definition_id="nd1", workflow_version_id="wfv1", node_key="dev", title="Dev", node_type="agent_task", required_role_version_id="rv-role1")
ins("workflow_nodes", node_definition_id="nd2", workflow_version_id="wfv1", node_key="review", title="Review", node_type="agent_task", required_role_version_id="rv-role2")
ins("work_items", work_item_id="wi1", project_id="p1", title="WI1", created_at=now, updated_at=now)
ins("work_item_revisions", work_item_revision_id="wir1", work_item_id="wi1", revision_no=1, title="WI1", workflow_version_id="wfv1", team_version_id="tv1", workflow_snapshot_json="{}", team_snapshot_json="{}", executor_plan_json="{}", repository_id="repo1", created_at=now)
ins("workflow_runs", workflow_run_id="run1", work_item_id="wi1", work_item_revision_id="wir1", workflow_version_id="wfv1", team_version_id="tv1", created_at=now)
ins("development_iterations", iteration_id="it1", work_item_id="wi1", work_item_revision_id="wir1", iteration_no=1, name="Iteration 1", created_at=now, updated_at=now)
ins("development_iteration_revisions", iteration_revision_id="itr1", iteration_id="it1", work_item_revision_id="wir1", revision_no=1, name="I1", status="planned", created_at=now)
ins("development_tasks", development_task_id="dt1", work_item_id="wi1", work_item_revision_id="wir1", iteration_id="it1", task_key="DEV-1", title="Dev Task", required_role_version_id="rv-role1", created_at=now, updated_at=now)
ins("development_task_revisions", development_task_revision_id="dtr1", development_task_id="dt1", revision_no=1, work_item_revision_id="wir1", iteration_id="it1", iteration_revision_id="itr1", title="Dev Task", description="Do dev", required_role_version_id="rv-role1", created_at=now)
ins("node_tasks", node_task_id="ntqa", workflow_run_id="run1", task_kind="workflow_node", node_definition_id="nd2", node_key="review", generation_no=0, title="Review", node_type="agent_task", state="running", created_at=now, updated_at=now)
ins("cli_installations", installation_id="cli1", cli_kind="dsh", display_name="DSH", executable_path="/bin/dsh", fingerprint="fp1", source="manual", created_at=now, updated_at=now)

# 1. Positive: team member qualification ⊆ employee global qualification.
must_pass("qualified member role subset", lambda: ins("team_member_role_qualifications", team_member_id="tm1", role_version_id="rv-role1"))
must_pass("qualified executor mapping for required node role", lambda: ins("node_executor_mappings", mapping_id="map1", work_item_revision_id="wir1", node_definition_id="nd1", team_member_id="tm1", employee_id="e1"))

# 2. Negative: non-subset (superset of employee global qualification).
must_fail(
    "non-subset team member role qualification",
    lambda: ins("team_member_role_qualifications", team_member_id="tm1", role_version_id="rv-role2"),
    "team member role qualification must be included in employee global role qualification",
)

# 3. Negative: unknown role version (subset guard fires before FK, fail-closed).
must_fail(
    "unknown role version",
    lambda: ins("team_member_role_qualifications", team_member_id="tm1", role_version_id="rv-unknown"),
    "team member role qualification must be included in employee global role qualification",
)
must_fail(
    "unknown global role definition",
    lambda: ins("employee_role_qualifications", employee_id="e2", role_id="role-unknown", qualification_source="profile", granted_at=now),
)

# 4. Negative: empty qualification cannot satisfy a required workflow node role
#    or a required development task claim.
must_fail(
    "empty qualification executor mapping",
    lambda: ins("node_executor_mappings", mapping_id="map-empty", work_item_revision_id="wir1", node_definition_id="nd1", team_member_id="tm2", employee_id="e2"),
    "executor team member does not hold the workflow node required role version",
)
must_fail(
    "empty qualification development task claim",
    lambda: ins("development_task_claims", claim_id="claim-empty", development_task_id="dt1", development_task_revision_id="dtr1", employee_id="e2", team_member_id="tm2", claim_state="active", claimed_at=now),
    "development task claim must use a qualified enabled member from the task team snapshot",
)

# 5. Duplicate / idempotent writes: strict PK rejects, OR IGNORE replays safely.
must_fail(
    "duplicate qualification row",
    lambda: ins("team_member_role_qualifications", team_member_id="tm1", role_version_id="rv-role1"),
)
conn.execute("INSERT OR IGNORE INTO team_member_role_qualifications (team_member_id, role_version_id) VALUES ('tm1', 'rv-role1')")
count = conn.execute("SELECT COUNT(*) FROM team_member_role_qualifications WHERE team_member_id='tm1' AND role_version_id='rv-role1'").fetchone()[0]
assert count == 1, "idempotent replay must not duplicate the qualification"
print("PASS accept: idempotent qualification replay stays a single row")

# 6. Role and employee assets stay independent: no employee/CLI/team/session
#    binding columns on role tables, and no CLI/team/session columns on employees.
for table in ("role_definitions", "role_versions"):
    cols = columns(table)
    forbidden = cols & {"employee_id", "cli_installation_id", "team_id", "employee_session_id", "host_session_id"}
    assert not forbidden, f"{table} must not bind employee/CLI/team/session, found {forbidden}"
assert not (columns("employee_profiles") & {"cli_installation_id", "team_id", "employee_session_id", "host_session_id"})
print("PASS: role/employee asset independence columns verified")

assert not conn.execute("PRAGMA foreign_key_check").fetchall()
print("PASS: foreign_key_check clean")
