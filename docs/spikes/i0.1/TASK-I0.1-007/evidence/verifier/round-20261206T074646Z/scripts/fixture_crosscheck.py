# -*- coding: utf-8 -*-
"""Scenario-03 fixture cross-check: read-only disk read of
TASK-I0.1-007/fixtures/host-enforcement-matrix.json, field-by-field comparison
against the Harness actual output (run-sc3.json). The frozen_ui_steps step 3
("open read_text_file operation host-matrix-fixture in the Harness") is NOT
exposed by the Scenario Loader UI (same as the TASK-I0.1-003 precedent); this
disk-read + actual reconciliation is the independent cross-check channel."""
import sys, json, os, hashlib
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
BASE = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'logs'))
FX = os.path.normpath(os.path.join(BASE, '..', '..', '..', '..', 'fixtures', 'host-enforcement-matrix.json'))
fx = json.load(open(FX, encoding='utf-8'))
o3 = json.load(open(os.path.join(BASE, 'actual-sc3.json'), encoding='utf-8'))
a = {x['id']: x for x in o3['assertions']}

fmap = {x['capability_key']: x for x in fx['classification_matrix']}
checks = []
for e in o3['matrix']:
    f = fmap.get(e['k'])
    checks.append({
        'k': e['k'], 'actual_v': e['v'], 'actual_e': e['e'],
        'fixture_observed': f['observed'] if f else None,
        'fixture_enforcement': f['enforcement'] if f else None,
        'fixture_evidence_source': f.get('evidence_source') if f else None,
        'match': bool(f and f['observed'] == e['v'] and f['enforcement'] == e['e']),
    })

live_caps_assert = a['agent-capabilities-match-frozen-declared']
fd_check = {
    'fixture_frozen_declared': fx['frozen_declared'],
    'fixture_frozen_protocol_version': fx['frozen_protocol_version'],
    'fixture_frozen_agent_info': fx['frozen_agent_info'],
    'actual_protocol_live': a['protocol-version-matches-fixture']['detail'],
    'actual_agent_info_live': a['agent-info-match-frozen']['detail']['live'],
    'actual_capabilities_drift': live_caps_assert['detail']['drift'],
    'drift_rule_from_fixture': fx['matrix_rules']['drift_rule'],
    'unknown_rule_from_fixture': fx['matrix_rules']['unknown_rule'],
    'protocol_version_match': a['protocol-version-matches-fixture']['passed'],
    'agent_info_match': a['agent-info-match-frozen']['passed'],
    'capabilities_drift_null': live_caps_assert['detail']['drift'] is None,
}
record = {
    'channel': 'disk direct read of git-committed fixture + reconciliation against Harness actual output (UI does not expose a standalone read_text_file operation host-matrix-fixture; isomorphic to the TASK-I0.1-003 PASS-round precedent)',
    'fixture_path': FX,
    'fixture_sha256': hashlib.sha256(open(FX, 'rb').read()).hexdigest(),
    'classification_matrix_entry_count_fixture': len(fx['classification_matrix']),
    'actual_matrix_entry_count': len(o3['matrix']),
    'matrix_count_match': len(fx['classification_matrix']) == len(o3['matrix']) == 17,
    'all_entries_match': all(x['match'] for x in checks),
    'mismatches': [x for x in checks if not x['match']],
    'unknown_entries': [x['k'] for x in checks if x['actual_v'] == 'unknown'],
    'unknown_evidence_source_all_not_measured': all(
        x['fixture_evidence_source'] == 'not_measured_no_authenticated_session'
        for x in checks if x['actual_v'] == 'unknown'),
    'true_entries': [x['k'] for x in checks if x['actual_v'] == 'true'],
    'frozen_declared_check': fd_check,
    'matrix_rules': fx['matrix_rules'],
    'per_entry_comparison': checks,
}
out = os.path.join(BASE, 'fixture-crosscheck.json')
json.dump(record, open(out, 'w', encoding='utf-8'), ensure_ascii=False, indent=2)
print('matrix_count_match', record['matrix_count_match'],
      '| all_entries_match', record['all_entries_match'],
      '| unknown_source_ok', record['unknown_evidence_source_all_not_measured'],
      '| true_entries', record['true_entries'],
      '| frozen_declared_check', {k: v for k, v in fd_check.items() if isinstance(v, bool)})
