# 安裝與資料

[← 回到 README](../README.md)

安裝步驟見 [README](../README.md#安裝)。安裝時可以選擇把 ヴワルビジター 加進 `.md` 的「開啟方式」清單，不會改變原本的預設程式。

## 設成 `.md` 的預設程式

在 `.md` 檔上按右鍵 →「開啟檔案」→「選擇其他應用程式」→ 選 ヴワルビジター，再選「一律」。之後在檔案總管雙擊 `.md`，會在同一個視窗開新分頁。

## 移除

到 Windows「設定」→「應用程式」移除 ヴワルビジター。草稿、書籤等個人資料會保留，要一併清掉請見下方的[資料存放位置](#資料存放位置)。

## 資料存放位置

程式裝在 `%LOCALAPPDATA%\Programs\voile-visitor\`，個人資料放在 `%APPDATA%\voile-visitor\`：

| 檔案或資料夾 | 內容 |
|--------------|------|
| `drafts\` | 未存的草稿 |
| `session.json` | 上次的分頁、位置、主題、字級和搜尋條件 |
| `preferences.json` | 網路圖片的載入方式與信任的網域 |
| `bookmarks.json`、`visits.json` | 書籤、閱讀紀錄 |
| `libraries.json` | 書庫清單，和 MCP 共用 |
| `libraries\` | 書庫索引（快取，可以刪掉重建） |
| `image-cache\` | 下載過的網路圖片（快取，上限 200 MB，可以在設定裡清除） |

解除安裝時，`%APPDATA%\voile-visitor\` 會保留。確定不再需要時再手動刪除，**裡面的草稿也會一起消失**。

想把個人資料放到別的地方，請設定環境變數 `VOILE_CONFIG_DIR`。MCP server 也要設成同一個資料夾（環境變數，或[啟動參數](mcp.md#啟動參數) `--config-dir`），才會讀到同一份書庫清單。
