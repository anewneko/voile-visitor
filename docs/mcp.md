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
| `edit_book` | 把文件裡的一段文字換成另一段 |
| `insert_section` | 在指定章節的結尾加入內容 |
| `create_book` | 建立新文件，已經有檔案時拒絕 |
| `tag_book`、`untag_book` | 新增、移除標籤 |
| `move_book` | 移動或改名文件，並更新連到它的連結 |
| `archive_book`、`unarchive_book` | 歸檔、取消歸檔 |

## AI 怎麼修改文件

AI 只能改指定的一段文字、在某一節的結尾加入內容，或建立新文件，不能整份覆寫，也不能刪除文件。沒改到的部分完全不變。

- **AI 的修改會直接寫入檔案，不能用 Ctrl+Z 復原，也不會保留舊版**。需要退路時，請自己用 git 或備份。
- AI 讀取之後，你又改過並儲存的檔案，AI 要重新讀取才能修改，不會蓋掉你的內容。
- 你在 Voile Visitor 裡有未存的變更時，AI 照樣可以修改檔案，畫面會[問你要留下哪一邊](editing.md#檔案被其他程式修改時)。
- 只能改 UTF-8 編碼的檔案。
- AI 不能加入、移除或改變[防窺](editing.md#防窺)的內容，建立新文件時才能寫入防窺。

## 決定 AI 能用哪些書庫

按 Ctrl+Shift+L 開啟書庫彈窗，每個書庫都可以選一種「AI 權限」。改了立即生效，不必重新啟動 MCP，也不影響你自己在 Voile Visitor 裡的操作。

| 權限 | 搜尋、列出、讀取 | 修改、新增、標籤、移動、歸檔 |
|------|------------------|------------------|
| 隱藏 | 不行，AI 也不會知道有這個書庫 | 不行 |
| 唯讀 | 可以 | 不行 |
| 可編輯（預設） | 可以 | 可以 |

檔案樹的書庫名稱旁和書庫彈窗裡，AI 能用的書庫會有機器人圖示，滑鼠停在上面會顯示 AI 能做什麼：

- **可編輯**：填了強調色底的圖示。
- **唯讀**：同一個圖示，沒有底色。
- **隱藏**：沒有圖示。

圖示表示的是這裡設定的權限。Voile Visitor 不知道現在有沒有 AI 正在連線，也不知道 MCP server 是否用 `--read-only` 啟動；用了這個參數時，有底色圖示的書庫實際上也只能讀取。

> **注意**：權限只管得到 MCP。AI 如果能直接開啟你電腦上的檔案（例如在主機上執行的 Claude Code），仍然讀得到、也改得了書庫裡的檔案，設成隱藏或唯讀都擋不住。想連直接開檔也擋下，可以[把 AI 放進沙盒](#搭配沙盒使用)。

有書庫設成隱藏或唯讀時，0.1.1 以前的 Voile Visitor 和 MCP server 會無法讀取書庫清單，這樣才不會忽略限制。全部改回可編輯就能再用舊版。

## 啟動參數

登錄時可以在 `vwv-mcp.exe` 後面加上參數：

| 參數 | 作用 |
|------|------|
| `--read-only` | 這個 MCP server 一律唯讀，可編輯的書庫也不能修改；隱藏的書庫仍然隱藏 |
| `--config-dir <資料夾>` | 使用另一個設定資料夾裡的書庫清單，要寫已存在資料夾的絕對路徑。和環境變數 `VOILE_CONFIG_DIR` 作用相同，兩個都有時以參數為準 |

每個設定資料夾有自己的書庫清單和權限，互不影響。要準備另一份清單，先把環境變數 `VOILE_CONFIG_DIR` 設成那個資料夾，再開啟 Voile Visitor 新增書庫。

例如另外登錄一個唯讀的 MCP server（PowerShell）：

```powershell
claude mcp add --scope user voile-readonly -- "$env:LOCALAPPDATA\Programs\voile-visitor\vwv-mcp.exe" --read-only
```

參數寫錯時 MCP server 不會啟動，並說明原因。

## 搭配沙盒使用

讓 AI 在沙盒裡工作、機密文件留在沙盒外面，AI 就不能直接開啟這些文件，只能透過 MCP 讀和改你允許的書庫，看不到防窺的內容。用哪一種沙盒和 AI 工具由你決定。

[沙盒的概念與限制 →](sandbox.md)

## 使用前要知道的事

- MCP 只處理書庫裡的文件，Voile Visitor 沒開著也能用。
- 標籤、移動和歸檔工具也會直接寫入檔案。
- 已歸檔的文件預設不列出，AI 可以指定要包含。
- [防窺](editing.md#防窺)的內容會換成 `>!（已遮蔽）!<`，也搜尋不到。標題不能使用防窺，標題的文字 AI 一律讀得到，機密內容不要放在標題。透過 MCP 修改時，防窺的原文不會改變；但 AI 如果能直接開啟檔案，就看得到原文，也可能覆寫掉。MCP 會請 AI 只用這些工具修改，但無法阻止它直接開檔。
