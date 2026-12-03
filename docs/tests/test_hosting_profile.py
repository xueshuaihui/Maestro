from pathlib import Path
import yaml
ROOT=Path(__file__).resolve().parents[1]
cfg=yaml.safe_load((ROOT/'.maestro/collaboration.yaml').read_text(encoding='utf-8'))
profile=cfg.get('hosting_profile')
if profile is None:
    assert cfg['collaboration_enabled'] is False and cfg['claim_mode']=='disabled'
else:
    assert profile.get('provider') and profile.get('default_branch') and profile.get('cas_verified') is True
print('PASS hosting profile gate: no provider profile means automatic collaboration remains disabled')
