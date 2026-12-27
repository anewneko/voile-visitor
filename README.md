![Voile Visitor — 像逛書庫一樣，瀏覽 Markdown。](assets/banner.png)

# ヴワルビジター（Voile Visitor）

Windows 上的 Markdown 瀏覽器與編輯器。像逛網頁一樣讀你的筆記，想改哪裡就直接點下去改。

**讓文件保持簡單，讓知識保持連結。**

與其把所有資訊集中在一份龐大複雜的文件裡，Voile Visitor 鼓勵你將知識拆成多份簡潔、各自專注於單一主題的文件，再用連結建立彼此的關係。閱讀時不必一次理解全部，只要依照當下的需求，沿著連結逐步探索。

簡潔的介面、瀏覽器式的導覽，以及完整的連結維護，都是為了降低閱讀與整理知識時的認知負荷。介面退居幕後，讓文件本身成為閱讀的主角。

> 目前是 0.2.x 開發版，只在 Windows 上開發與測試。

## 功能

### 瀏覽

像瀏覽器一樣讀 Markdown：點連結換頁、開分頁、按上一頁。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/screenshot-browse-dark.png">
  <img alt="程式的主畫面。上方是分頁和網址列，左邊是列出筆記資料夾的檔案樹，右邊是排版好的「陽台種植行事曆」，有標籤、標題、表格，以及連到其他筆記的連結。" src="assets/screenshot-browse-light.png">
</picture>

- 網址列可以輸入路徑，也可以直接搜尋書庫
- 左右對照兩份文件
- 頁內搜尋、書籤、閱讀紀錄、文字縮放
- 深色與淺色主題
- 介面支援繁體中文、英文、日文
- 重開程式時，回到上次的分頁和位置

[瀏覽的詳細說明 →](docs/browsing.md)

### 編輯

在排版後的畫面上直接改，不必切換到原始碼。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/screenshot-edit-dark.png">
  <img alt="左右並排的兩份小番茄筆記。左邊的栽種說明切換到「原始文字」，顯示 Markdown 原文；右邊的日誌是排版後的樣子，有標題、核取清單和表格。" src="assets/screenshot-edit-light.png">
</picture>

- 只動你改的地方，其餘內容和格式原封不動
- 想直接改整份 Markdown 時，可以切換到原始文字
- 儲存由你決定，未存的變更會自動留成草稿
- 檔案同時被其他程式修改時，可以逐段比對、挑選要留的版本

[編輯的詳細說明 →](docs/editing.md)

### 書庫

把筆記資料夾新增為書庫，就能整理和查找裡面的所有文件。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/screenshot-search-dark.png">
  <img alt="搜尋視窗。輸入「澆水」後列出找到的筆記，每一筆都有標題、所在位置、標籤和一段內文，內文裡的「澆水」用顏色標出來。" src="assets/screenshot-search-light.png">
</picture>

- 中文全文搜尋、標籤、歸檔
- 反向連結與斷鏈檢查，改名或移動時自動更新連結
- 批次新增標籤、取代文字，以及搬移、拆分、合併文件

[書庫的詳細說明 →](docs/library.md)

### AI 協作

透過內建的 MCP server，讓 Claude Code 等 AI 工具搜尋、閱讀、整理和修改你的書庫。

- AI 每次只改指定的段落，不會整份覆寫；你改過的檔案，AI 要重新讀取才能再改
- AI 改檔時，畫面會跟著更新
- 每個書庫可以決定 AI 透過 MCP 能不能讀、能不能改
- 不想讓 AI 透過 MCP 讀到或改到的內容，可以加上「防窺」標記
- 搭配沙盒，把機密文件留在沙盒外，AI 仍能透過 MCP 幫忙讀和改，但看不到防窺的內容

[MCP 的設定與工具 →](docs/mcp.md)　[搭配沙盒使用 →](docs/sandbox.md)

## 安裝

到 [Releases](https://github.com/anewneko/voile-visitor/releases/latest) 下載 `voile-visitor-<版本>-setup.exe`，再執行它。安裝不需要系統管理員權限，只支援 64 位元的 Windows。

安裝程式沒有數位簽章，Windows 可能會跳出「已保護您的電腦」。確定是從上面的網址下載的，就按「其他資訊」→「仍要執行」。也可以照 [DEVELOPMENT.md](DEVELOPMENT.md#產生安裝程式) 自己產生安裝程式。

裝好後：

1. 從開始功能表開啟「ヴワルビジター」。
2. 按 Ctrl+O 開檔、Ctrl+N 新增檔案，或把 `.md` 檔拖進視窗。
3. 想用書庫和 AI 協作的話，按右上角的「⋯」→「書庫」→「新增書庫…」，選你的筆記資料夾。

## 其他說明

- [快捷鍵](docs/shortcuts.md)
- [升級、設成預設程式、移除、資料存放位置](docs/install.md)
- [常見問題與已知限制](docs/faq.md)
- [自己建置、參與開發](DEVELOPMENT.md)

## 授權

程式碼採用 [MIT 授權](LICENSE)。內建字型各有自己的授權：

- Noto Sans TC、Noto Serif TC、Noto Sans JP、Noto Serif JP：[SIL Open Font License 1.1](crates/voile-app/assets/fonts/OFL-Noto.txt)
- DejaVu Sans Mono：[DejaVu Fonts License](crates/voile-app/assets/fonts/LICENSE-DejaVu.txt)

## 名稱由來

「ヴワル」取自東方 Project 中紅魔館的「ヴワル魔法図書館」，Voile Visitor 就是造訪圖書館的訪客。

本專案為個人作品，只以名稱向東方 Project 致敬，與原作及其權利人無關，也沒有使用任何官方素材。
