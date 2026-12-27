# voile-visitor

以 Rust + iced 撰寫的 Markdown 瀏覽器／編輯器。定位：**瀏覽器之於 HTML ＝ voile-visitor 之於 MD**。另提供 MCP server 讓 AI 讀取與整理書庫。

本檔只放程式規則。計畫、進度與 session 協作流程不在 repo 內，由上層目錄的 `CLAUDE.md` 說明。

## 結構

| crate | 種類 | 說明 |
|-------|------|------|
| `crates/voile-core` | lib | 所有規則：文件模型、連結、草稿、session、監看、書庫、檢索…… |
| `crates/voile-app` | bin `vwv` | iced GUI |
| `crates/voile-mcp` | bin `vwv-mcp` | MCP server（stdio） |
| `xtask` | bin | 開發用工具（`cargo xtask style`、`cargo xtask dist`），不隨產品發布 |
| `packaging/` | — | Inno Setup 安裝程式腳本、翻譯檔與標準授權條文 |
| `.github/` | — | 推送 `v*` 標籤時產生安裝程式並建立 release 草稿 |

MCP 獨立成執行檔，是因為 GUI 在 release 版使用 `windows_subsystem = "windows"`，沒有主控台可供 stdio 使用。

## 架構鐵則

- **規則只寫在 `voile-core`**。`voile-app` 與 `voile-mcp` 都是薄殼，不自行實作規則。
- **原始文字是唯一真相**：編輯只替換對應的原始文字範圍，**絕不**從語法樹重新輸出整份 MD。未編輯的部分必須逐位元組保持不變（含 CRLF、結尾換行）。
- **MCP 只提供局部修改**：把一段文字換成另一段、在一節的結尾加入內容、建立新文件，不提供整份覆寫。修改依遮蔽後的文字描述，由 core `amend/` 套用到原文；讀取後檔案被改過就拒絕，會影響防窺也拒絕。能不能改與錯誤訊息只能由 AI 讀得到的內容決定，不能透露防窺的內容。
- 寫入使用者檔案一律採「寫暫存檔再改名」，不可直接覆寫。
- 任何會覆蓋使用者內容的情況（外部修改衝突、草稿與原檔不符）都要讓使用者選擇，不可自動決定。

## 開發

```
cargo build
cargo test
cargo clippy --all-targets
cargo fmt
cargo xtask style
```

建置 GUI 需要 Windows SDK 的 rc.exe（嵌入圖示用；沒有時只少了圖示）。產生安裝程式需要 Inno Setup 6（`cargo xtask dist`）。

交付前四項都要通過：`cargo test`、`cargo clippy --all-targets` 無警告、`cargo fmt --check`、`cargo xtask style`。

## 程式風格

工具會檢查的部分寫在設定檔，這裡只寫工具管不到的規則。

| 設定檔／工具 | 內容 |
|--------------|------|
| `rustfmt.toml` | 排版（行寬 100、LF） |
| `Cargo.toml` `[workspace.lints]` | clippy pedantic、禁止 `unwrap`／`dbg!`／`println!`、`unsafe` 預設禁止、關閉 lint 必須用 `#[expect(..., reason = "...")]` |
| `clippy.toml` | 測試中允許 `unwrap`、`dbg!`、`println!` |
| `.editorconfig`、`.gitattributes` | UTF-8、LF；測試範例檔不轉換 |
| `cargo xtask style` | 單檔 400 行上限、禁止一般註解、禁止寫死的介面文字 |

### 註解與檔案大小

- **不寫一般註解**（`//`、`/* */`）。意圖用命名、型別、拆小函式表達。
- **文件註解**（`///`、`//!`）只寫在 `pub` 項目上：core 必須寫（`missing_docs` 會檢查），其他 crate 可選。
- 唯一例外：`unsafe` 區塊前的 `// SAFETY:`。
- 需要說明為何關閉某個 lint 時，寫在 `#[expect(lint, reason = "...")]` 的 `reason` 裡。
- **單一 `.rs` 檔最多 400 行**（含同檔測試）。快超過時，先把測試移到同目錄的 `tests.rs`（以 `#[cfg(test)] mod tests;` 引入），仍超過就依職責拆子模組。
- 設定檔（`.toml` 等）不受此限，可保留說明用的註解。

### 語言與命名

- 文件註解、錯誤訊息、UI 文字、commit 訊息：繁體中文。識別字、檔名、分支名稱：英文。
- **介面文字不寫死在畫面程式裡**，切換語言才會生效：
  - app 的介面文字只寫在 `crates/voile-app/src/i18n/`，用 `messages!` 宣告，三種語言（`zh`、`en`、`ja`）都要寫，缺一種無法編譯。帶入數字與名稱的句子整句寫，不拼接片段。
  - 要存起來的錯誤與狀態存 `Phrase` 或原本的錯誤，不先 `to_string()`。
  - core 給使用者看的文字只寫在 `#[error]` 或 `Display`（固定是中文，MCP 直接使用），並用 `localized!` 宣告英文與日文；介面用 `localized(語言)` 取得文字。
  - 檢查擋下的字串真的不是介面文字時，才加進 `xtask/src/wording/allowed.rs` 的 `ALLOWED`，並寫理由。
- 命名遵循 Rust 慣例（型別 `UpperCamelCase`，其餘 `snake_case`）。
- **程式內部用一般英文名詞，不用世界觀用語**。世界觀名稱（如 MCP 工具 `seek`、`read_book`）只出現在使用者看得到的地方。各 WP 必須使用下表的名稱：

