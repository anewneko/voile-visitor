# ヴワルビジター（Voile Visitor）

> 瀏覽器之於 HTML ＝ Voile Visitor 之於 Markdown

用 Rust 撰寫的 Markdown 瀏覽器／編輯器。像瀏覽網頁一樣在多份 MD 之間點連結、開分頁、上一頁／下一頁，並直接在排版後的畫面上編輯。另提供 MCP server，讓 AI 能檢索與整理你的文件庫。

> **狀態：MVP 打磨中。**瀏覽、編輯、草稿、延續上次瀏覽、外部修改偵測已可使用；標示「規劃中」的項目尚未開始。

## 功能

### 瀏覽

- 打開硬碟上任何 `.md`，預設顯示排版後的頁面
- 標準 Markdown 連結 `[說明](./other.md)` 點擊即開啟，支援 `#標題` 錨點
- 分頁、上一頁／下一頁；書籤、閱讀紀錄（規劃中）
- 連結目標不存在時顯示「找不到」頁

### 編輯

- 所見即所得：直接在排版後的畫面上編輯
- 只改動你編輯的文字，其餘內容的格式（清單符號、空行、換行字元）原樣保留
- 手動存檔，未存的編輯自動保存為草稿，不怕當機
- 檔案被其他程式（例如 AI）修改時即時反映；與未存的編輯衝突時，由你決定保留哪一版

### 延續上次瀏覽

- 每次開啟都回到上次的狀態：分頁、瀏覽歷史、捲動位置、未存的編輯

### 書庫（規劃中）

- 指定資料夾作為書庫，不搬動、不改寫原檔
- 中文全文檢索、標籤、歸檔
- 反向連結（哪些文件連到這裡）、斷鏈偵測、改名時自動更新連結

### MCP

- 讓 AI 檢索、讀取書庫：`seek`（全文檢索）、`read_book`（讀全文）、`catalog`（依書庫、資料夾、標籤列出文件）、`list_tags`（標籤與文件數）
- 讓 AI 為文件貼標籤：`tag_book`（加上標籤）、`untag_book`（移除標籤）。標籤寫在文件的 frontmatter（`tags`），只改那幾行，沒有 frontmatter 時在開頭新增；frontmatter 不是有效的 YAML 時不修改並說明原因。檔案在 GUI 中開著時，沒有未存的編輯就自動重新載入，有的話由你決定保留哪一版
- 移動、改名、歸檔規劃中
- 文件內容的修改由 AI 直接編輯檔案，Voile Visitor 即時反映
- 可以和 GUI 同時使用；GUI 沒開時，每次呼叫會先更新索引再回答

在 Claude Code 中使用（安裝後執行一次；`--scope user` 讓所有專案都能用）：

```
claude mcp add --scope user voile-visitor -- "%LOCALAPPDATA%\Programs\voile-visitor\vwv-mcp.exe"
```

PowerShell 中把 `%LOCALAPPDATA%` 換成 `$env:LOCALAPPDATA`。書庫要先在 GUI 的書庫分頁新增；MCP 讀的是同一份書庫清單（`%APPDATA%\voile-visitor\libraries.json`）。

## 安裝（Windows）

目前沒有預先建置的安裝程式，請照下一節「建置」自己產生 `voile-visitor-<版本>-setup.exe`，執行後：

- 裝在 `%LOCALAPPDATA%\Programs\voile-visitor`，不需要系統管理員權限
- 建立開始功能表捷徑；可選建立桌面捷徑
- 可選把 ヴワルビジター 加進 `.md` 檔案的「開啟方式」清單，不會改變預設的開啟程式。要設成預設：在 `.md` 檔上按右鍵 →「開啟檔案」→「選擇其他應用程式」→ 選 ヴワルビジター，並選「一律」
- 已經開著視窗時，在檔案總管雙擊 `.md` 會在原視窗開新分頁（已開的檔案就切過去），不會出現第二個視窗

解除安裝：Windows「設定」→「應用程式」→ ヴワルビジター。未存的草稿與上次的瀏覽狀態放在 `%APPDATA%\voile-visitor\`，解除安裝時**會保留**；確定不再需要時再手動刪除。

## 建置

需要 Rust 1.89 以上（edition 2024）。主要在 Windows 上開發與測試。

```
cargo build --release
```

| 執行檔 | 說明 |
|--------|------|
| `vwv` | GUI 主程式 |
| `vwv-mcp` | MCP server（stdio） |

把圖示與版本資訊嵌入 `vwv.exe` 需要 Windows SDK 的 `rc.exe`；沒有時仍可建置，只是沒有圖示。

產生安裝程式需要 [Inno Setup 6](https://jrsoftware.org/isinfo.php)（`winget install --id JRSoftware.InnoSetup -e --scope user`）：

```
cargo xtask dist
```

會先建置 release 版，再輸出 `target/dist/voile-visitor-<版本>-setup.exe`。安裝程式的腳本在 `packaging/`。

## 專案結構

```
crates/
├─ voile-core/   核心邏輯：文件模型、連結、草稿、書庫、檢索
├─ voile-app/    GUI（iced）
└─ voile-mcp/    MCP server
packaging/       Windows 安裝程式（Inno Setup 腳本、繁體中文翻譯檔）
xtask/           開發用工具（風格檢查、產生安裝程式）
```

所有規則都在 `voile-core`，GUI 與 MCP 只是不同的入口。

## 開發

```
cargo test
cargo clippy --all-targets
cargo fmt --check
cargo xtask style
```

程式風格與架構規則見 [CLAUDE.md](CLAUDE.md)。

## 授權

[MIT](LICENSE)

## 名稱由來

「ヴワル」取自東方 Project 中紅魔館的「ヴワル魔法図書館」，意為「造訪圖書館的訪客」：每份 Markdown 是書庫中的一本藏書，這個工具是進出書庫、閱讀與整理的入口。

本專案為個人作品，僅以名稱向東方 Project 致敬，與原作及其權利人無關，也未使用任何官方素材。
