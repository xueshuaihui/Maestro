# TC-043 通知通道证据

## 实测命令

```bash
WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--no-sandbox --single-process --disable-gpu" \
  ./src-tauri/target/debug/maestro-spike-desktop.exe --self-check --active-tasks 0 \
  --out evidence/selfcheck-run.json
```

## 观察结果

| 调用 | 返回值 | 来源 |
|---|---|---|
| `permission_state()`（发送前） | `Ok(Granted)` | `evidence/selfcheck-run.json#TC-043-N1` |
| `request_permission()` | `Ok(Granted)` | 同上 |
| `permission_state()`（请求后） | `Ok(Granted)` | 同上 |
| `builder().title().body().show()` | `Ok(())`，`send_err=None` | 同上 |
| `on_action(handler)` 注册 | 返回 `Ok`，注册成功 | 同上 |

## 这些结果证明了什么、没证明什么

**已证明**：`tauri-plugin-notification` 在 Windows 11 + WebView2 158 上可初始化，权限查询与请求都可调用且返回 `Granted`，`show()` 把通知交给系统没有报错。也就是说应用侧链路是通的。

**没证明**（因此记为 `NOT_TESTED`，不写成 PASS）：

- **通知是否真的显示在屏幕上**：`show()` 返回 `Ok` 只代表把通知交给了 Windows 通知平台；本次运行没有对屏幕做视觉确认（出于隐私考虑未截取桌面），因此“用户能看到这条 Toast”这一点未验证。
- **点击/动作回调是否触发**：`on_action` 注册成功，但自动化运行无法产生真实鼠标点击，回调是否真的被调用未验证。
- **权限被拒绝时的降级路径**：桌面端 `permission_state()` 恒为 `Granted`，在不修改系统通知设置的前提下无法构造拒绝态，因此未实测。

## 对 I1.1 的提示

1. 通知依赖 Windows 应用标识（AUMID）才能在通知中心正确归组；Spike 使用未打包的 debug 二进制，未验证打包后的 AUMID 行为。
2. 若产品要求在“权限被拒绝”时降级，必须在真实拒绝态下复测，不能沿用本 Spike 的 `Granted` 结果。
3. 通知点击回调在 Windows 桌面端是否可用，需要一次人工点击验证后才能下结论。
