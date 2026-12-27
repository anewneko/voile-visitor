# 開發

## 建置

需要：

- Windows（主要在 Windows 11 上開發與測試）
- Rust 1.89 以上（edition 2024），MSVC 工具鏈
- Windows SDK 的 `rc.exe`（選用）：用來把圖示與版本資訊嵌入 `vwv.exe`。沒有時仍然可以建置，只是沒有圖示，並會出現警告。

```
cargo build --release
```

| 執行檔 | 位置 | 說明 |
|--------|------|------|
| `vwv` | `target\release\vwv.exe` | GUI 主程式 |
| `vwv-mcp` | `target\release\vwv-mcp.exe` | MCP server（stdio） |

GUI 的 release 版沒有主控台視窗（`windows_subsystem = "windows"`），所以 MCP server 另外做成一個執行檔。

## 產生安裝程式

需要 [Inno Setup 6](https://jrsoftware.org/isinfo.php)：

```
winget install --id JRSoftware.InnoSetup -e --scope user
cargo xtask dist
```

會先建置 release 版，再輸出 `target\dist\voile-visitor-<版本>-setup.exe`。安裝程式的腳本和繁體中文翻譯檔在 `packaging/`。

第三方套件的授權聲明會一併產生（`target\dist\THIRD-PARTY-LICENSES.txt`），和字型授權一起裝到 `licenses\`。套件沒有附授權檔時改用 `packaging/licenses/` 的標準條文；沒有對應的條文就會停下來，補上條文再重跑。

## 發布

推送 `v` 開頭的標籤後，GitHub Actions（`.github/workflows/release.yml`）會產生安裝程式，建立一份附上安裝檔的 release 草稿：

1. 改 `Cargo.toml` 的 `[workspace.package] version`，執行 `cargo build` 更新 `Cargo.lock`，跑完下面的檢查後提交。
2. 推送 master，再建立並推送同版本的標籤：版本是 `X.Y.Z` 時，`git tag vX.Y.Z`、`git push github vX.Y.Z`。標籤和版本不一致時不會建立草稿。
3. 到 GitHub 的 Releases 下載草稿裡的安裝檔試裝，沒問題再按「Publish release」。

Actions 不會跑測試，推送標籤前要先在本機跑過。

## 測試與檢查

交付前這四項都要通過：

```
cargo test
cargo clippy --all-targets
cargo fmt --check
cargo xtask style
```

`cargo xtask style` 檢查單一 `.rs` 檔不超過 400 行、不寫一般註解、介面文字沒有寫死在畫面程式裡。其他程式規則見 [CLAUDE.md](CLAUDE.md)。

### 預設不執行的測試

這些測試很慢、會產生檔案或會動到系統，需要時才單獨執行。

| 指令 | 內容 |
|------|------|
| `cargo test --release -p voile-core --lib privacy::tests::blind -- --ignored` | 防窺的長時間隨機測試，約十分鐘。**改防窺規則，或改 MCP 修改文件的檢查時一定要跑**，原因見「[防窺](#防窺)」。預設 120 萬份文件，可用 `VOILE_ROUNDS` 指定 |
| `cargo test -p voile-app snapshot -- --ignored --nocapture` | 產生所有畫面截圖，見下一節 |
| `cargo test -p voile-app readme_images -- --ignored` | 重新產生 README 的六張截圖，直接改寫 `assets/screenshot-*.png`。這些圖會公開，提交前逐張看過。範例文件在 `crates/voile-app/tests/fixtures/garden/` |
| `cargo test -p voile-core the_real_recycle_bin -- --ignored --nocapture` | 用真正的資源回收筒測試刪除，結束時只清掉自己放進去的那兩份 |
| `cargo test --release -p voile-app perf -- --ignored --nocapture` | 畫面的效能：開頁、捲動、選取、縮放、左右對照、載入字型、打字 |
| `cargo test --release -p voile-app disk_perf -- --ignored --nocapture --test-threads 1` | 開檔、存檔、寫草稿時畫面被擋住多久 |
| `cargo test --release -p voile-core library_perf -- --ignored --nocapture` | 書庫掃描的效能 |
| `cargo test --release -p voile-core search_perf -- --ignored --nocapture` | 全文搜尋的效能 |

### 畫面截圖

截圖供人工檢視，不會自動比對。只想看其中一組時，把上面指令裡的 `snapshot` 換成測試名稱，例如：

```
cargo test -p voile-app split_snapshots -- --ignored --nocapture
```

輸出位置都在 `%TEMP%` 底下，執行完也會印出來。`showcase`、`showcase-150`、`emphasis`、`private`、`copy-button` 這五組可以用 `VOILE_SNAPSHOT_DIR` 改到別的資料夾。

| 測試名稱 | 畫面 | 輸出位置 |
|----------|------|----------|
| **閱讀頁面** | | |
| `report_showcase_snapshots` | 各種 Markdown 語法 | `voile-snapshots\showcase\` |
| `report_zoomed_showcase_snapshots` | 同上，150% 字級 | `voile-snapshots\showcase-150\` |
| `report_emphasis_snapshots` | 粗體與強調 | `voile-snapshots\emphasis\` |
| `report_image_snapshots` | 圖片與各種佔位 | `voile-snapshots\images\` |
| `report_picture_snapshots` | README 與沙盒說明裡的圖片 | `voile-snapshots\pictures\` |
| `report_private_snapshots` | 防窺，閱讀中與編輯中 | `voile-snapshots\private\` |
| `report_copy_button_snapshots` | 程式碼區塊的複製按鈕 | `voile-snapshots\copy-button\` |
| `selection_snapshots` | 選取文字 | `voile-wpm-snapshots\` |
| `wrap_snapshots` | 表格、程式碼、長網址的換行 | `voile-wpn-snapshots\` |
| `reading_top_snapshots` | 閱讀區上方的間距 | `voile-wpv-snapshots\reading\` |
| **視窗與分頁** | | |
| `browser_snapshots` | 整個視窗、找不到檔案、歡迎頁 | `voile-wp4-snapshots\` |
| `artwork_snapshots` | 鎖定標記與歡迎頁 | `voile-wpaa-snapshots\` |
| `brand_snapshots` | 側欄、頁內搜尋列、模式開關、「⋯」選單、設定 | `voile-wpk-snapshots\` |
| `button_snapshots` | 按鈕各狀態與圖示，100%～200% 縮放 | `voile-wpae-snapshots\` |
| `polish_snapshots` | 整理彈窗、提示文字等細部外觀 | `voile-wpac-snapshots\` |
| `split_snapshots` | 左右對照 | `voile-wpg4-snapshots\` |
| `menu_snapshots` | 「⋯」選單與頁面右鍵選單 | `voile-wpab-snapshots\` |
| `tab_menu_snapshots` | 分頁右鍵選單與關閉確認 | `voile-wpv-snapshots\menu\` |
| `completion_snapshots` | 網址列的 Tab 補完 | `voile-completion-snapshots\` |
| **編輯與存檔** | | |
| `mode_snapshots` | 編輯、鎖定、原始文字三種模式 | `voile-wpak\` |
| `lock_snapshots` | 鎖定的分頁 | `voile-wpl-snapshots\` |
| `source_menu_snapshots` | 編輯框的右鍵選單 | `voile-wpam\` |
| `save_snapshots` | 未存標記、關閉詢問、存檔衝突 | `voile-wp5-snapshots\` |
| `prompt_snapshots` | 存檔衝突與草稿不符的卡片 | `voile-wpan-snapshots\` |
| `compare_snapshots` | 衝突比對 | `voile-wph-snapshots\` |
| **書庫、搜尋與彈窗** | | |
| `library_snapshots` | 書庫彈窗與各種書庫狀態 | `voile-wpa-snapshots\` |
| `library_menu_snapshots` | 書庫的右鍵選單與移除確認 | `voile-wpag-snapshots\` |
| `library_access_snapshots` | 書庫的 AI 權限 | `voile-wpau-snapshots\` |
| `library_mark_snapshots` | 書庫的 AI 圖示 | `voile-wpbb-snapshots\` |
| `create_snapshots` | 新增檔案與資料夾 | `voile-wpaf-snapshots\` |
| `tree_item_snapshots` | 檔案樹的重新命名與刪除 | `voile-wpaq-snapshots\` |
| `search_snapshots` | 搜尋結果與命中標示 | `voile-wpb-snapshots\` |
| `batch_snapshots` | 搜尋結果的多選與批次操作 | `voile-wpg1-snapshots\` |
| `tag_snapshots` | 標籤列與搜尋彈窗裡的標籤 | `voile-wpc-snapshots\` |
| `tag_bar_snapshots` | 標籤列換行與「+」小視窗 | `voile-wpal-snapshots\` |
| `links_snapshots` | 反向連結、斷鏈與移動文件 | `voile-wpd-snapshots\` |
| `repair_snapshots` | 修復斷鏈 | `voile-wpar-snapshots\` |
| `dialog_snapshots` | 彈窗外框、搜尋摘要、合併的確認與結果 | `voile-wpba-snapshots\` |
| `key_list_snapshots` | 設定的快捷鍵與關於 | `voile-wpay-snapshots\` |
| `language_snapshots` | 書庫、檔案樹、大綱、書籤、搜尋、網址列補完、標籤、左右對照、反向連結與斷鏈、修復連結、批次整理、關閉分頁，以及新增、重新命名、刪除檔案的英文與日文畫面，寬窄兩種視窗（約 15 分鐘） | `voile-wpas-snapshots\` |
| `language_organize_snapshots` | 詢問與衝突卡片、兩版比對、圖片的狀態、搬移、拆分與合併的英文與日文畫面，寬窄兩種視窗（約 5 分鐘） | `voile-wpas-organize-snapshots\` |
| `language_window_snapshots` | 歡迎頁、打不開的頁面、頁內搜尋、設定、「⋯」選單、分頁與文字的右鍵選單的英文與日文畫面，寬窄兩種視窗 | `voile-wpas-window-snapshots\` |

### 手動測試

先把 `VOILE_CONFIG_DIR` 設成一個測試資料夾，才不會動到自己平常用的草稿、瀏覽狀態、書籤、閱讀紀錄與書庫。設定目錄不同的程式會被當成另一個執行個體，可以和已安裝的版本同時開著。

## 專案結構

```
crates/
├─ voile-core/   所有規則：文件模型、連結、草稿、瀏覽狀態、偏好設定、檔案監看、書庫、搜尋、標籤、連結關係、書籤與閱讀紀錄、差異比對、段落搬移／拆分／合併、防窺與行內標記的編輯
├─ voile-app/    GUI（iced），執行檔 vwv；assets/ 放程式用的素材：品牌色表 theme.json、按鈕規格 buttons.json、介面圖示 icons/、標誌、內建字型與字型授權
└─ voile-mcp/    MCP server，執行檔 vwv-mcp
packaging/       Windows 安裝程式（Inno Setup 腳本、繁體中文翻譯檔、標準授權條文）
.github/         發布用的 GitHub Actions
xtask/           開發用工具（風格檢查、產生安裝程式與第三方授權聲明），不隨產品發布
docs/            給使用者的詳細說明（README 只放大略介紹）
assets/          README 用的圖片
```

## 架構

這一節說明整體怎麼運作，以及**只看程式看不出來的原因和陷阱**。core 各模組的職責寫在該模組 `mod.rs` 的開頭，概念和程式名稱的對照見 [CLAUDE.md](CLAUDE.md) 的命名表。

### 整體

程式分成三個 crate。`voile-core` 放所有規則；`voile-app`（視窗）和 `voile-mcp`（給 AI 用的工具）都只是入口，向 core 查詢或請它修改。因此使用者和 AI 看到的書庫、搜尋結果、標籤規則都一樣。

一份文件從開啟到存檔會經過這些步驟：

1. **開啟**：core 讀進原始文字，切成一個個區塊（段落、標題、表格……），每個區塊只記得自己對應原始文字的哪一段。
2. **顯示**：app 解析各區塊並畫出來。
3. **編輯**：把修改換算成「原始文字的某一段換成另一段」，套用後重新切分區塊。
4. **草稿**：停止修改約 1 秒後，未存的內容寫成草稿，放在設定目錄。
5. **存檔**：先確認檔案沒有被別人改過，再寫入。
6. **同步**：檔案監看發現變動，更新書庫索引；其他程式或 AI 改了檔案時，也是靠它更新畫面。

### 基本原則

- **原始文字是唯一真相**：不從語法樹重新輸出 Markdown。沒編輯到的部分逐位元組不變，包括 CRLF 和結尾換行。
- **安全寫檔**：先寫暫存檔再改名，寫入前比對內容雜湊。檔案被別人改過就不覆蓋，交給使用者決定。
- **先規劃再寫入**：移動、拆分、合併、修復斷鏈會動到很多檔案，所以先算出計畫（在視窗裡操作時會先給使用者確認），執行時再檢查檔案有沒有被改過。
- **開檔與存檔在背景讀寫**：磁碟慢時畫面仍要能操作，所以開檔、存檔、寫草稿、瀏覽狀態與閱讀紀錄都經過 `browser/disk.rs` 讀寫，同一個檔案依序執行。開檔先等 20 毫秒，來得及就直接換頁，畫面才不會閃；再過 200 毫秒還沒好才顯示「載入中」。
- **寫入中又有變動要補寫**：寫入期間略過的要求必須記下來，寫完再補一次，否則最後的修改會漏掉。
- **刪除一律進資源回收筒**：放不進去就不刪。
- **索引只是快取**：書庫索引是設定目錄裡的 SQLite 檔，隨時可以從原檔重建。改變索引結構時要升 `SCHEMA_VERSION`（`library/index.rs`），舊索引會自動重建。

### 防窺

防窺是使用者用 `>!…!<` 包住、不讓 AI 讀到的內容，例如密碼。規則都在 `voile-core/src/privacy/`，語法細節見該模組的說明。改這一塊之前要先了解下面幾點，否則很容易開出漏洞：

- **畫面和 MCP 共用同一套判斷**：遮蔽的範圍故意比畫面大，例如程式碼裡成對的標記，畫面不當成防窺，給 AI 時仍會遮蔽。寧可多遮，不能少遮。
- **「拒絕」也會洩密**：如果 AI 的修改會不會被拒絕和防窺的內容有關，AI 就能一次次試出密碼。所以能不能改，只看遮蔽後的文字來決定；可能和防窺互相影響的修改（例如在同一個段落裡）一律拒絕。錯誤訊息也只能引用遮蔽後的文字和 AI 自己傳來的參數。
- **版本代碼必須是隨機的**：AI 修改前要附上讀取時拿到的 `version`。它如果由內容算出來，AI 就能建立含有猜測內容的文件來比對。
- **搜尋有兩個版本**：給 AI 的結果一定要走 `search_concealed`，它在比對前先遮蔽。
- **標題不能使用防窺**：標題裡的標記是一般文字，AI 讀得到。標記沒有生效時畫面會顯示警告底色，但只是提醒，不影響遮蔽。

這些規則由隨機文件測試把關：

| 測試 | 保證 | 執行時機 |
|------|------|----------|
| `voile-app/src/render/tests/leaks.rs` | 畫面標成防窺的字，AI 一定讀不到 | `cargo test` |
| `voile-app/src/render/tests/exposed.rs` | 有警告的字（行內程式碼除外），AI 確實讀得到 | `cargo test` |
| `voile-core/src/privacy/tests/blind.rs` | 不論防窺的內容是什麼，AI 的修改得到的結果都相同 | 短版在 `cargo test`，長版要[另外跑](#預設不執行的測試) |

### MCP

- **只提供局部修改**：把一段文字換成另一段、在一節的結尾加入內容、建立新文件（`voile-core/src/amend/`），不提供整份覆寫。
- **檔案必須是 AI 讀過的那一版**：不是就拒絕，請 AI 重新讀取。
- **和 GUI 同時使用**：兩邊可以同時讀寫索引。GUI 靠檔案監看反映 AI 的修改，使用者有未存的變更時會跳出衝突卡片。

### 顯示與編輯

- **三種編輯方式**：段落和標題用自製的行內編輯元件（`editor/inline/`），直接在排版好的畫面上改；表格、程式碼等其他區塊用 iced 的 `text_editor` 改原文；「原始文字」模式則是編輯整份文件（`editor/whole/`）。三種共用復原紀錄。
- **進出編輯時版面不能跳動**：行內編輯和閱讀畫面因此共用字型、行距等排版程式，由 `editor/tests/layout.rs` 量測。
- **圖片當成文字排版**：圖片在排版時是一段透明的佔位字元，撐出寬高後才在那個位置畫圖。這樣行內、表格、選取、換行都能沿用文字的處理。
- **圖片在背景載入**：讀檔、下載、解碼在 `images/`。網路圖片在使用者允許之前只讀快取，不連網。超過 2048 像素的圖會縮小，因為 wgpu 放不下。

### 視窗、選單與彈窗

- **`Browser.active` 是有焦點的分頁**：左右對照時也一樣，所以多數功能不必知道畫面有沒有分割。要處理畫面上每一份文件時用 `shown_tabs`；會改變排版寬度的動作要走 `reflow`，才會保持閱讀位置。
- **一次只開一個彈窗**：開另一個就會取代目前的。關掉後要保留的狀態（例如搜尋條件）不能放在 `Dialog` 裡。
- **快捷鍵要包成 `Message::Shortcut`**：彈窗開著時靠它擋下不該作用的按鍵，彈窗裡的按鈕則直接送一般訊息。
- **關閉多個分頁走 `request_close_tabs`**：它會先問使用者，並把草稿都寫好才關。`remove_tabs` 只負責移除，不檢查未存的變更。
- **疊層有兩種**：選單開著時接走所有滑鼠事件；網址列的補完清單只佔自己那一塊，使用者才能繼續打字。選單在輸入法組字時不能攔截按鍵，否則會打斷輸入。
- **同一個輸入框 id 只能有一個**：iced 的 `focus` 會讓所有同 id 的元件都取得鍵盤，左右對照時沒有焦點的那一邊要用別的 id。

### 書庫與檔案

- **檔案樹讀索引，不掃磁碟**：索引裡沒有空資料夾，所以在程式裡新增的資料夾另外記在 `session.json`。
- **監看會擋住資料夾改名**：Windows 上子資料夾被監看時，外層不能改名或刪除，所以執行期間要用 `Browser.resting` 暫停監看。
- **搬動標題時連結會跟著改**：core 的 `organize/` 記住新文件的每一段來自哪裡，藉此算出每個標題的新位置，再更新其他文件的連結、分頁歷史和書籤。

## 主要依賴

| 用途 | 套件 |
|------|------|
| GUI | [iced](https://github.com/iced-rs/iced) `=0.14.0`（鎖定版本，里程碑之間才升級） |
| Markdown 解析 | `pulldown-cmark` |
| 書庫索引、全文搜尋 | `rusqlite`（bundled SQLite，FTS5 trigram 分詞） |
| frontmatter | `yaml-rust2` |
| 檔案監看 | `notify` |
| MCP | `rmcp`（官方 Rust SDK）、`tokio`、`schemars` |
| 開檔對話框 | `rfd` |
| 衝突比對（兩個版本的差異） | `similar` |
| 程式碼高亮 | `two-face`（syntect 與語法定義；配色是自訂的品牌色，不用內建主題） |
| 圖片解碼 | `image`（PNG、JPEG、GIF、WebP、BMP）、`resvg`（SVG，和 iced 用的版本一致） |
| 下載網路圖片 | `ureq`（native-tls：Windows 上用 schannel 與系統憑證，不需要 cmake／nasm；讀系統 proxy） |

依賴一律加在根目錄的 `[workspace.dependencies]`，只開需要的 features。
