# DACL 第三方 SID 独立安全裁断 — TASK-I0.1-002 / AC-01

- Run ID: `verifier-round-20261206T022311Z`
- 裁断人：独立 client_operation_verifier（未参与实现）
- 证据来源：`logs/cli-verify-supplementary.log`（auth-reject 场景 NDJSON，exit=0）
  与 `fixtures/auth-matrix.json` 的 DACL 审计段。**注意：本裁断基于 CLI 补充诊断的真实输出，
  GUI 场景本身 BLOCKED；裁断内容不改变场景 BLOCKED 结论。**

## 观察到的 DACL（自命名管道对象回读）

`raw_sddl = D:P(A;;FA;;;SY)(A;;FA;;;S-1-5-21-4053245183-438292912-633722948-1001)(A;;FA;;;S-1-5-1000-2002940792-1769172844-1)`
（`sddl_requested` 只有前两条；第三条是 CreateNamedPipeW 返回后回读时多出的。）

| SID | 账户 | in_current_token | is_broad_principal | access_mask |
|---|---|---|---|---|
| S-1-5-18 | NT AUTHORITY\SYSTEM | false | false | 0x001f01ff |
| S-1-5-21-4053245183-438292912-633722948-1001 | XUESH\xuesh（当前用户） | true | false | 0x001f01ff |
| S-1-5-1000-2002940792-1769172844-1 | 无法解析（account=null） | false | false | 0x001f01ff |

广泛主体标志全部为 false：has_everyone=false、has_anonymous=false、has_authenticated_users=false、
has_interactive=false、has_builtin_users=false。同一第三方 SID 也出现在提交的 auth-matrix fixture
（实现者同机录制），两处一致。

## 裁断：**不构成 AC-01 的"非授权本机进程可连接"漏洞；保留为环境偏差。**

理由（独立得出，非转述实现方）：

1. **授权门（token gate）未被绕过，且已被实测证明**：四条未授权握手（missing_token / bad_signature /
   foreign_key_token / expired_token）全部 rejected=true，错误码依次为 AUTH_REQUIRED / AUTH_INVALID /
   AUTH_INVALID / AUTH_EXPIRED，且连接全部被关闭；同时阳性对照（有效 token）被正常接受。
   即：持有该 SID 的身份即使能打开管道对象，仍然没有有效 token 就会被拒绝。
2. **它不是广泛主体**：该 SID 不是 Everyone / Anonymous / Authenticated Users / Interactive /
   Builtin Users 中任何一个，`is_broad_principal=false`。它只授予"某一个特定本地身份"，不构成
   "任意非授权本机进程可连接"——而 AC-01 冻结措辞打击的正是后者。
3. **来源未定但行为证据指向宿主环境**：`sddl_requested` 不含该 SID 而回读 `raw_sddl` 含之，说明
   是对象创建后被宿主安全环境（安全软件/沙箱等）注入，而非 ipc-spike 代码写入；该 SID 亦不在
   当前进程 token 的默认 DACL 中（in_current_token=false）。实现方将 `source_identified` 诚实记为
   false、`measurement_status=NOT_MEASURED`，与验证者独立读数一致。
4. **残余风险（不改变结论，但必须跟进）**：该 SID 的账户名无法解析，授予的是 FILE_ALL_ACCESS
   (0x001f01ff)。若宿主环境未来把这一 ACE 放大到更广泛的主体，或该 SID 属于某个高权限本地服务，
   攻击面会变化。因此：(a) `frozen_expectation_met=false` 在本机成立，AC-01 的冻结 DACL 措辞
   在本宿主上未 100% 满足；(b) 建议在后续任务中识别该 SID 的归属（如检索宿主安全软件注入记录），
   并在 AC-01 判据中把"非广泛主体 + token 门仍生效"正式写为可接受条件。

## 结论一句话

宿主注入的 `S-1-5-1000-2002940792-1769172844-1` ACE 不构成非授权访问——无有效 token 仍被拒、
且它不是广泛主体——但必须作为环境偏差保留在 deviations 中，AC-01 的 frozen DACL 措辞在本机
不能声明完全满足。
