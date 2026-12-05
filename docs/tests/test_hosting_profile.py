from pathlib import Path
import yaml, json
from jsonschema import Draft202012Validator
ROOT=Path(__file__).resolve().parents[1]
cfg=yaml.safe_load((ROOT/'.maestro/collaboration.yaml').read_text(encoding='utf-8'))
schema=json.loads((ROOT/'.maestro/schemas/collaboration.schema.json').read_text(encoding='utf-8'))
Draft202012Validator.check_schema(schema)
Draft202012Validator(schema).validate(cfg)
assert cfg['collaboration_enabled'] is False and cfg['claim_mode']=='disabled'
assert cfg['state_ref']=='refs/heads/main' and cfg['task_state_path']=='tasks/tasks.yaml'
profile=cfg.get('hosting_profile')
if profile is not None:
    assert profile.get('provider') and profile.get('default_branch') and profile.get('cas_verified') is True
bad=dict(cfg); bad['collaboration_enabled']=True
assert list(Draft202012Validator(schema).iter_errors(bad)), 'cannot enable without active claim mode and verified hosting profile'
print('PASS hosting profile and collaboration schema gate: main-only state; auto-claim disabled until real provider verification')
