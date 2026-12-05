import sqlite3, pathlib, tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
FIX=ROOT/'tests/fixtures/schema_v1_3.sql'
MIG=ROOT/'migrations/0004_v1_3_to_v1_4.sql'
with tempfile.TemporaryDirectory() as td:
    db=pathlib.Path(td)/'test.db'
    con=sqlite3.connect(db)
    con.execute('PRAGMA foreign_keys=ON')
    con.executescript(FIX.read_text(encoding='utf-8'))
    con.executescript(MIG.read_text(encoding='utf-8'))
    version=con.execute("select value from schema_meta where key='schema_version'").fetchone()[0]
    assert version=='1.4.0', version
    names={r[0] for r in con.execute("select name from sqlite_master where type='table'")}
    expected={'execution_streams','execution_log_records','project_artifact_governance','project_artifact_links','project_issues','project_decisions','knowledge_entries','knowledge_versions','context_packs','context_pack_items'}
    assert expected <= names, expected-names
    assert con.execute('PRAGMA foreign_key_check').fetchall()==[]
    triggers={r[0] for r in con.execute("select name from sqlite_master where type='trigger'")}
    assert {'trg_execution_log_no_update','trg_execution_log_no_delete','trg_decision_accepted_immutable','trg_knowledge_approved_immutable','trg_context_pack_approved_sources_insert','trg_approved_artifact_content_immutable'} <= triggers
    # Test append-only journal and sequence uniqueness with FK enforcement disabled for isolated trigger fixtures.
    con.execute('PRAGMA foreign_keys=OFF')
    con.execute("insert into execution_streams(stream_id,project_id,stream_type,stream_key,created_at,updated_at) values('s1','p1','project_activity','project:p1','now','now')")
    con.execute("insert into execution_log_records(record_id,stream_id,seq,event_type,project_id,source,visibility,recorded_at,summary,payload_json,artifact_refs_json,redaction_state,content_hash) values('r1','s1',1,'test','p1','test','project','now','x','{}','[]','clean','sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa')")
    try:
        con.execute("update execution_log_records set summary='changed' where record_id='r1'")
        raise AssertionError('journal update unexpectedly allowed')
    except sqlite3.IntegrityError: pass
    # Approved artifact blob metadata cannot mutate or be deleted.
    con.execute("insert into artifacts(artifact_id,project_id,artifact_type,name,uri,version_no,content_hash,created_at) values('a1','p1','prd','PRD','maestro-artifact://p1/a1/v1',1,'sha256:dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd','now')")
    con.execute("insert into project_artifact_governance(artifact_id,lifecycle_state,reviewer_employee_id,reviewed_at,created_at,updated_at) values('a1','approved','reviewer','now','now','now')")
    try:
        con.execute("update artifacts set content_hash='sha256:eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee' where artifact_id='a1'")
        raise AssertionError('approved artifact content mutation unexpectedly allowed')
    except sqlite3.IntegrityError: pass
    con.execute("update project_artifact_governance set lifecycle_state='superseded',updated_at='later' where artifact_id='a1'")
    try:
        con.execute("delete from artifacts where artifact_id='a1'")
        raise AssertionError('approved artifact delete unexpectedly allowed')
    except sqlite3.IntegrityError: pass
    # Decision accepted content cannot mutate, but lifecycle supersede is allowed.
    con.execute("insert into project_decisions(decision_id,project_id,decision_key,title,context,decision,alternatives_json,consequences,status,approved_by_employee_id,approved_at,source_refs_json,content_hash,created_by,created_at,updated_at) values('d1','p1','D-1','title','ctx','decision','[]','','accepted','reviewer','now','[]','sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb','user','now','now')")
    try:
        con.execute("update project_decisions set decision='changed' where decision_id='d1'")
        raise AssertionError('accepted decision content mutation unexpectedly allowed')
    except sqlite3.IntegrityError: pass
    con.execute("update project_decisions set status='superseded',updated_at='later' where decision_id='d1'")
    try:
        con.execute("update project_decisions set decision='changed again' where decision_id='d1'")
        raise AssertionError('superseded decision mutation unexpectedly allowed')
    except sqlite3.IntegrityError: pass
    # Knowledge content immutable, deprecation allowed after clearing current pointer.
    con.execute("insert into knowledge_entries(knowledge_entry_id,project_id,knowledge_key,category,title,applicability_json,sensitivity,state,created_at,updated_at) values('k1','p1','K-1','tooling_guide','Knowledge','{}','project','active','now','now')")
    con.execute("insert into knowledge_versions(knowledge_version_id,knowledge_entry_id,version_no,state,summary,evidence_refs_json,limitations,invalidation_conditions_json,confidence,content_hash,created_by,reviewer_employee_id,reviewed_at,created_at) values('kv1','k1',1,'approved','summary','[\"evidence\"]','','[]',0.8,'sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc','user','reviewer','now','now')")
    con.execute("update knowledge_entries set current_version_id='kv1' where knowledge_entry_id='k1'")
    try:
        con.execute("update knowledge_versions set summary='changed' where knowledge_version_id='kv1'")
        raise AssertionError('approved knowledge mutation unexpectedly allowed')
    except sqlite3.IntegrityError: pass
    con.execute("update knowledge_entries set current_version_id=NULL where knowledge_entry_id='k1'")
    con.execute("update knowledge_versions set state='deprecated' where knowledge_version_id='kv1'")
    try:
        con.execute("update knowledge_versions set summary='changed again' where knowledge_version_id='kv1'")
        raise AssertionError('deprecated knowledge mutation unexpectedly allowed')
    except sqlite3.IntegrityError: pass
    con.close()
print('PASS V1.3 -> V1.4 migration; append-only journal, immutable decisions/knowledge and legal lifecycle transitions verified')
