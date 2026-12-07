# 证据编码转换记录（round-20261207T135759Z）

安装器在中文 Windows 下写出的日志不是 UTF-8，无法通过仓库 `tests/test_doc_encoding.py` 的严格解码断言。转码只换编码、不改文本语义。

| 文件 | 原始编码 | 原始字节数 | 处理 |
|---|---|---|---|
| `logs/install.log` | UTF-16LE（带 BOM） | 17984 | 按 BOM 严格转 UTF-8，**无损**，内容可读（起于 `=== Logging started: 2026/12/7 22:02:32 ===`） |
| `logs/uninstall.log` | GBK (CP936) | 71 | 严格解 GBK 转 UTF-8，**无损** |
| `logs/install-exit.txt` | UTF-16**BE**（无 BOM） | 66 | **转码事故：原文不可恢复**，已改写成说明文件，见文件内说明 |

## 事故说明（如实记录）

首次转码使用了裸 `utf-16` 猜测，Python 对该无 BOM 文件按小端解码，得到乱码；随后的"还原"又做了一次错误换序，产生替换字符（U+FFFD），原字节序列不可逆。
仅这 1 个 66 字节的退出码文本受影响；该事实的权威证据改为 `install.log`（完整 msiexec 日志）、`install-verify.txt`（安装产物与 sha256）、以及 verifier 报告中的身份对账表。结论不变。

## 正确的转码规则（供后续轮次复用）

1. `b.startswith(b'\xff\xfe')` → `utf-16-le`（去 BOM）；
2. `b.startswith(b'\xfe\xff')` → `utf-16-be`（去 BOM）；
3. 否则先严格试 `utf-8`，再试 `gbk`；
4. **禁止**对无 BOM 的文件使用裸 `utf-16`（解释器默认序会误判）。
