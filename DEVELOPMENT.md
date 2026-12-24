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
2. 推送 master，再建立並推送同版本的標籤，例如 `git tag v0.1.1`、`git push github v0.1.1`。標籤和版本不一致時不會建立草稿。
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

`cargo xtask style` 檢查單一 `.rs` 檔不超過 400 行、不寫一般註解。其他程式規則見 [CLAUDE.md](CLAUDE.md)。

預設不執行的測試：

| 指令 | 內容 |
|------|------|
| `cargo test -p voile-app snapshot -- --ignored --nocapture` | 畫面截圖，輸出到 `%TEMP%\voile-snapshots\`（可用 `VOILE_SNAPSHOT_DIR` 指定；`showcase-150` 是 150% 字級）；標籤列與搜尋彈窗的截圖（`tag_snapshots`）固定輸出到 `%TEMP%\voile-wpc-snapshots\`；書庫彈窗的 AI 權限（`library_access_snapshots`）固定輸出到 `%TEMP%\voile-wpau-snapshots\`；檔案樹與書庫彈窗的 AI 圖示（`library_mark_snapshots`）固定輸出到 `%TEMP%\voile-wpbb-snapshots\`；設定的快捷鍵與關於頁（`key_list_snapshots`）固定輸出到 `%TEMP%\voile-wpay-snapshots\`；修復斷鏈（`repair_snapshots`）固定輸出到 `%TEMP%\voile-wpar-snapshots\`；彈窗的外框、搜尋摘要與合併的確認和結果（`dialog_snapshots`）固定輸出到 `%TEMP%\voile-wpba-snapshots\`；程式碼區塊的複製按鈕（`copy_button_snapshots`）輸出到 `%TEMP%\voile-snapshots\copy-button\`；整理彈窗、提示文字等細部外觀的截圖（`polish_snapshots`）固定輸出到 `%TEMP%\voile-wpac-snapshots\`；衝突比對畫面的截圖（`compare_snapshots`）固定輸出到 `%TEMP%\voile-wph-snapshots\`；檔案樹側欄、頁內搜尋列、模式開關、「⋯」選單與設定彈窗各節的深淺主題截圖（`brand_snapshots`）固定輸出到 `%TEMP%\voile-wpk-snapshots\`；閱讀區上方間距（`reading_top_snapshots`）、分頁右鍵選單與關閉確認（`tab_menu_snapshots`）的截圖固定輸出到 `%TEMP%\voile-wpv-snapshots\`；圖片與各種佔位的截圖（`image_snapshots`）輸出到 `%TEMP%\voile-snapshots\images\`；左右對照（`split_snapshots`）的截圖固定輸出到 `%TEMP%\voile-wpg4-snapshots\`；防窺在閱讀與編輯中的截圖（`report_private_snapshots`）輸出到 `%TEMP%\voile-snapshots\private\`；鎖定標記與歡迎頁（`artwork_snapshots`）的截圖固定輸出到 `%TEMP%\voile-wpaa-snapshots\`；按鈕各狀態、圖示與主要畫面在 100%～200% 縮放的深淺主題截圖（`button_snapshots`）固定輸出到 `%TEMP%\voile-wpae-snapshots\`；編輯、鎖定、原始文字三種狀態與左右對照的深淺主題截圖（`mode_snapshots`）輸出到 `%TEMP%\voile-wpak\`；儲存衝突與草稿不符卡片（`prompt_snapshots`）的深淺主題截圖固定輸出到 `%TEMP%\voile-wpan-snapshots\`；原始文字與編輯中區塊的右鍵選單（`source_menu_snapshots`）的深淺主題截圖輸出到 `%TEMP%\voile-wpam\`；檔案樹的重新命名與刪除（`tree_item_snapshots`）的深淺主題截圖固定輸出到 `%TEMP%\voile-wpaq-snapshots\` |
| `cargo test -p voile-core the_real_recycle_bin -- --ignored --nocapture` | 用真正的資源回收筒測試刪除，結束時只清掉自己放進去的那兩份 |
| `cargo test -p voile-app readme_images -- --ignored` | 重新產生 README 的六張截圖，直接改寫 `assets/screenshot-*.png`。畫面內容是 `crates/voile-app/tests/fixtures/garden/` 的範例文件，網址列的暫存資料夾路徑會換成 `C:\筆記`；圖會公開，提交前逐張看過 |
| `cargo test --release -p voile-app perf -- --ignored --nocapture` | 開頁、重建畫面、拖曳選取、字級縮放、左右對照改寬度、載入內建字型、行內編輯長段落打字（`inline_perf`）、原始文字的切換與打字（`mode_perf_short`、`mode_perf_medium`、`mode_perf_long`）的效能 |
| `cargo test --release -p voile-core library_perf -- --ignored --nocapture` | 書庫掃描的效能 |
| `cargo test --release -p voile-core search_perf -- --ignored --nocapture` | 全文搜尋的效能 |

手動測試時，建議先設定 `VOILE_CONFIG_DIR` 指向一個測試資料夾，避免動到自己平常用的草稿、瀏覽狀態、書籤、閱讀紀錄與書庫。設定目錄不同的程式會被當成另一個執行個體，可以和已安裝的版本同時開著。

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

- **規則只寫在 `voile-core`。**`voile-app` 和 `voile-mcp` 都只是入口，不自己實作規則，所以 GUI 和 AI 看到的書庫、搜尋結果、標籤規則都一樣。
- **原始文字是唯一真相**。編輯只替換對應的原始文字範圍，不會從語法樹重新輸出整份 Markdown。沒編輯到的部分逐位元組保持不變，包括 CRLF 和結尾換行。
- **寫檔一律先寫暫存檔再改名**，寫入前比對內容雜湊，檔案被別人改過就不直接覆蓋，交給使用者決定。
- **MCP 只提供局部修改，不提供整份覆寫。**`voile-core/src/amend/` 把一段文字換成另一段（`replace_text`）、在一節的結尾加入內容（`append_to_section`）、建立新文件（`create`）；app 透過檔案監看反映變動，有未存的變更時跳衝突卡片。寫入時檔案必須仍是讀取時的那一版（`Stamp`：內容雜湊與修改時間），在暫存檔寫完、改名之前比對。給 AI 的 `version` 是每次讀取都不同的隨機代碼，對照表在 `voile-mcp/src/versions.rs`，只留在記憶體裡：代碼如果由內容算出來，AI 就能建立含有猜測內容的文件來比對防窺的原文。
- **「拒絕」也不能透露防窺的內容。**AI 的修改是「遮蔽後的文字的一個範圍換成另一段」（`privacy::Masked`），先只看遮蔽後的文字決定准不准（`privacy/guard.rs`），通過後才套用到原文，再確認防窺的內容、數量、順序與其他文字都和預期相同。只做後面那一步的話，AI 可以用「有沒有被拒絕」試出防窺裡有沒有反引號、中括號，甚至猜中整段內容。所以和防窺在同一個段落（儲存格、程式碼的一行）裡、可能互相作用的修改一律拒絕。「遮蔽後的文字相同時，不論防窺的內容是什麼，結果都相同」由隨機文件測試（`privacy/tests/blind.rs`）把關；改防窺規則時要另外跑 `cargo test --release -p voile-core --lib privacy::tests::blind -- --ignored`（預設 120 萬份文件，約十分鐘；次數用環境變數 `VOILE_ROUNDS` 指定）。
- **圖片在背景載入**。渲染層（`render/`）只負責排版與繪製：圖片在模型裡是一段固定的佔位字元（`render/picture.rs` 的 `PLACEHOLDER`），用透明等寬字撐出圖片的寬高，排版後在那個位置畫圖（`render/select/figure.rs`），所以行內、表格、連結、選取、換行都沿用文字的處理。讀檔、下載、解碼在 `images/`（4 條背景執行緒、磁碟快取 `image-cache\`），由 `browser/imaging/` 依分頁內容同步、送出請求並在載入後保持閱讀位置；網路圖片預設只讀快取，使用者允許（點圖、載入全部、設定裡的一律載入或信任網域）後才連網（`images::Fetch`）；信任網域的比對規則在 core 的 `preferences/`。wgpu 的圖集放不下超過 2048 像素的貼圖，解碼時會縮小。
- **選單與彈窗都疊在主視窗上。**「⋯」選單用自製的彈出元件（`browser/menu/popup.rs`，`Widget::overlay`）：選單畫在所有內容之上，開著時接走所有滑鼠事件，點選單外只會關閉選單，不會傳到頁面（不和選取、單擊延後衝突）；可以貼著某個元件或在任意位置開啟，項目可以變灰。三個選單共用 `Browser::with_menu` 與同一個高亮 `Browser.highlight`；疊層也接走方向鍵、Home／End、Enter、空白鍵與 Esc，組字中除外。設定、書庫、搜尋結果、書籤／閱讀紀錄、跨文件大綱都是彈窗，用共用的 `browser/dialog/`（變暗的背景、×、點背景關閉，中、大兩種尺寸），同時只開一個（`Browser::dialog`）；分頁（`tab.rs` 的 `Content`）只放文件與新分頁。`Dialog` 變體只標示開著哪一個，關掉後要保留的狀態放在外面：搜尋條件、結果、捲動位置與批次多選在 `Searches.page`，書籤／閱讀紀錄顯示哪個清單在 `Bookmarks.pane`，大綱在 `Browser.outline`；搜尋條件與大綱設定另外寫進 `session.json`（core 的 `SearchDialogState`、`OutlineDialogState`），重開時不會自動打開彈窗。搜尋結果、大綱、斷鏈清單只在對應的彈窗開著時才重新查詢。鍵盤與滑鼠側鍵產生的訊息一律包成 `Message::Shortcut`，彈窗開著時只放行 Esc 與開關彈窗的鍵；彈窗裡的按鈕直接送一般訊息，所以不受影響。偏好設定（網路圖片政策、信任網域）存在設定目錄的 `preferences.json`；主題與字級倍率屬於瀏覽狀態，仍在 `session.json`。
- **關閉分頁都經過 `browser/closing.rs`。**`remove_tabs` 只負責移除（決定接著顯示哪個分頁、清掉拖曳狀態、更新歡迎頁的草稿清單），單一分頁的 `close` 也用它。一次關多個分頁用 `request_close_tabs`：有未存的變更時先開確認彈窗（`Dialog::CloseTabs`），確認後 `close_keeping_drafts` 先把所有草稿寫好才移除，任何一份寫不進去或同一個檔案有兩個版本時就整個不關。分頁右鍵選單在 `browser/tab_menu/`，沿用 `browser/menu/` 的彈出元件；分頁列可以橫向捲動，捲動區裡的游標座標含捲動量，所以滑鼠位置由包在分頁列最外層的 `pointer.rs` 取得。
- **標籤列的小視窗在 `browser/tagging/`。**`anchored.rs` 是疊在頁面上的元件：開啟時記下「+」的位置就不再移動（加了標籤、「+」往右移時，清單不會從滑鼠下跑掉），接走所有滑鼠事件，但和選單不同，除了 ↑／↓、Enter、Esc 以外的按鍵都交給裡面的輸入框，組字中這四個鍵不作用。`offer.rs` 算出清單要列什麼，`picker.rs` 處理操作；小視窗的狀態只有一份（`Tagging.picker`），`sync_tag_picker` 在換分頁、換頁、跳出卡片、開其他選單或彈窗時關閉它。
- **左右對照在 `browser/split/`。**`Browser.active` 一直是有焦點那一邊的分頁，`Browser.split` 只多記另一邊是哪個分頁、焦點在左或右、寬度比例，所以工具列、快捷鍵等「作用在目前分頁」的程式不必知道有沒有分割；要處理畫面上每一份文件的地方用 `shown_tabs`。每一邊送出的訊息包成 `Message::On(分頁, 訊息)`，`enter_half` 決定要先把焦點移過去，還是就地套用（選取、編輯結果）。分割元件 `divider.rs` 在把滑鼠按下轉交給兩邊之前先送出換焦點的訊息，另一邊因為「點在外面」而送出的取消選取才會被略過。iced 的 `focus` 會讓所有同 id 的元件都取得鍵盤，所以只有有焦點的那一邊用標準的輸入框 id，另一邊用別的 id。會改變排版寬度的動作（開始、結束、改寬度、縮放）都走 `reflow`：先量兩邊的位置，改完再各自捲回。
- **網址列的 Tab 補完在 `browser/completion/`。**`query.rs` 把網址列的文字拆成「保留的前段」與「要比對的最後一段」，`source.rs` 在背景讀資料夾或標題（最多等 5 秒；標題依序取自已開的分頁、書庫索引、檔案），`mod.rs` 的 `Round` 是一輪補完：讀一次、之後的 Tab 只換選到的那一筆。按 Enter 時路徑是資料夾的話，`submit_address` 改叫 `enter_folder`，開一輪還沒選任何一筆的補完（`position` 是 `None`）。每輪有序號，文字、分頁一變這一輪就結束，晚到的結果對不上序號就丟掉。Tab 從 `input.rs` 進來，先查網址列有沒有焦點。候選清單是 `dropdown.rs` 的疊層，和選單的 `popup` 不同：只佔自己那一塊，清單以外的滑鼠事件照常往下傳，鍵盤只接走 ↑／↓ 與 Esc，所以開著時仍能在網址列打字。截圖測試：`cargo test -p voile-app completion_snapshots -- --ignored --nocapture`。
- **新增檔案與資料夾在 `voile-core/src/create/` 與 `browser/create/`。**名稱只檢查、不改寫（沒有副檔名時補 `.md`），用「不存在才建立」的方式寫入，所以不會蓋掉既有檔案。檔案樹只讀索引，索引裡沒有空資料夾，所以程式裡新增的資料夾另外記在 `session.json`，讀檔案樹時用 `Folder::add_folders` 加進去；檔案樹的右鍵選單在 `browser/sidebar/context.rs`。
- **刪除一律進資源回收筒**，在 `voile-core/src/delete/` 與 `browser/delete/`。`recycle/` 先看系統的回收筒設定與容量，再用 `IFileOperation` 移過去，放不進去就不刪。回收筒以函式傳入，一般測試都用替身。Windows 上子資料夾被監看時外層資料夾不能改名或刪除，所以執行期間 `Browser.resting` 會暫停那個資料夾裡的監看。
- **搬移段落、拆分、合併先規劃再寫入**。core 的 `organize/` 把每份新內容組成一串片段（`Assembly`／`Segment`），每個片段記得它來自哪份舊文件的哪段原始文字（或是新寫的清單、轉址、補上的標題）；組好後依「片段內第 k 個標題 ↔ 舊範圍內第 k 個標題」配對出每個舊錨點的新位置（`AnchorMap`），重複標題的 `-1` 後綴因此由重新計算自然得出。連結依它所在片段的舊文件解讀、查對照表後寫回，其他文件從索引的反向連結找出、用同一套規則改寫；分頁歷史與書籤用 `History::remap`、`BookmarkList::remap` 跟著。規劃結果（`Reorganization`）先給使用者確認，執行時先比對所有會改動檔案的雜湊、任一不符整個取消，再依序寫入新內容、來源，最後才刪檔。GUI 的入口在 `browser/organize/`：頁面外包一層 `ContextArea` 接右鍵，用 `Page::measure()` 換算滑鼠下的區塊，選單沿用 `browser/menu/` 的彈出元件（`Placement::At`）。搜尋彈窗的「合併…」送 `Start::MergeFrom`（已選的路徑依結果順序排好，第一份是合併目標），不綁定發動的分頁（`Organize.tab` 為 `None`），所以每個分頁都照 `History::remap` 跟著。
- **編輯 session 有三種本體。**原始文字用整份原文的 `Body::Whole`（`editor/whole/`），範圍一直是整份文件，`probe.rs` 代替繪圖器讀出 iced 編輯框的折行結果，`sheet.rs` 用它回報各區塊原文的位置，閱讀位置與捲動因此和渲染頁共用同一套；其他時候 `editor::Session` 依區塊種類選：只含一個段落或標題時用自製的行內元件（`editor/inline/`，`Body::Inline`），其他區塊用 iced 的 `text_editor`（`Body::Source`）；行內編輯中打成清單、程式碼區塊等時立刻換成原文框，反過來不自動換回。行內元件的資料是原始文字加上 `markup.rs` 解析出的樣式範圍，`display.rs` 依游標位置決定哪些標記露出，產生顯示字串與「顯示位置 ↔ 原文位置」的對照；`runs.rs` 把顯示片段轉成渲染層的 `Run`／`Span`，字型分段、字級、行距、標題外框（`render::heading_frame`）都和閱讀畫面共用，所以進出編輯版面不變（`editor/tests/layout.rs` 量測）。座標與位置換算、底線與行內程式碼底色、雙擊選字、拖曳邊緣捲動也直接用 `render/` 匯出的函式。`Inline::perform` 只回傳 `Effect`（移動、修改、離開區塊），寫入文件與復原紀錄由 `editor::State` 做，三種本體共用同一份 `editor::history`；`adapt.rs` 把 `text_editor` 的動作轉成行內動作，所以既有的編輯測試兩種本體都能跑。`>!…!<` 也在 `markup.rs` 解析成樣式範圍（`Style.private`），露出規則和粗體相同；和其他樣式交錯時合成一個範圍一起露出。Ctrl+B／I 與 Ctrl+Shift+P 在兩種本體都呼叫 core 的 `markup::toggle_marker`（回傳一處替換與新的選取），游標所在的字由 app 斷字（`editor/word.rs` 的 `word_at`）後傳入。Ctrl+B 在 `Browser::shortcut` 分流：行內編輯框有焦點時交給元件加粗，否則切換檔案樹。
- **編輯框的右鍵選單在 `browser/marking/command.rs`。**剪下、貼上、全選送出和快捷鍵相同的 `editor::Message::Action`，選取在執行的當下才取，選單開著時文件被重新載入也不會用到舊的範圍。右鍵有沒有按在編輯框上，由 `browser/organize/place.rs` 的 `editor_covers` 用編輯框實際的範圍判斷。測試用 `Harness.clipboard` 代替系統剪貼簿。
- **防窺標記在 core 判斷，渲染與 MCP 共用。**`privacy/` 先找出同一行內成對的 `>!`、`!<`，換成兩個同樣佔 2 位元組的控制字元（U+0091、U+0092）再交給 pulldown-cmark，兩個標記都落在同一個葉節點的一般文字裡才算數；落在程式碼、HTML、連結網址、圖片說明、frontmatter 或另一個儲存格的標記會記下來、不再參與配對，然後重新配對與解析，直到全部成立（`scan.rs`，最多 16 輪），所以 `` `>!` 是語法 >!pw!< `` 的 pw 仍認得出來；位元組偏移不變，所以 core 的區塊切分與 app 的渲染都直接解析換過字元的文字，渲染層看到控制字元就把 `Run.privacy` 切換成 `Private`。標題不能使用防窺：配對完成後，落在標題裡的一對換成另外兩個控制字元（U+0081、U+008D），顯示前用 `restore_plain` 換回 `>!`、`!<`。標題也要換字元，結構才不會變：行首 `>!…!<` 下一行接 `===`／`---` 時仍是底線式標題，標題文字與錨點也不受影響。MCP 的 `read_book` 用 `redact` 只換掉內容，範圍刻意比畫面大：整份與逐區塊（畫面的解析方式）的結果取聯集，再加上程式碼、圖片說明裡同一行成對的標記（標題裡的除外）；標題一律照原文輸出。標題寫成連結文字時用 `graph::link_text` 跳脫標記，才不會在段落裡變成防窺。「畫面標成防窺的字，MCP 一定讀不到」由隨機文件測試（`render/tests/leaks.rs`）把關，改防窺規則時要跑它。檢索不另存欄位，`search_concealed` 在比對前把候選文件的內文遮蔽，所以索引結構不變。右鍵的防窺、粗體、斜體：`Run.source` 記錄每段顯示文字的原文位置，`Page::selection_sources` 逐字對齊（處理跳脫、實體、軟換行）換回原文範圍，再交給 core 的 `privacy::toggle_private`、`markup::toggle_style`（每行各包一段、重新解析確認成立；防窺會略過標題），結果用 `editor::Message::Retext` 寫入成一個復原步驟。
- **沒有生效的防窺只提醒，不影響判斷。**`privacy::exposed_spans` 沿用同一次配對的結果，找出落在標題裡的成對標記，以及同一個葉節點（表格是同一格）、同一行內沒有 `!<` 的 `>!`；行首的 `>!` 被解析成引言時，`>` 不在一般文字裡，另外用「不在程式碼、HTML 等原文範圍」認出來。app 的 `render::Exposure` 在範圍邊界切開 `Run`，標成 `Privacy::Exposed`，渲染與行內編輯框都用 `Scheme.warning` 畫底色。儲存時的處數用 `count_exposed` 逐區塊加總，和畫面、`redact` 的逐區塊解析一致。逐區塊和整份的判斷相同時，「有警告的字（行內程式碼除外），MCP 一定讀得到」由 `render/tests/exposed.rs` 的隨機文件測試把關。
- **書庫索引只是快取**。每個書庫一個 SQLite 檔（WAL 模式），放在設定目錄，不放進書庫資料夾；隨時可以從原檔重建。GUI 和 MCP 可以同時讀寫。文件之間的連結與標題（錨點、層級、文字）也存在同一個索引裡，反向連結、斷鏈、改名時改寫連結、跨文件大綱都從這裡查。索引結構改變時升 `SCHEMA_VERSION`（`library/index.rs`），舊索引開啟時會自動重建。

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
