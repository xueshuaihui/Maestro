import sqlite3, pathlib
ROOT=pathlib.Path(__file__).resolve().parents[1]
old=(ROOT/'tests/fixtures/schema_v1_2.sql').read_text()
mig=(ROOT/'migrations/0003_v1_2_to_v1_3.sql').read_text()
c=sqlite3.connect(':memory:'); c.execute('PRAGMA foreign_keys=ON'); c.executescript(old)
now='2026-12-02T00:00:00Z'
c.execute("INSERT INTO cli_scan_runs(scan_id,mode,state,started_at,finished_at) VALUES('s1','full','completed',?,?)",(now,now))
c.execute("INSERT INTO cli_scan_candidates(candidate_id,scan_id,candidate_path,source,detection_state,probed_at) VALUES('c1','s1','/Applications/Doubao.app','macos_app','identified',?)",(now,))
c.executescript(mig)
assert c.execute("SELECT value FROM schema_meta WHERE key='schema_version'").fetchone()[0]=='1.3.0'
assert c.execute("SELECT resource_kind FROM cli_scan_candidates WHERE candidate_id='c1'").fetchone()[0]=='cli_executable'
c.execute("INSERT INTO agent_client_apps(app_installation_id,client_kind,display_name,resource_kind,bundle_or_package_id,install_path,fingerprint,last_scan_id,created_at,updated_at) VALUES('doubao-app','doubao-desktop','豆包','desktop_app','com.bytedance.doubao','/Applications/Doubao.app','fp-doubao','s1',?,?)",(now,now))
c.execute("INSERT INTO agent_client_apps(app_installation_id,client_kind,display_name,resource_kind,executable_path,fingerprint,last_scan_id,adapter_state,created_at,updated_at) VALUES('doubao-cli','doubao-cli','Doubao CLI','developer_tool','/usr/local/bin/doubao','fp-cli','s1','pending_validation',?,?)",(now,now))
assert c.execute('SELECT COUNT(*) FROM agent_client_apps').fetchone()[0]==2
assert not c.execute('PRAGMA foreign_key_check').fetchall()
# Negative: invalid resource kind must be rejected.
try:
 c.execute("INSERT INTO agent_client_apps(app_installation_id,client_kind,display_name,resource_kind,fingerprint,created_at,updated_at) VALUES('bad','bad','Bad','cli_executable','bad',?,?)",(now,now))
 raise AssertionError('invalid resource_kind was accepted')
except sqlite3.IntegrityError:
 pass
print('PASS V1.2 -> V1.3 migration; discovery records preserved; FK clean; invalid kind rejected')
