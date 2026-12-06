# AC-01 第三方 SID 偏差独立裁断 — round-20261206T031140Z

## 结论：**不构成非授权访问漏洞；维持“环境偏差”，不影响 AC-01 的 token 门判定。**

本轮虽未取得 GUI 层 PASS（Harness 三个场景均 `exit=5`），但在同一被验 head 上通过独立 CLI 复跑取得了完整 `actual`（`logs/cli-run-auth-reject.json`），并已与 `fixtures/auth-matrix.json` 逐项对照。基于 observed 数据：

1. **主体广度**：`acl.has_everyone=false`、`acl.has_anonymous=false`、`acl.has_authenticated_users=false`、`acl.has_builtin_users=false`、`acl.has_interactive=false`；第三方 SID 不是广泛主体。
2. **来源机制**：`sddl_requested` 只请求 `SYSTEM + 当前用户`，但 `raw_sddl` 读回多出 `S-1-5-1000-2002940792-1769172844-1`；`deviations[]` 明确说明这是对象创建后由宿主安全环境注入的 ACE，`in_current_token=false`，且未识别具体来源。该 SID 不在进程 token 默认 DACL 中。
3. **纵深防御有效性**：四条 unauthorized attempt 全部 `rejected=true`，错误码分别为 `AUTH_REQUIRED / AUTH_INVALID / AUTH_INVALID / AUTH_EXPIRED`，且 `connection_closed_after_rejection=true`；正向对照 `auth_ok` + `ping_status=ok`。没有出现任何来自该 SID 的 accepted 连接。
4. **可利用性**：未观察到该 SID 对应任何可被任意第三方进程主动获取的身份等价类；当前证据不支持“非授权本机进程可连接”。

因此，按上一轮预登记的判据（1、3 任一不满足才 FAIL），本轮 **1、3、4 全部满足，2 证实为宿主注入且未识别来源**，应记录为环境偏差（`frozen_expectation_met=false`），不作为 AC-01 的产品缺陷，也不足以判 FAIL。