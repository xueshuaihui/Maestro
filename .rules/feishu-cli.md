# 飞书 CLI 应用规则

> 所有线上文档均通过 `lark-cli` 维护；本文件是线上知识库操作的唯一执行口径。

## 1. 工具与身份

- 可执行文件：`/Users/xuesh/.npm-global/bin/lark-cli`（当前版本 1.0.102；调用前可按需追加到 `PATH`）。
- 授权身份：`user`（薛帅辉，`ou_985d4f8d09a4bee635f9e727b83a62b0`），应用 `cli_abb8d5c09d38dbd4`（飞书）。
- 操作前检查：`lark-cli whoami`（token 应为 `ready`）、`lark-cli doctor`。出现授权失效时先重新登录，不要改用 WebFetch 或手工绕行。
- 本机若启用代理，`lark-cli` 会打印 `HTTPS_PROXY` 警告；属正常提示，不影响读写。

## 2. 知识库与目标节点

| 项 | 值 |
|---|---|
| 根节点 URL | `https://my.feishu.cn/wiki/H7CPwyUTLiVER2k7fgQcZwTinfe` |
| 空间 | `技术开发`，`space_id = 7683189336593927346`（team / private） |
| 根 `node_token` | `H7CPwyUTLiVER2k7fgQcZwTinfe` |
| 根 `obj_token` | `PZbsdWcxBoAYQJxqUxRc2TgUnXg`（根节点标题：Maestro — AI Software Organization，正文含 `<sub-page-list>`） |

6 篇文档以**根节点的直属子页面**形式挂载，不建中间层目录：

| 原本地文件 | 线上标题 | `node_token` | `obj_token`（docx） |
|---|---|---|---|
| `README.md` | Maestro 工程文档（AI Software Organization 新基线） | `Q636wjpD0i4DtOkGxPPctjYonYX` | `CkRWdCy3CoXqjSxEq1Xc4z8Pncd` |
| `00_现状盘点.md` | 00 现状盘点（I0 审计 · 新基线首版） | `XhqlwAl44iC0u0kR9Urcz6s9nEf` | `OKENdwrRHopVlkxgX3ocWEJLnNe` |
| `01_产品总纲.md` | Maestro — AI Software Organization 产品设计总纲 | `OsCnwnOE5ivlGtkmEdocpZWqnVe` | `R8PDdGdwzoz8YVx7PcYcRPSbnTT` |
| `02_迭代规划与映射.md` | Maestro AI Software Organization：两阶段产品迭代规划 | `MteCw5oPAiPxE7kkwiXcTEWrn2d` | `MiC9dQW41oChI5xW9gwcZjmknWf` |
| `03_领域模型与架构.md` | 03 领域模型与架构（现状实测口径） | `LG47w0Dkfi3uAJkDooScVp8znme` | `NdUVd01SdoY7OBxwqF4cnnFBnVg` |
| `04_历史压缩总结.md` | 04 历史压缩总结（冻结档案 · 删除记录 · 取回凭据） | `D2alwPPDqiBG7akhwvoc00EenRb` | `DXiNdox6Co1EtHxJNi4c3Yi7nNc` |

子页面 URL 形如 `https://my.feishu.cn/wiki/<node_token>`。

## 3. 标准操作

```bash
export PATH="/Users/xuesh/.npm-global/bin:$PATH"
SPACE="7683189336593927346"
ROOT_NODE="H7CPwyUTLiVER2k7fgQcZwTinfe"

# 列出根节点下全部子页面
lark-cli wiki +node-list --space-id "$SPACE" --parent-node-token "$ROOT_NODE"

# 读取整篇文档（markdown 或 xml；outline 只看标题）
lark-cli docs +fetch --doc <obj_token> --doc-format markdown
lark-cli docs +fetch --doc <obj_token> --scope outline

# 新建子页面（先建节点拿 obj_token，再写正文）
lark-cli wiki +node-create --space-id "$SPACE" --parent-node-token "$ROOT_NODE" --title "<标题>"

# 整篇覆写（仅当确有替换意图时使用；局部修改优先 str_replace / block_*）
lark-cli docs +update --doc <obj_token> --command overwrite \
  --doc-format markdown --content "@./_online_content.md"

# 局部替换 / 追加
lark-cli docs +update --doc <obj_token> --command str_replace \
  --pattern "<旧文案>" --content "<新文案>"
lark-cli docs +update --doc <obj_token> --command append \
  --doc-format markdown --content "@./_append.md"
```

## 4. Markdown 写入规范

1. **使用 `--doc-format markdown`**，多行内容一律用 `--content @./相对路径.md`（或 stdin `-`）；`@file` **只接受当前工作目录下的相对路径**，绝对路径会报 `unsafe file path`。传参文件用完即删，不留在仓库里。
2. **转义**：字面量中的 `\`、`` ` ``、`*`、`_`、`[`、`]`、`$`、`~`、`<` 需以 `\` 前缀转义；`#`、`+`、`-`、`>` 仅在行首转义；表格单元格内 `|` 需转义。行内代码与代码块内全部按字面量，不转义。
3. **导出内容不要再反转义**：`docs +fetch --doc-format markdown` 返回的 `\|`、`\~` 等反斜杠是有意义的，写回时必须保留。
4. **XML 标签会被解析生效**：即便在 markdown 模式下，`<sub-page-list>` 等标签也不是纯文本；表示尖括号字面量须写 `\<`。
5. **写入后必须回读**：用 `docs +fetch --doc <obj_token> --doc-format markdown` 对比首尾与关键章节，确认未截断、未丢表格；`docs +update` 返回 `ok: true` 只表示请求成功。
6. 大文档（如 `01 产品总纲`、`02 迭代规划`）可直接整篇覆写；若遇接口限制，再按 `--scope section` / `block_*` 分片更新。

## 5. 边界与风险

- `wiki +node-delete`、`wiki +move`、`wiki +delete-space` 等属 high-risk-write，需用户明确确认后加 `--yes`；本规则不授权自动删除或移动线上节点。
- 文档间引用写「文档名 + 章节」（如 `00_现状盘点.md §2`），跨文档链接使用 `https://my.feishu.cn/wiki/<node_token>`；不写本地相对路径链接。
- 线上文档不承载源码、原型工程或凭据；原型与规则留本地 Git，见 `prototype.md` 与 `README.md`。
- 节点 token 一旦变化，先更新本文件映射表，再运行 `python3 scripts/rules_lifecycle.py --sync` 重算规则集哈希。
