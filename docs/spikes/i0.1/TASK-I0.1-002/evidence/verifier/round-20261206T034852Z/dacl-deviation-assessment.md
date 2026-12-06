# DACL 偏差独立裁断 — 第三方 SID `S-1-5-1000-2002940792-1769172844-1`

- 验证者会话：round-20261206T034852Z（独立，未参与实现）
- 依据载荷：本验证者直接控制运行（与 Harness spawn 语义逐项等效：`\\?\` 规范路径、env_clear、stdin=null、piped stdio）的 auth-reject NDJSON（logs/manual-run-normal.stdout，exit 0，git_sha=c10fbd2）。说明：GUI 通道本轮 exit=5 无载荷（见 VERIFIER-REPORT.md §6），故该裁断基于等效 spawn 的实测载荷；这与前三轮"宿主注入"初判的观察对象一致。

## 实测事实

1. 请求的 SDDL：`D:P(A;;FA;;;SY)(A;;FA;;;S-1-5-21-4053245183-438292912-633722948-1001)`（SYSTEM + 当前用户，断言"requested DACL is exactly SYSTEM + current user"= true，即 ipc-spike 只请求了这两条 ACE）。
2. 实际回读 DACL（CreateNamedPipeW 返回后的对象上）：3 条 ACCESS_ALLOWED ACE：
   - S-1-5-18（NT AUTHORITY\SYSTEM），is_broad_principal=false，in_current_token=false
   - S-1-5-21-4053245183-438292912-633722948-1001（XUESH\xuesh，当前用户），in_current_token=true
   - **S-1-5-1000-2002940792-1769172844-1**，account=null，is_broad_principal=false，in_current_token=false
3. has_everyone=false、has_anonymous=false、has_authenticated_users=false、has_builtin_users=false、has_interactive=false（额外断言通过）。
4. 该额外 SID 不在进程 token 默认 DACL 中（in_current_token=false）；002 的 deviations[] 明确记为 `source_identified=false`、`measurement_status=NOT_MEASURED`、met=false，frozen_expectation_met=false——诚实记录，未掩盖。
5. 鉴权门为 token 层而非 ACL 白名单枚举：4 条未授权握手（含无 token、坏签名、外来密钥、过期）全部 rejected=true 且连接被关闭；正控（有效 token）auth_ok。故即便某进程因该 ACE 能打开管道，仍无法通过 token 校验。

## 独立结论

**本验证者的裁断：不构成非授权访问，保留为环境偏差（非 002 缺陷）。**
理由：该 SID 是宿主安全环境在命名管道对象上额外注入的 ACE（请求 SDDL 仅含 SYSTEM+当前用户，注入发生在 CreateNamedPipeW 之后，且非 Everyone/Anonymous/Authenticated Users/Builtin Users 等广泛主体——is_broad_principal=false，无"所有人可连"语义）；而 AC-01 的安全属性由 token 门强制（全部 4 条未授权路径被拒、连接关闭、正控通过），ACL 泄漏判据（has_everyone/has_anonymous=false）在含该 ACE 的实际 DACL 上仍然成立。因此 AC-01 的安全语义未被削弱；但"dacl_principals 只含 SYSTEM+当前用户"这一冻结期望在观测上未满足（frozen_expectation_met=false），该偏差来源（哪个宿主组件注入）仍未测量，建议在后续轮次用受控环境（干净会话/裸机）定位注入者后再关闭此项。

——独立 Client Operation Verifier，round-20261206T034852Z
