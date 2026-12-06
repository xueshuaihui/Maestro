# DACL 第三方 SID 偏差评估 — round-20261206T024409Z

## 结论：**本轮无法裁断（NO DETERMINATION）**

AC-01 因 Harness 拒绝 002 adapter.json（`ADAPTER_DESCRIPTOR_INVALID_HUMAN_CHECK[2]`）而 **未执行**。本次独立验证会话中：

- 未观察到任何 `actual` 数据（无 `unauthorized_attempts`、无 `acl` 对象、无 `dacl_principals`、无 `deviations`）；
- 未观察到任何第三方 SID（如 `S-1-5-1000-…`）出现；
- 未观察到 `has_everyone` / `has_anonymous` / `current_user_present` 标志；
- `auth-matrix` read_text_file 操作属于被拒 adapter，无法经 UI 执行。

因此 verifier **不确认也不否认**上一轮（round-20261206T022311Z）"宿主注入、非广泛主体、token 门仍生效 → 不构成非授权访问，保留为环境偏差" 的 assessment。任何 PASS 判据（`has_everyone=false`、`has_anonymous=false`）均**未被本轮独立证据支持**。

## 下一轮裁断框架（预登记的独立判据，届时须以 observed 数据为准）

若后续轮次取得 actual 数据，verifier 将按以下独立判据裁断第三方 SID 是否构成"非授权本机进程可连接"漏洞：

1. **主体广度**：该 SID 是否出现在 `has_everyone`/`has_anonymous` 等广泛主体标志中——出现即 FAIL（ACL 泄漏）。
2. **来源机制**：该 SID 是被显式写入 DACL 的独立授权（ADD ACE），还是 IPC 握手文件被宿主（父进程/服务）注入的临时 ACE。前者 FAIL；后者需判断注入方是否为场景自身的合法宿主。
3. **纵深防御有效性**：即便 DACL 含该 SID，握手是否仍被 token 门拒绝（`unauthorized_attempts` 中该来源 rejected=true 且错误码非 AUTH_SUCCESS）——若存在任何一条来自该 SID 的 accepted 连接，FAIL。
4. **可利用性**：该 SID 是否对应任意第三方进程可主动获取的身份（如 Everyone 等价类）。若仅为场景专属生成的一次性身份且随场景回收，则不构成非授权访问面。

判定门槛：以上 1、3 任一不满足即构成漏洞（FAIL）；全部满足且 2、4 证实为宿主注入的一次性身份，才可维持"环境偏差"结论。