| 概念 | 程式名稱 | 備註 |
|------|----------|------|
| 文件 | `Document` | 一份 MD 的原始文字與區塊 |
| 區塊 | `Block`、`BlockKind`、`BlockId` | |
| 原始文字範圍 | `SourceRange` | 見下方「文字位置」 |
| 換行格式 | `LineEnding` | `Lf`／`CrLf`，保留原檔格式 |
| 渲染後的頁面 | `Page` | 模組 `render/`；區塊與 `Document::blocks()` 一一對應 |
| 區塊位置量測結果 | `PageLayout` | 各區塊在內容座標中的位置、捲動量 |
| 連結、連結目標 | `Link`、`LinkTarget` | |
| 錨點 | `Anchor`、`AnchorGenerator` | `AnchorGenerator` 依序產生不重複的錨點 |
| 分頁、瀏覽歷史 | `Tab`、`History`、`HistoryEntry` | `HistoryEntry` 是瀏覽歷史中的一頁 |
| 新分頁（歡迎頁分頁） | `HistoryEntry::blank`、`Content::Blank`、`Tab::blank`、`Message::NewTab` | 歷史第一頁是 `blank` 的頁；分頁只有文件與新分頁，每個都有歷史；`Tab::is_document` 不含新分頁 |
| 捲動位置 | `ScrollPosition` | 區塊序號＋區塊內偏移，不記像素 |
| 草稿、草稿存放處 | `Draft`、`DraftStore` | 模組 `draft/` |
| 檔案內容雜湊 | `ContentHash` | SHA-256，用來偵測外部修改 |
| 分頁上的詢問／衝突卡片 | `Prompt`、`Choice` | 模組 `conflict/` |
| 瀏覽狀態（延續上次瀏覽） | `Session`、`SessionStore` | 模組 `session/`；與「開發 session」無關。`SessionStore` 讀寫 `session.json` |
| 閱讀位置（內容定位） | `Place`、`ViewPlace`、`CursorPlace`、`CursorPlace::locate_exactly` | 章節錨點＋區塊序號＋區塊內容雜湊，檔案被改後仍能找回；`locate_exactly` 給原始文字用，保留檔尾空行的位置 |
| 視窗狀態 | `WindowState`、`WindowTracker` | |
| 檔案監看、讀到的檔案狀態、外部修改的判斷結果 | `Watcher`、`Observation`、`Reaction` | 模組 `watch/`；`observe` 在背景讀，`Observation::react` 用當下的狀態判斷 |
| 文件的背景讀寫 | `Disk`、`Stored`（寫入的結果）、`Saving`（進行中的存檔） | app `browser/disk.rs`；同一路徑依序執行；開檔、存檔、寫草稿都走這裡 |
| 載入中的頁面 | `Loading`、`Arrival`（讀完後的定位）、`Probe`（開檔前檢查路徑）、`Content::Waiting` | app `browser/loading.rs`；`Content::Waiting` 是還沒有內容的分頁 |
| 等寫完再做的事 | `After`、`settle` | app `browser/drafting.rs`；換頁、關分頁前先寫完草稿與存檔 |
| 測試用的慢速磁碟 | `SlowDisk` | core `disk/slow.rs`，feature `slow-disk` 只給測試開 |
| 單一執行個體的鎖 | `InstanceLock` | 模組 `instance/`；之後啟動的執行個體用 `hand_over` 把檔案交給它 |
| 經由連結到達的頁 | `HistoryEntry::linked`、`is_openable` | 只有連結到達的頁才檢查副檔名 |
| 分頁模式（編輯、鎖定、原始文字） | `Mode`（`Edit`、`Locked`、`Source`）、`Tab.mode`、`Tab::is_locked`、`TabState` 的 `locked`／`source`、`Message::SetMode`、`Message::ToggleLock`、`request_mode`、`sync_source`、`Browser::mode_switch` | app 模組 `browser/mode.rs`、`browser/lock.rs`；`mode_switch` 是文件頁面右上角的三段浮動開關 |
| 原始文字的編輯框 | `Whole`、`Sheet`、`Probe`、`refit`、`open_whole`、`close_whole`、`follow_source`、`reloaded` | app 模組 `editor/whole/`；`Probe` 讀出折行結果，`Sheet` 以渲染頁的區塊 id 回報位置 |
| 到達某一節時移動游標 | `State::arrive`、`Tab::arrive_at_block`、`Tab::arrive_at_place` | 只在原始文字移動游標，不算使用者點過或打過字 |
| 狀態列訊息的自動清除 | `StatusTimer` | app 模組 `browser/status.rs` |
| 整行縮排 | `editor::Message::Indent` | app 模組 `editor/indent.rs` |
| 行內所見即所得（段落與標題） | `InlineEditor`（元件）、`Inline`（狀態）、`Markup`（行內標記解析）、`Display`、`Chunk`、`Bias`（顯示字串與原文位置對照）、`Effect`（行內動作的結果：`Moved`／`Edited`／`Leave`）、`Leave`（離開區塊：跨到相鄰區塊或合併）、`Body`（編輯 session 的本體：`Source`／`Inline`／`Whole`）、`adapt`（`text_editor` 動作轉成行內動作） | app 模組 `editor/inline/`、`editor/body.rs`（WP I-a）；Ctrl+B 分流用 `browser/update.rs` 的 `unless_editor_focused` |
| 防窺標記 `>!…!<` | `PrivateSpan`、`private_spans`、`mark_private`、`toggle_private`、`redact`、`in_headings`、`restore_plain`、`REDACTED`、`search_concealed` | core 模組 `privacy/`，`search_concealed` 在 core `search/`；渲染與 MCP 共用同一套判斷；標題裡的不算防窺 |
| 給 MCP 的局部修改 | `amend`（`replace_text`、`append_to_section`、`create`、`new_path`）、`AmendError`、`Stamp`（一版檔案）、`Snapshot` | core 模組 `amend/`；mcp 的 `edit_book`、`insert_section`、`create_book`，結果是 `Written`，`Versions` 把給 AI 的隨機代碼對到 `Stamp` |
| 遮蔽後的文字、修改時的防窺保護 | `Masked`、`PrivacyChanged`、`keeps_private`、`guard::is_safe` | core `privacy/masked.rs`、`guard.rs`；mcp `guarding.rs` |
| 沒有生效的防窺 | `exposed_spans`、`count_exposed`；`Privacy`（`None`、`Private`、`Exposed`）、`Exposure`、`Scheme.warning` | core `privacy/exposed.rs`；app `render/exposure.rs`、`render/model.rs`、`theme/`；只提醒，不影響遮蔽 |
| 行內標記的編輯 | `TextEdit`、`apply_edits`、`Style`、`toggle_style`、`Marker`、`Toggled`、`toggle_marker` | core 模組 `markup/`；粗體、斜體、防窺共用 |
| 文字右鍵選單 | `MarkMessage`、`TextActions`、`Browser::text_entries`、`Page::selection_sources`、`Run.source`、`Run.privacy`、`Ends`、`private_ends`；編輯框用 `EditCommand`、`MarkMessage::InEditor`、`Browser::editor_entries`、`State::has_selection`、`State::selected_text` | app 模組 `browser/marking/`，編輯框的剪下、複製、貼上、全選在 `marking/command.rs`；`selection_sources` 把選取換回原文範圍，`Ends` 是防窺底色的圓角（`render/view/inline.rs`） |
| 書庫 | `Library`、`LibraryEntry`、`LibraryId`、`Registry` | core 模組 `library/`；`Registry` 是登錄清單 `libraries.json`，`LibraryId` 是根目錄路徑的 SHA-256 |
| 索引中的文件 | `IndexedDocument` | |
| 書庫範圍 | `Scope`（`All`、`One`） | 查詢全部或單一書庫 |
| 書庫的 MCP 權限 | `Access`（`Hidden`、`ReadOnly`、`Editable`）、`Registry::access`／`set_access`／`visible`、`LibraryEntry::crosses_link`；`LibraryMessage::SetAccess`、`Libraries::access`、`access_switch` | core `library/access.rs`、`registry.rs`；app `browser/library/access.rs`；介面上叫「AI 權限」 |
| 書庫的「AI」標籤 | `access_mark`、`mark_hint`、`ACCESS_MARK`、`AccessMark`（文字）、`theme::style::mark`；名稱先縮、標籤緊跟在後的元件 `beside`／`Beside` | app `browser/library/mark.rs`、`beside.rs`、`i18n/library.rs`；唯讀與可編輯同一個樣式 |
| MCP 的啟動參數與權限檢查 | `Options`、`Purpose`（`Read`、`Write`）、`authorize`、`refuse_links` | mcp `options.rs`、`libraries.rs`、`reading.rs`；寫入類工具一律用 `Purpose::Write` |
| frontmatter 中繼資料 | `Metadata` | `title`、`tags`、`archived` |
| 書庫彈窗 | `Dialog::Library`、`LibraryMessage`、`open_library_dialog`；`Dialog::RemoveLibrary`、`LibraryMessage::AskRemove`、`remove_view` | app 模組 `browser/library/`，彈窗在 `library/dialog.rs`，移除的確認彈窗在 `library/removal.rs`；Ctrl+Shift+L 開關 |
| 檢索 | `SearchQuery`、`SearchHit`、`SearchResults`、`Snippet`（`plain`、`around`、`private`） | core 模組 `search/`；GUI 的片段是 `Snippet::plain`（只有看得到的文字，`private` 是防窺的範圍），MCP 的是 `Snippet::around`（遮蔽後的原文） |
| 搜尋彈窗 | `Dialog::Search`、`Searches.page`、`SearchPage`、`SearchMessage`（`Show` 回到上次的結果、`ShowIn` 把範圍設為指定的書庫再開、`Scrolled` 記捲動位置）、`results_id`、`open_search_dialog`、`SearchDialogState`、`Session.search_dialog` | app 模組 `browser/search/`，彈窗在 `search/dialog.rs`，`search_page()` 回傳 `&SearchPage`；`SearchDialogState` 在 core `session/`，serde alias 讀舊鍵 `search` |
| 文字標示（檢索命中與頁內搜尋共用） | `Highlight`、`Marks`、`MarkTarget`、`Page::set_marks`、`Page::mark_targets`、`Page::set_current_mark`、`Page::marked_terms` | app 模組 `render/marks.rs` |
| 標誌 | `artwork::logo` | app 模組 `browser/artwork.rs`；素材是 `assets/logo-*.svg` |
| 介面圖示 | `Icon`、`glyph` | app `theme/icon.rs`；素材在 `assets/icons/`，一律 16 px，顏色跟著外層的文字色，要指定時用 `tint` |
| 按鈕 | `Kind`、`Shape`、`IconShape`、`theme::button`、`button_with`、`icon_button`、`shaped`、`theme::segments` | app `theme/button.rs`、`segments.rs`（三段開關）；數值和 `assets/buttons.json` 一致，畫面不自己寫內距、字級、樣式 |
| 分頁標題 | `label_view`、`marked_label` | app 模組 `browser/label.rs`；`label_view` 給分頁與對照標示列（鎖是圖示），`marked_label` 只給視窗標題（鎖是 🔒 文字） |
| 頁內搜尋列 | `FindBar`、`FindMessage`、`Message::Find`、`Tab::find`、`panel`、`half_panel` | app 模組 `browser/find/`；`panel` 浮在文件上，`half_panel` 給左右對照用、排在文件上方；`update` 處理完每個訊息後呼叫 `sync_find` |
| 頁面內容版本 | `Page::revision` | 每次 `sync` 換一個全域唯一的號碼，用來偵測內容變動 |
| 圖片規格、載入狀態、顯示方式 | `ImageSpec`、`Picture`（`Loading`／`Ready`／`Failed`／`Blocked`）、`Pictures`、`Media`、`Shown`、`render::Message::LoadImage` | app `render/picture.rs`；`Page::set_picture`、`Page::blocked_count`；`Look` 用 `look.media()` 取 |
| 圖片的排版與繪製 | `Figure`、`FigureStyle` | app `render/select/figure.rs` |
| 圖片來源、載入方式、磁碟快取 | `ImageKey`（`Local`／`Remote`）、`Fetch`（`CacheOnly`／`Network`／`Refresh`）、`DiskCache` | app 模組 `images/` |
| 圖片的 app 狀態與訊息 | `Images`、`ImageMessage`（`LoadAll` 是載入這份文件的網路圖片） | app 模組 `browser/imaging/` |
| 字級縮放倍率 | `Zoom`、`Zooming`、`ZoomMessage`、`Message::Zoom`、`Session.zoom` | app `render/zoom.rs`、`browser/zoom/`；渲染尺寸經 `Look::px` |
| 品牌色表與主題 | `Scheme`（`DARK`、`LIGHT`）、`theme::scheme`、`theme::style::*` | app 模組 `theme/`；色值和 `assets/theme.json` 一致，新元件從這裡取色 |
| 焦點外框 | `FocusRing`、`focus_ring` | app `theme/focus.rs`；輸入框、編輯區外面包一層 |
| 彈出選單（「⋯」選單、右鍵選單） | `Popup`、`popup`、`Placement`（`BelowEnd`、`At`）、`Entry`（`item`、`Separator`）、`panel`（回傳 `Panel`）、`Browser::with_menu`、`Browser.highlight`、`MenuMessage`（`Key`、`Highlight`） | app 模組 `browser/menu/`；`Popup` 是自製 overlay，開著時接走所有滑鼠事件與選單的按鍵 |
| 共用彈窗 | `Dialog`（`Settings`、`Library`、`Search`、`Bookmarks`、`Outline`、`Organize`、`CloseTabs`、`Create`、`Rename`、`Delete`、`Repair`、`RemoveLibrary`）、`DialogSize`（`Medium`、`Large`）、`frame`、`show_dialog`、`close_dialog`、`Browser::is_showing`、`Message::CloseDialog` | app 模組 `browser/dialog/`；`Browser::dialog` 同時只開一個，`show_dialog` 直接取代目前的彈窗；彈窗狀態放在 `Dialog` 外面（`Searches.page`、`Bookmarks.pane`、`Browser.outline`） |
| 檔案樹右鍵選單 | `TreeMenu`、`TreeTarget`、`TreeMenuMessage`、`with_tree_menu`、`tree_entries` | app `browser/sidebar/context.rs`；`TreeTarget` 是被右鍵的項目（`Blank` 是空白處）；所有選單由 `close_menus`（`browser/menu/`）一起關 |
| 新增檔案與資料夾 | `create_document`、`create_document_at`、`create_folder`、`document_name`、`folder_name`、`CreateError`、`NameError`；`CreateMessage`、`CreateForm`、`NewKind`、`Dialog::Create` | core 模組 `create/`、app 模組 `browser/create/`；名稱只檢查、不改寫 |
| 程式裡新增的資料夾 | `SidebarState.created`、`Folder::add_folders`、`vanished_folders`；`Created`、`watch_created`、`folder_created` | core `session/`、`library/tree.rs`；app `browser/sidebar/created.rs`；讓空資料夾出現在檔案樹 |
| 檔案樹作用中的項目 | `TreeItem`、`Chosen`、`Sidebar::chosen`、`Presses`、`tree_key`、`key_target` | app `browser/sidebar/chosen.rs`、`press.rs`；F2、Delete 的對象，新的選單或疊層要在 `key_target` 排除 |
| 重新命名（檔案樹） | `renamed_document`、`renamed_folder`；`RenameMessage`、`RenameForm`、`Stage`、`Dialog::Rename` | core 模組 `create/`、app 模組 `browser/rename/` |
| 資料夾改名 | `FolderPlan`、`plan_rename_folder`、`rename_folder`；`Relocation`、`carry_out` | core `graph/folder.rs`；app `browser/links/moving.rs`，`Relocation` 是文件或資料夾的改名計畫 |
| 刪除文件與資料夾 | `plan_delete`、`delete`、`DeletePlan`、`Contents`、`DeleteError`、`Recycle`、`RecycleError`、`recycle`；`DeleteMessage`、`DeleteForm`、`Dialog::Delete` | core 模組 `delete/`、app 模組 `browser/delete/`；一律進資源回收筒，測試用替身 |
| 執行期間暫停監看的資料夾 | `Browser.resting`、`is_resting` | app `browser/watching.rs`；資料夾改名、刪除時用 |
| 分頁右鍵選單 | `TabMenu`、`TabAction`、`TabMenuMessage`、`with_tab_menu`、`tab_entries` | app 模組 `browser/tab_menu/`；沿用 `browser/menu/` 的 `popup`，滑鼠位置由 `pointer.rs` 取得 |
| 左右對照（分割視窗） | `Split`（分割狀態）、`Half`（`Left`、`Right`）、`SplitMessage`、`Change`（會改變排版的動作）、`Layouts`（兩邊的量測）、`shown_tabs`、`is_shown`、`reflow`、`hold_places`、`enter_half`、`Message::On`、`TabAction::Beside`、`Browser.previous`（上一個看過的分頁） | app 模組 `browser/split/`；`Browser.active` 一直是焦點邊，`Message::On` 是指定分頁的訊息，會改變排版的動作走 `reflow` |
| 同一個檔案並排時的保護 | `twin`、`is_held_by_twin`、`waits_for_twin`、`update_twin`、`HELD_BY_TWIN` | app `browser/split/twin.rs`；一邊有未存修改時擋下另一邊的修改 |
| 左右對照的瀏覽狀態 | `SplitState`、`Session.split`、`Session::valid_split` | core `session/split.rs`；讀取一律用 `valid_split` |
| 關閉分頁 | `remove_tabs`、`request_close_tabs`、`close_keeping_drafts`、`Tab::holds_unsaved`、`Dialog::CloseTabs`、`Message::CloseTabs` | app `browser/closing.rs`；`remove_tabs` 只移除，一次關多個時走 `request_close_tabs` |
| 指向文件的 Markdown 連結 | `markdown_link`、`link_text` | core `graph/compose.rs`；`markdown_link` 給分頁右鍵選單的「複製成 Markdown 連結」；標題寫成連結文字一律用 `link_text`（跳脫，標題裡的 `>!…!<` 照原文） |
| 在檔案樹中顯示 | `SidebarMessage::Reveal`、`reveal_document` | app `browser/sidebar/reveal.rs`；展開並捲到該檔 |
| 網址列 Tab 補完 | `Completion`、`Round`（一輪補完）、`Query`、`Place`、`Candidate`、`Section`、`CompletionMessage`、`Dropdown`、`with_completion`、`sync_completion`、`enter_folder`、`address_base` | app 模組 `browser/completion/`；`Dropdown` 是開著時仍能打字的疊層清單；`address_base` 在 `navigation.rs`，和 Enter 共用；`enter_folder` 是在資料夾上按 Enter，開一輪不預選的補完 |
| 鍵盤來源的訊息 | `Message::Shortcut`、`Browser::shortcut` | `input::to_message` 把鍵盤與滑鼠側鍵訊息包成 `Message::Shortcut`；`Browser::shortcut`（`browser/dialog/mod.rs`）在彈窗開著時只放行 Esc 與開關設定的鍵 |
| 設定彈窗 | `Settings`、`Section`、`SettingsMessage`、`CacheSize` | app 模組 `browser/settings/`；關於在 `settings/about.rs`，快捷鍵一覽 `KEYS`（`Group`、`Shortcut`）在 `settings/keys.rs`，和 `docs/shortcuts.md` 一致，按鍵外框是 `theme::style::keycap` |
| 偏好設定 | `Preferences`、`RemoteImages`、`PreferenceStore`、`PreferenceError` | core 模組 `preferences/`；`PreferenceStore` 讀寫 `preferences.json`（網路圖片的載入方式與信任網域）。主題、字級倍率在 `session.json` |
| 介面語言、語言設定 | `Language`、`LanguageChoice`（`System`、`Fixed`）、`apply_saved_language` | core 模組 `language/`；app `browser/settings/store.rs`，啟動時先套用；存在 `Preferences` |
| 可換語言的錯誤 | `Localized`、`localized!`、`Shown`、`Reason`、`PathFault` | core 模組 `language/`；`localized!` 宣告英文與日文，欄位經 `Shown` 自動換語言；Windows 的錯誤說明維持原文；錯誤裡的 `source` 與 `Reason` 也要用 `localized` 取文字 |
| 介面訊息 | `messages!`、`Phrase`、`words`（匯入時的別名） | app 模組 `i18n/`；`Phrase` 是存起來的訊息或錯誤，顯示時才產生文字 |
| 並列的文字 | `List`、`Clauses`、`Details`、`Quoted` | app `i18n/list.rs`；依序是同類項目、並列的子句、沒有標點的並列資訊、加引號的名稱 |
| 共用訊息 | `Common`、`Blocked` | app `i18n/common.rs` |
| 標籤、資源回收筒的原因 | `TagProblem`、`FieldProblem`、`RecycleFault` | core `tags/problem.rs`、`delete/recycle/` |
| 寫進文件與檔名的文字 | `Wording` | core `organize/wording.rs`；跟著介面語言 |
| 因未存的變更而擋下的動作 | `links::moving::Change` | app `browser/links/moving.rs`；刪除、改名、移動。其他模組另有同名的 `Change` |
| 圖片載入失敗的原因、圖片位置上的文字 | `Failure`、`Caption`、`Waiting` | app `i18n/images.rs` |
| 批次結果的數量、整理的動作 | `batch::Count`、`organize_plan::Effect` | app 模組 `i18n/`；`organize_plan.rs` 是整理的確認、警告與結果（`Confirm`、`Warning`、`Outcome`） |
| 測試用語言 | `set_pseudo`、`assert_window_translated`、`assert_view_translated`、`assert_status_translated`、`assert_in_every_language`、`left_in_chinese` | 只在測試時編譯；新的畫面要加進 `browser/tests/language*.rs` 的走訪 |
| 版面檢查 | `layout_audit::problems`、`Fault`、`assert_fits` | app `browser/tests/layout_audit.rs`、`layout_screens.rs`；檢查三種語言在窄視窗有沒有截斷、超出、折行 |
| 介面字型與文件字型 | `ui_font`、`ui_bold_font`、`heading_font`、`document_font`、`DEFAULT_FONT`、`follow_language` | app `render/font/`；介面字型跟著語言換（日文用 Noto Sans JP、Noto Serif JP），文件內容一律用 `document_font`、`DEFAULT_FONT` |
| 信任網域的主機名稱 | `host_of`、`normalize_host`、`HostError` | core `preferences/host.rs`；信任一個網域也含子網域 |
| 書庫檔案樹 | `Folder`、`TreeDocument`、`document_tree` | core `library/tree.rs`；讀索引，不掃磁碟 |
| 檔案樹側欄 | `Sidebar`、`SidebarMessage`（`Shelf` 收合書庫根目錄、`Expand` 展開資料夾、`CollapseAll` 收起一個書庫的所有資料夾）、`SidebarState`；`Sidebar::follow`（目前文件換成另一份時展開）、`Sidebar::list`（收到檔案樹，補展開待展開的文件）、`pending`（待展開）、`Sidebar::reveal`（展開到某份文件） | app 模組 `browser/sidebar/`；`SidebarState` 在 core `session/` |
| 跨文件大綱（core） | `OutlineDocument`、`OutlineHeading`、`OutlineMatch`、`outline`、`filter_outline` | core `library/outline.rs`；讀索引 `anchors` 表（含層級、文字），不讀磁碟 |
| 大綱彈窗 | `Dialog::Outline`、`Browser.outline`、`OutlinePage`、`OutlineMessage`、`Listing`、`open_outline_dialog`、`OutlineDialogState`、`Session.outline_dialog`、`OutlineNode` | app 模組 `browser/outline/`，彈窗在 `outline/dialog.rs`；`OutlineDialogState` 在 core `session/`，serde alias 讀舊鍵 `outline`；入口是書庫與資料夾的右鍵選單 |
| 開到錨點（書籤、大綱共用） | `open_at_anchor` | app `browser/bookmarks/open.rs` |
| 批次操作的結果 | `BatchReport`、`Skipped`、`SkipReason` | core 模組 `batch/` |
| 批次增減標籤與歸檔 | `TagChange`、`apply_tags` | core 模組 `batch/`；單份規則沿用 `tags/` |
| 批次取代文字 | `find_matches`、`replace_text`、`preview_replace`、`apply_replace`、`Preview`、`ReplacePreview`、`Excerpt`、`ReplaceError` | core 模組 `batch/`；比對原文、frontmatter 不取代 |
| 搜尋彈窗的多選與批次列 | `Batch`、`BatchMessage`（`Merge` 開合併彈窗）、`BatchSelection`（`ordered` 依目前結果順序排）、`SelectedDocument`、`SearchMessage::Batch` | app 模組 `browser/batch/`；多選在 `search_page().batch.selection`，關掉彈窗也保留，可重用 |
| 渲染畫面的選取與位置 | `Selection`、`Spot`、`PieceKey`、`selection_lines` | app 模組 `render/select/`；`Spot` 是「區塊序號＋片段序號＋片段內位元組偏移」，`selection_lines`（`locate.rs`）是選取每一行在視窗中的位置 |
| 可選取的渲染文字、頁面選取面 | `Piece`、`Surface` | `Piece` 取代 `rich_text`，渲染層的文字一律用它（`inline::rich`／`inline::code`） |
| 複製選取的文字 | `Message::CopyKey` | app 模組 `browser/selection.rs` |
| 程式碼複製按鈕 | `render::Message::CopyCode`、`Page::piece_text`、`Page.copied`、`CopiedTimer`、`Message::CopyExpired`、`copy_button_id`、`Icon::Copy` | app `render/view/copy.rs`、`browser/copying.rs`；打勾只在最後按的那一塊，2 秒後消失 |
| 提示文字 | `theme::hint` | app `theme/mod.rs`；滑鼠停留提示的外框，`render/` 與 `browser/` 共用 |
| 含路徑、名稱或錯誤的文字 | `theme::user_text` | app `theme/mod.rs`；任何位置都能換行，這類文字不用 `text`，否則會伸到旁邊的元件 |
| Esc 的分層 | `Browser::escape`、`escape_from`、`Message::EscapeFrom` | app `browser/escape.rs`；順序見 `docs/shortcuts.md` |
| 全選整頁 | `Message::SelectAllKey`、`Page::whole_selection` | Ctrl+A；app 模組 `browser/selection.rs` |
| 選取面的手勢狀態 | `Gesture`、`Drag`、`Pending` | app 模組 `render/select/gesture.rs`；`Pending` 是等 `CLICK_DELAY`（200 ms）的單擊 |
| 表格元件與欄寬量測 | `Grid`、`Extent`、`Piece::extent` | app `render/view/grid/`、`render/select/geometry.rs` |
| 核取框 | `Document::toggled_task_mark`、`render::Message::ToggleTask`、`editor::Message::ToggleTask`、`ListItem::marker` | 切換規則在 core `document/task.rs`；`ListItem::marker` 是核取框在區塊原文中的位元組偏移，由 app 的渲染解析提供 |
| 標籤增減的結果、錯誤 | `Retagged`、`TagError` | core 模組 `tags/` |
| 標籤比對 | `tag_key`、`tag_matches` | core `library/metadata.rs`；`tag_key` 不分大小寫，`tag_matches` 含下層（`a` 符合 `a/b`） |
| 標籤列表 | `Tag`、`TagList`、`list_tags` | core 模組 `tags/`；`Tag` 是標籤名稱與文件數 |
| 標籤輸入的切分 | `split_tags` | core `tags/input.rs`；`"…"`、`「…」` 包住的是一個可以含空白的標籤 |
| 歸檔 | `archived`（`Metadata`、`IndexedDocument` 的欄位）、`set_archived`、`set_archived_in_file`、`include_archived`、`Library::archived_count` | frontmatter `archived: true` |
| 文件標籤列的 app 狀態與訊息 | `Tagging`、`TagMessage`；「+」的小視窗 `Picker`、`Choice`、`Offer`、`Offered`、`Anchored`、`sync_tag_picker` | app 模組 `browser/tagging/`；`Offer` 是清單要列的內容，`Anchored` 是記住打開位置的疊層元件 |
| 以新全文替換分頁文字（一個復原步驟） | `editor::Message::Retext` | app 模組 `editor/retext.rs` |
| 書籤 | `Bookmark`、`BookmarkList`、`BookmarkStore`、`BookmarkError` | core 模組 `bookmarks/` |
| 閱讀紀錄 | `Visit`、`VisitLog`、`VISIT_LIMIT` | core 模組 `bookmarks/` |
| 書籤與閱讀紀錄彈窗 | `Dialog::Bookmarks`、`Pane`、`Bookmarks`、`Bookmarks.pane`、`BookmarkMessage`、`open_bookmark_dialog` | app 模組 `browser/bookmarks/`，彈窗在 `bookmarks/dialog.rs`；`Bookmarks.pane` 是顯示哪個清單，不寫進 session；Ctrl+Shift+O 書籤、Ctrl+H 閱讀紀錄，都是開關 |
| 兩版比對、逐段合併 | `Diff`、`Segment`、`Same`、`Hunk`、`Version`、`Side`、`Merge`、`DiffError`；app 的 `Prompt::Compare`、`Compare`、`Choice::Compare`／`Pick`／`PickAll`／`Apply` | core 模組 `diff/`；app 模組 `conflict/compare/`、`browser/comparing.rs`。`Hunk` 是一段差異（連續不同的行），`Side` 是 `Mine`／`Theirs` |
| 文件中的連結（索引用） | `graph::Link`、`LinkKind`、`graph::links` | core 模組 `graph/`；和 `link/` 的 `Link`（連結解析）不同 |
| 以書庫根目錄解析的連結目標 | `LinkTarget::resolve_in` | `/` 開頭的連結以書庫根目錄為基準 |
| 反向連結 | `Backlink`、`backlinks` | |
| 斷鏈 | `BrokenLink`、`BrokenReason`、`broken_links`、`check`、`Page::set_broken`、`Colors.broken` | `check` 檢查目前的原文（含未存的編輯） |
| 斷鏈修復（core） | `BrokenTarget`、`RepairOptions`、`Candidates`、`DocumentCandidate`、`HeadingCandidate`、`Replacement`、`RepairPlan`、`RepairEdit`、`RepairReport`、`RepairError`、`Creation`、`Created`、`repair_options`、`plan_repair`、`repair`、`plan_creation`、`create_missing` | core `graph/repair/` |
| 修復彈窗（app） | `Dialog::Repair`、`RepairForm`、`RepairMessage`、`Stage`、`Review`、`Outcome`、`Browser::repair_entries`；滑鼠下的連結 `link_under` | app `browser/links/repair/`、`render/select/locate.rs` |
| 連結改寫 | `Rewrite`、`retarget`、`rebase` | `retarget` 改連到被移動文件的連結；`rebase` 改被移動文件自己的相對連結 |
| 移動文件（改名／移動） | `MovePlan`、`PlannedEdit`、`MoveReport`、`plan_move`、`execute`、`move_document`、`GraphError`；app 的 `RelocateMessage`、`Prompt::Move`、`Choice::Move` | |
| 移動紀錄 | `MoveRecord`、`find_move`、`moves_after`、`Library::record_move` | core `library/moves.rs`；`graph::execute` 搬檔前寫入 |
| 歷史中的路徑改成新路徑 | `History::relocate` | |
| 移動後跟到新路徑（app） | `moved_away`、`follow_moves`、`relocate_histories`、`relocate_bookmarks` | app `browser/links/follow.rs` |
| 連結關係的 app 狀態與訊息 | `Links`、`LinkMessage` | app 模組 `browser/links/` |
| 段落搬移、拆分、合併（core） | `Reorganization`、`FileChange`、`Role`、`Operation`、`Warning`、`OrganizeError`、`OrganizeReport`、`plan_move_blocks`、`plan_split`、`plan_merge`、`execute`；`OrganizeReport.kept`、`OrganizeReport.destroyed` | core 模組 `organize/`；`plan_*` 只算計畫不寫檔，確認後 `execute` 寫入；`kept` 是沒放進資源回收筒、留在原處的原檔，`destroyed` 是被系統直接刪除的 |
| 搬移的目標與位置、拆分與合併的選項 | `Target`、`Insertion`、`MergeOptions`、`SplitSection` | core `organize/`；`Insertion::AfterHeading(n)`／`SectionEnd(n)` 用「第幾個標題」指定，不用區塊序號 |
| 錨點對照表 | `AnchorMap`、`DocumentMap`、`Destination`、`Lookup`（`Unchanged`／`Moved`／`Unknown`） | core `organize/map.rs`；舊 (路徑, 錨點) → 新 (路徑, 錨點) |
| 標題、節的範圍、拆分檔名 | `section`、`enclosing_heading`、`heading_levels`、`default_split_level`、`split_sections`、`default_split_paths`、`file_name_for`、`unique_path` | core `organize/heading.rs`、`split.rs`、`names.rs` |
| 依錨點對照改寫歷史與書籤 | `History::remap`、`History::remap_staying`、`BookmarkList::remap` | `remap_staying` 給發動整理操作的分頁：目前這一頁的錨點被搬到別份文件時只清掉錨點、停在原文件 |
| 整理彈窗（app） | `Organize`（`Dialog::Organize`）、`OrganizeMessage`、`Message::Organize`、`Start`（`MergeFrom` 是搜尋多選的合併入口）、`Edit`、`MoveForm`、`SplitForm`、`MergeForm`、`Browser::organize_entries` | app 模組 `browser/organize/`；`organize_entries` 是「⋯」選單的三個項目 |
| 渲染畫面的右鍵選單 | `ContextArea`、`context_area`、`Browser::with_context_menu`、`Browser::context_entries`、`Organizer`（`context_open`、`close_context`）、`block_at`、`chosen_blocks`、`OrganizeMessage::ContextKey`、`Area`、`key_position`、`Organizer.on_editor`、`editor_covers` | app `browser/organize/area.rs`、`context.rs`、`place.rs`（用鍵盤開啟時的位置）；`block_at` 把右鍵的 y 換成滑鼠下的區塊，`chosen_blocks` 決定搬選取還是滑鼠下的區塊 |
| 頁面目前的選取 | `Page::selection` | app `render/select/page.rs` |

