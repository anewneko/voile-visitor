# 讓 AI 使用書庫（MCP）

[← 回到 README](../README.md)

## 登錄

安裝程式會一起裝好 MCP server。先在 Voile Visitor 裡[新增書庫](library.md)，再到 Claude Code 登錄一次。

PowerShell：

```powershell
claude mcp add --scope user voile-visitor -- "$env:LOCALAPPDATA\Programs\voile-visitor\vwv-mcp.exe"
```

命令提示字元（cmd）：

```bat
claude mcp add --scope user voile-visitor -- "%LOCALAPPDATA%\Programs\voile-visitor\vwv-mcp.exe"
```

## 工具

| 工具 | 用途 |
|------|------|
| `seek` | 全文搜尋，可以限定書庫或標籤 |
| `read_book` | 讀一份文件的全文 |
| `catalog` | 依書庫、資料夾、標籤列出文件 |
| `list_tags` | 列出所有標籤和各自的文件數 |
| `tag_book`、`untag_book` | 新增、移除標籤 |
| `move_book` | 移動或改名文件，並更新連到它的連結 |
| `archive_book`、`unarchive_book` | 歸檔、取消歸檔 |

## 使用前要知道的事

- MCP 只處理書庫裡的文件，Voile Visitor 沒開著也能用。
- 標籤、移動和歸檔工具會直接寫入檔案。MCP 沒有改寫內文的工具，要改內文時由 AI 直接編輯檔案。
- 已歸檔的文件預設不列出，AI 可以指定要包含。
- [防窺](editing.md#防窺)的內容會換成 `>!（已遮蔽）!<`，也搜尋不到。標題不能使用防窺，標題的文字 AI 一律讀得到，機密內容不要放在標題。如果 AI 拿遮蔽後的版本覆寫整份檔案，原本的內容就會不見；MCP 會提醒 AI 不要這樣做，但無法阻止。
