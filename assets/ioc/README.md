# IOC 清单目录

EDR 启动时由 `IocLoader` 从本目录加载威胁情报清单。全部为纯文本、一行一条、以 `#` 开头的行是注释，可随时增删（重启生效）。

| 文件 | 内容 | 匹配时机 |
|---|---|---|
| `domains.txt` | 域名（含子域名匹配） | `dns.query` 的查询名 |
| `ips.txt` | IP 地址（精确） | `network.connect` 的目的 IP |
| `paths_regex.txt` | .NET 正则（忽略大小写） | 文件路径 / 镜像路径 / 命令行 |
| `hashes.txt` | SHA256（小写 hex） | `file.write` 落地文件、`image.load` 加载 DLL |

## 哈希说明

- 哈希在**用户态**计算（`System.IO` + `SHA256`），不依赖内核 ETW（内核 provider 不产出哈希）。
- 只对 ≤ 20MB 且不在 `C:\Windows\`、`C:\Program Files\` 等系统目录下的文件计算，避免 I/O 开销。
- 结果按 `(路径, 大小, 修改时间)` 缓存，同一文件不重复计算。

## 来源建议

- 域名/IP：abuse.ch (URLhaus / FeodoTracker)、MISP、厂商 C2 情报。
- 哈希：VirusTotal 样本库、MalwareBazaar。
- 路径正则：按自身环境自建（如 `\Users\Public\*.ps1`）。