表中沒有的新概念，在工作日誌交接段提出，由協調者補進本表。

### 文字位置

- core 中所有文字位置都是**原始 UTF-8 文字的位元組偏移**（`usize`），範圍用 `SourceRange`，且必須落在字元邊界上。
- 字元數、字素、顯示寬度的換算只在 UI 層做。
- 不可用任意位元組位置切字串；需要時用 `char_indices`、`is_char_boundary`。

### 模組

- 每個功能區一個目錄、以 `mod.rs` 為入口（例如 `document/mod.rs`），與計畫中的模組負責範圍一一對應。
- 預設 `pub(crate)`；只有其他 crate 需要的項目才 `pub`，並從模組入口重新匯出。
- core 的 `pub` 項目都要有文件註解（`missing_docs` 會檢查）。
- `use` 分三組、組間空一行：`std` → 外部 crate → `crate`／`super`。

### 錯誤處理

- core：每個模組定義自己的錯誤型別（`thiserror`），不用 `anyhow`。
- app、mcp：可用 `anyhow` 串接；錯誤最終要以中文訊息呈現給使用者或 MCP 呼叫端。
- 非測試程式不用 `unwrap`。不變量保證不會失敗時用 `expect("說明為何不會失敗")`。
- 使用者的檔案內容、路徑、外部修改都視為不可信輸入：不可 panic，回傳錯誤。

