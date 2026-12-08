# G-E2E · TASK-I1.1-015 · 安装 / 启动 / 退出 / 卸载链路

**Verdict: PASS**

被测 head：`ec829f2d3ac26fc02aa3afc0ce1409d5c595fea9`（客户端 `Build & Runtime` 面板自报值与 worktree HEAD 一致）
平台：Windows 10.0.26200 x86_64 · 安装形态 per-user MSI

## 1. 构建产物与安装包身份

| 项 | 值 |
| --- | --- |
| installer | `src-tauri/desktop/target/release/bundle/msi/Maestro Desktop Client_0.1.0_x64_en-US.msi` |
| installer sha256 | `39a9144cb072805379f8fcd28bab0967a0240a0ab70cd4c83100e6bc499bc6a7` |
| installer 大小 / mtime | 6 328 320 B / `2026-12-08T14:02Z` |
| 安装后 exe sha256 | `9fb4cd007219970475b9a5582ce3bb0701227d03810b754b6a5a4b7d99999e26` |
| 安装后 exe 大小 | 21 775 929 B |
| 内嵌 commit（UI 面板） | `ec829f2d3ac26fc02aa3afc0ce1409d5c595fea9` |
| Build ID（UI 面板） | `6b180dc0-ec829f2` |

`installer sha256 ≠ 安装后 exe sha256` 属预期：`tauri build` 会对二进制做 bundle type patching 后再打入 MSI，
两值必须分列记录，identity 以 UI 面板的 commit 为准（与 002/014 的口径一致）。

## 2. 安装 leg

命令：`msiexec /i "<msi>" /qn ALLUSERS=2 MSIINSTALLPERUSER=1 /l*v install-e2e.log`
日志：`install-e2e.log`（Windows Installer 原始输出为 UTF-16LE，入库前已按字节无损归一化为 UTF-8，
以满足 `tests/test_doc_encoding.py` 的严格解码守卫；文本内容未改写）· 退出码：`install-e2e.exit` = `0`

- `MSI (s) (54:F0) [22:26:22:381]: Product: Maestro Desktop Client -- Installation completed successfully.`
- `MainEngineThread is returning 0`（service 与 client 两侧均为 0）
- 墙钟耗时 ≈ 2 s，装到 `%LOCALAPPDATA%\Programs\Maestro Desktop Client\`
  （`maestro-desktop.exe`、`WebView2Loader.dll`、`Uninstall Maestro Desktop Client.lnk`）

per-machine 安装必须带 `ALLUSERS=2 MSIINSTALLPERUSER=1`，否则返回 1603 / Error 1925；本次按此参数执行。

## 3. 启动 leg（shell 启动 + renderer 断言）

证据：`../verifier/round-20261208T140420Z/process/ac01-01-proc.json`、`run-metadata.json`

| 断言 | 实测 |
| --- | --- |
| 由 shell 启动 | app `12124` 的父进程 `15088` 为 `cmd.exe`，其命令行为 `...launch.cmd` |
| WebView2 renderer 存在 | `13524 msedgewebview2.exe --type=renderer`（父 `4116`，browser 进程父为 `12124`） |
| 同组 GPU / utility 进程 | `3112`（gpu-process）、`17136`/`12976`（utility） |
| 页面真实渲染 | UIA 文本项 `118`（首帧稳定后），含 14 项一级导航与 Daemon Health 全部字段 |
| daemon 为 app 子进程 | `25636 maestro-desktop.exe --daemon ... --parent-pid 12124` |

即「`--type=renderer` 存在」与「UIA 文本项远大于 6」两条前置断言均成立，符合 D-10 对真实客户端的要求。

## 4. 退出 leg（无孤儿 daemon）

证据：`run-metadata.json#final_state`

- 关闭 app `12124` 后：`maestro-desktop.exe` 进程数归零，renderer / browser / gpu 进程随之消失。
- `orphan_daemon_children_of_12124 = 0`；daemon 在 `system.shutdown` 后 `daemon.json` 置 `stopped=true`。
- 强杀 daemon（场景 02）后 app 仍存活并正确翻转 `DISCONNECTED`，说明退出链路不依赖 daemon 存活。

## 5. 卸载 leg

命令：`msiexec /x {038E7EFE-2FA7-4B81-BD93-7C04CAC94CF9} /qn ALLUSERS=2 MSIINSTALLPERUSER=1 /l*v uninstall.log`
日志：`uninstall.log`（同上，UTF-16LE → UTF-8 归一化）· 退出码：`uninstall.exit` = `0`

| 检查点 | 卸载前 | 卸载后 |
| --- | --- | --- |
| 安装目录 | 存在（3 个文件，21.9 MB） | **不存在**（`ls` 报 No such file or directory） |
| 卸载注册表项 `HKLM\...\Uninstall\{038E7EFE-…}` | 存在，DisplayName `Maestro Desktop Client` 0.1.0 | 已移除 |
| 程序组 / 桌面快捷方式 | 仅安装目录内的 `Uninstall Maestro Desktop Client.lnk` | 随目录一并删除 |
| `%LOCALAPPDATA%\local.maestro.desktop` | `EBWebView/` + `runtime/` | **保留**（见观察项） |
| `MainEngineThread is returning 0` | — | 两侧均为 0，无 `Installation failed` |

重装可重复性：卸载后再次执行同一 MSI，退出码 `0`，安装后 exe sha256 仍为 `9fb4cd00…`，
说明该 artifact 的安装结果是确定性的。

## 6. 观察项（非 Gate 失败）

1. **`Error 2911: Could not remove the folder C:\Config.Msi\`** 出现在卸载日志中。
   这是 Windows Installer 对临时目录的已知非致命告警：`MainEngineThread is returning 0`、
   安装目录与注册表项均已清理干净，不构成残留。记录在此以便后续 packaging 复盘。
2. **用户数据目录在卸载后保留**（`%LOCALAPPDATA%\local.maestro.desktop\EBWebView`、`runtime`）。
   MSI 不清理用户数据是预期语义；但 `runtime/daemon.json` 内含 daemon token，
   属 003（鉴权与生命周期）应处理的敏感落盘面，本任务已在 R-1 登记，卸载不清理不是 015 的 Gate 项。
   本次卸载时 `runtime/` 为空（事前已把残留 publication 归档到
   `../verifier/round-20261208T141800Z/process/stale-runtime-before-cleanup.json`，token 已脱敏）。
3. 本机另有一个早期 spike 的 `Maestro.lnk`（指向 `%LOCALAPPDATA%\Maestro\Maestro.exe`），
   与本产品无关，未计入残留判定。

## 7. 结论

安装 → shell 启动（renderer 断言成立）→ 退出（无孤儿 daemon）→ 卸载（无关键残留）四段均通过，
且安装结果可重复。**G-E2E PASS**。
