# CI workflows 目录说明

本目录是 TASK-I1.1-001 的 CI 落点，位于**仓库根**（`<repo>/.github/workflows/`），而不是 `<repo>/docs/.github/workflows/`。

原因（D-K6）：GitHub Actions 只读取仓库根的 `.github/workflows/`，而本仓库的 Git 根是 `<repo>/`、项目根是 `<repo>/docs/`。项目根内建同名目录永远不会被执行，AC-02（CI 对 Rust/TS/SQL/YAML/JSON 运行检查）也就无法成立。

现状：本文件在 Claim PR 中先落地，使 `write_scopes` 中声明的 `../.github/workflows/` 在状态写入时就真实存在（`test_task_readiness` 要求声明的范围路径可解析）；`ci.yml` 本体随实现 PR 一并提交。本目录**只**存放 CI 配置——`ci.yml` 与本说明文件 `README.md`（README 用于让 `write_scopes` 中的 `../.github/workflows/` 在 claim 时可解析），不放脚本、不放产物。

若后续仓库按 `README.md` 第 18 行的原始设计拍平（`docs/` 内容作为仓库根），本目录会自动变成 `.github/workflows/`，届时只需把任务卡与 `tasks.yaml` 中的范围声明由 `../.github/workflows/` 改回 `.github/workflows/`，无需改任何 CI 内容。
