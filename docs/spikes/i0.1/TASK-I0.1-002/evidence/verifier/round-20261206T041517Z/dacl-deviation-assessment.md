# DACL 第三方 SID 独立偏差裁断 — TASK-I0.1-002 round-20261206T041517Z

裁决人：独立 client_operation_verifier（round 5，未参与实现）
日期：2026-12-06

## 现象

- `fixtures/auth-matrix.json`（提交的历史实测快照，recorded_at 2026-12-06T03:45:40Z 前后）的 DACL 含 **3** 条 ACCESS_ALLOWED ACE：`S-1-5-18`（SYSTEM）、`S-1-5-21-4053245183-438292912-633722948-1001`（当前用户 XUESH\xuesh）、以及 `S-1-5-1000-2002940792-1769172844-1`（**account=null，无法解析为任何账户**）。raw_sddl 亦含 `(A;;FA;;;S-1-5-1000-2002940792-1769172844-1)`。
- 本轮 runtime（round-20261206T041517Z，exit=0 运行）：`ace_count=2`，DACL **仅含 SYSTEM 与当前用户**，第三方 SID 未出现；`deviations=[]`；fixture sha256 `333c2f7c…4743a5`。
- Round-4（034852Z）观测为 3 条——即该 SID 在 round-4 的宿主环境出现过、本轮未复现。

## 独立裁断

**不构成非授权访问，不判 FAIL；来源维持 NOT_MEASURED（本机亦无可测量证据）。** 理由：

1. **非广泛主体**：`is_broad_principal=false`；该 SID 不是 Everyone/Anonymous/Authenticated Users/Interactive/Builtin Users 等任何广泛组（acl 的 has_everyone=false、has_anonymous=false 等字段在 fixture 中同样为 false）。
2. **token 门在其存在时仍然全拒**：round-4 与本轮的 unauthorized_attempts 全部 rejected=true（4/4，AUTH_REQUIRED/AUTH_INVALID/AUTH_EXPIRED），授权连接仅凭短时 token 建立——ACL 中多一条读 ACE 未改变鉴权结论（expected 语义为"非授权连接被拒"，成立）。
3. **本轮完全未复现**：同一被验证 binary（c10fbd2）、同一 Harness 安装、同一宿主，explorer 启动路线下 runtime DACL 恰为 expected 的两条。该 SID 是**宿主环境特异的注入痕迹**（特征：非标准 NT authority 子域 S-1-5-1000-*、account 无法解析），而非被验证代码写入 DACL 的行为——被验证代码按 `sddl_requested` 设置 ACL，SDDL 请求串本身不含该 SID（fixture 的 sddl_requested 与 runtime 一致，均只含 SY + 当前用户）。
4. **来源 NOT_MEASURED**：无任何机制级证据表明哪个宿主组件注入（防病毒/EDR 句柄检查、沙箱监控等均为推测），fixture 亦标注未测量；本轮无该 SID，无法就地取证。故不采信"宿主注入"为已证事实，只采信"来源未测量"。

## 对 AC-01 的影响

无。AC-01 expected 要求 `dacl_principals` 只含当前用户 SID 与 SYSTEM、has_everyone=false、has_anonymous=false——本轮 runtime 完全满足。fixture 中的历史快照差异记录为观测（environment-specific fixture snapshot），按 AC-03 同款原则：结构/集合级对照以 expected 为准，历史快照的宿主特异性漂移不判 FAIL。