### 架構慣例

- core 是同步 API，不依賴任何 async runtime。app 用 iced 的 `Task` 包裝耗時工作；mcp 用 `spawn_blocking` 呼叫 core。
- app 採 iced 的 Elm 架構：每個功能區有自己的 `State` 與 `Message`；`view` 不含邏輯，`update` 只轉呼叫 core。
- 路徑一律用 `Path`／`PathBuf`，不轉成 `String` 傳遞；顯示時用 `.display()`。
- 記錄用 `tracing`，不用 `println!`。

### 依賴

- 新依賴加在根目錄 `[workspace.dependencies]`，各 crate 以 `xxx.workspace = true` 引用。
- 只開需要的 features（`default-features = false` 優先）。
- 新增依賴時，在工作日誌寫明用途與選擇理由。

### 測試

- 單元測試放同檔 `#[cfg(test)] mod tests`，檔案過大時移到同目錄 `tests.rs`；跨模組或讀檔的測試放 `crates/<crate>/tests/`。
- 測試範例檔放 `crates/<crate>/tests/fixtures/`。git 與編輯器都不會轉換其中檔案，可放 CRLF、BOM、結尾無換行等案例。
- 測試函式名稱用英文描述行為，例如 `preserves_crlf_line_endings`。
- core 的每個公開行為都要有測試；UI 以手動驗證為主，驗證結果寫在工作日誌。

## Git

- 主分支：`master`。
- WP 分支：`wp/<id>-<slug>`，例如 `wp/1-document-model`。
- commit 訊息以 WP 開頭，例如 `[WP1] 區塊切分支援巢狀清單`。
