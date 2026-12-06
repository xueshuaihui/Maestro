from pathlib import Path
import copy
import yaml, json
from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[1]
cfg = yaml.safe_load((ROOT / '.maestro/collaboration.yaml').read_text(encoding='utf-8'))
schema = json.loads((ROOT / '.maestro/schemas/collaboration.schema.json').read_text(encoding='utf-8'))
Draft202012Validator.check_schema(schema)

ENABLED_MODES = {'main_branch_fast_forward_cas', 'serialized_main_update_pr'}


def check_hosting_gate(config, schema_):
    """Mode-aware collaboration gate.

    Preserves the original intent: never allow an unverified or undefined
    enablement. Disabled must be self-consistent (mode disabled, no profile).
    Enabled must name a real claim mode and a hosted profile whose declared
    write path matches that mode; CAS may only be claimed in CAS mode, and
    serialized mode must state cas_verified is False (fail-closed).
    """
    Draft202012Validator(schema_).validate(config)
    enabled = config.get('collaboration_enabled')
    assert isinstance(enabled, bool), 'collaboration_enabled must be a boolean'
    if enabled is False:
        assert config.get('claim_mode') == 'disabled', 'disabled collaboration requires claim_mode: disabled'
        assert config.get('hosting_profile') is None, 'disabled collaboration must not ship a hosting profile'
        return
    assert config.get('claim_mode') in ENABLED_MODES, 'enabled collaboration requires a real claim mode'
    profile = config.get('hosting_profile')
    assert isinstance(profile, dict), 'enabled collaboration requires a hosting_profile object'
    for key in ('provider', 'default_branch', 'maintainer_approval_ref'):
        value = profile.get(key)
        assert isinstance(value, str) and value.strip(), f'hosting_profile.{key} must be a non-empty string'
    assert profile.get('state_write_path') == config['claim_mode'], \
        'hosting_profile.state_write_path must equal claim_mode'
    if config['claim_mode'] == 'main_branch_fast_forward_cas':
        assert profile.get('cas_verified') is True, 'CAS mode must be verified by a real provider test'
    else:
        assert profile.get('cas_verified') is False, 'serialized mode must not claim CAS was verified (fail-closed)'


# 1) The live configuration must pass the gate.
check_hosting_gate(cfg, schema)
assert cfg['state_ref'] == 'refs/heads/main' and cfg['task_state_path'] == 'docs/tasks/tasks.yaml'

# 2) The schema itself must still reject "enable without activating a claim mode".
bad = copy.deepcopy(cfg)
bad['collaboration_enabled'] = True
bad['claim_mode'] = 'disabled'
assert list(Draft202012Validator(schema).iter_errors(bad)), \
    'cannot enable without an active claim mode and a hosting profile'
bad = copy.deepcopy(cfg)
bad['collaboration_enabled'] = True
bad['hosting_profile'] = None
assert list(Draft202012Validator(schema).iter_errors(bad)), \
    'cannot enable without a hosting profile object'

# 3) The mode-aware guard must still bite. Both cases are evaluated by the
#    same checker used for the live config above, so we build a valid enabled
#    baseline once and then mutate a single field per negative case.
_neg_base = copy.deepcopy(cfg)
_neg_base['collaboration_enabled'] = True
_neg_base['claim_mode'] = 'serialized_main_update_pr'
_neg_base['hosting_profile'] = {
    'provider': 'github',
    'default_branch': 'main',
    'maintainer_approval_ref': 'negative-case baseline',
    'state_write_path': 'serialized_main_update_pr',
    'cas_verified': False,
}
check_hosting_gate(_neg_base, schema)  # sanity: the synthetic enabled baseline is valid

neg_wrong_state_write_path = copy.deepcopy(_neg_base)
neg_wrong_state_write_path['hosting_profile']['state_write_path'] = 'main_branch_fast_forward_cas'

neg_cas_unverified = copy.deepcopy(_neg_base)
neg_cas_unverified['claim_mode'] = 'main_branch_fast_forward_cas'
neg_cas_unverified['hosting_profile']['state_write_path'] = 'main_branch_fast_forward_cas'
neg_cas_unverified['hosting_profile']['cas_verified'] = False

neg_missing_approval_ref = copy.deepcopy(_neg_base)
neg_missing_approval_ref['hosting_profile']['maintainer_approval_ref'] = '   '

negatives = [
    ('state_write_path != claim_mode', neg_wrong_state_write_path),
    ('main_branch_fast_forward_cas with cas_verified: false', neg_cas_unverified),
    ('blank maintainer_approval_ref', neg_missing_approval_ref),
]
for label, case in negatives:
    try:
        check_hosting_gate(case, schema)
    except AssertionError as exc:
        print(f'NEGATIVE-OK rejected: {label} -> {exc}')
    else:
        raise AssertionError(f'mode-aware hosting guard did not reject: {label}')

print('PASS mode-aware hosting profile gate: enabled=' + str(cfg['collaboration_enabled'])
      + ' mode=' + str(cfg['claim_mode'])
      + '; disabled state still requires claim_mode=disabled and hosting_profile=null')
