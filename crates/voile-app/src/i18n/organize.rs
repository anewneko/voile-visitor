use super::{counted, messages};

messages! {
    pub(crate) enum Menu {
        MoveSelection => {
            zh: "搬移選取的段落…",
            en: "Move selected blocks…",
            ja: "選択したブロックを移動…",
        },
        MoveBlock => { zh: "搬移這個段落…", en: "Move this block…", ja: "このブロックを移動…" },
        MoveSection => {
            zh: "搬移這一節…",
            en: "Move this section…",
            ja: "このセクションを移動…",
        },
        Split => {
            zh: "拆分這份文件…",
            en: "Split this document…",
            ja: "このドキュメントを分割…",
        },
        Merge => {
            zh: "把其他文件合併到這裡…",
            en: "Merge other documents into this one…",
            ja: "他のドキュメントをここに結合…",
        },
    }

    pub(crate) enum Refusal {
        NoDocument => {
            zh: "沒有開啟的文件可以整理",
            en: "There is no open document to organize",
            ja: "整理できるドキュメントが開かれていません",
        },
        NotInLibrary => {
            zh: "只有書庫內的文件可以搬移段落、拆分或合併（按「⋯」→「書庫」新增書庫）",
            en: "You can move blocks, split, or merge only for documents in a library. Add a \
                 library from \"Library\" in the \"⋯\" menu.",
            ja: "ブロックの移動、分割、結合ができるのは、ライブラリ内のドキュメントだけです。ライブラリは\
                 「⋯」メニューの「ライブラリ」から追加してください。",
        },
        PromptOpen => {
            zh: "請先處理分頁上的詢問卡片",
            en: "Respond to the prompt in the tab first",
            ja: "先にタブの確認メッセージに答えてください",
        },
        Editing => {
            zh: "請先離開編輯（按 Esc），再搬移、拆分或合併",
            en: "Press Esc to stop editing before moving, splitting, or merging",
            ja: "Esc を押して編集を終えてから、移動、分割、結合をしてください",
        },
        Source => {
            zh: "請先從原始文字切回編輯或鎖定，再搬移、拆分或合併",
            en: "Switch from Source to Edit or Locked before moving, splitting, or merging",
            ja: "ソースから「編集」か「ロック」に切り替えてから、移動、分割、結合をしてください",
        },
        NoSelection => {
            zh: "請先選取要搬移的段落",
            en: "Select the blocks to move first",
            ja: "先に移動するブロックを選択してください",
        },
        NoHeadings => {
            zh: "這份文件沒有標題，無法拆分",
            en: "This document has no headings, so it can't be split",
            ja: "このドキュメントには見出しがないため、分割できません",
        },
        TooFew => {
            zh: "請至少選 2 份文件再合併",
            en: "Select at least 2 documents to merge",
            ja: "結合するドキュメントを 2 件以上選択してください",
        },
        OtherLibrary => {
            zh: "只能合併同一個書庫內的文件",
            en: "Only documents in the same library can be merged",
            ja: "結合できるのは、同じライブラリ内のドキュメントだけです",
        },
        Held { path: String } => {
            zh: "{path} 有未存的變更或草稿，請先儲存或捨棄後再操作",
            en: "{path} has unsaved changes or a draft. Save or discard them before continuing.",
            ja: "{path} に未保存の変更または下書きがあります。保存または破棄してから操作してください。",
        },
    }

    pub(crate) enum Organize {
        Moving => { zh: "搬移段落", en: "Move blocks", ja: "ブロックを移動" },
        Splitting => { zh: "拆分文件", en: "Split document", ja: "ドキュメントを分割" },
        Merging => { zh: "合併文件", en: "Merge documents", ja: "ドキュメントを結合" },
        Planning => {
            zh: "正在計算會改動的檔案與連結…",
            en: "Checking which files and links will change…",
            ja: "変更されるファイルとリンクを確認中…",
        },
        Running => { zh: "正在寫入…", en: "Writing…", ja: "書き込み中…" },
        Unfinished => {
            zh: "已完成，但有些項目沒有處理完：",
            en: "Finished, but some items couldn't be completed:",
            ja: "完了しましたが、処理できなかった項目があります：",
        },
        Failed => { zh: "無法進行", en: "Can't continue", ja: "実行できません" },
        Close => { zh: "關閉", en: "Close", ja: "閉じる" },
        Back => { zh: "返回", en: "Back", ja: "戻る" },
        Next => { zh: "下一步", en: "Next", ja: "次へ" },
        Filter => {
            zh: "篩選：標題或路徑…",
            en: "Filter by title or path…",
            ja: "タイトルやパスで絞り込み…",
        },
        NothingFound => {
            zh: "沒有符合的文件",
            en: "No matching documents",
            ja: "一致するドキュメントはありません",
        },
    }

    pub(crate) enum Move {
        Scope => { zh: "要搬的範圍", en: "What to move", ja: "移動する範囲" },
        Selection { blocks: usize } => {
            zh: "選取的 {blocks} 個區塊",
            en: "Selection ({selected})" with (selected = counted(blocks, "block", "blocks")),
            ja: "選択した {blocks} 個のブロック",
        },
        Section { title: String, blocks: usize } => {
            zh: "整節「{title}」（{blocks} 個區塊）",
            en: "Entire section \"{title}\" ({size})"
                with (size = counted(blocks, "block", "blocks")),
            ja: "セクション「{title}」全体（{blocks} 個のブロック）",
        },
        Target => { zh: "搬到哪裡", en: "Move to", ja: "移動先" },
        ExistingDocument => {
            zh: "書庫內的文件",
            en: "Document in the library",
            ja: "ライブラリ内のドキュメント",
        },
        NewDocument => { zh: "新文件…", en: "New document…", ja: "新しいドキュメント…" },
        NewPath => {
            zh: "新文件的路徑（相對於書庫根目錄）",
            en: "Path of the new document (relative to the library's root folder)",
            ja: "新しいドキュメントのパス（ライブラリのルートフォルダーからの相対パス）",
        },
        NewPathInput => {
            zh: "資料夾/檔名.md",
            en: "folder/file name.md",
            ja: "フォルダー/ファイル名.md",
        },
        AtStart => { zh: "文件開頭", en: "Start of the document", ja: "ドキュメントの先頭" },
        AtEnd => { zh: "文件結尾", en: "End of the document", ja: "ドキュメントの末尾" },
        AfterHeading { indent: String, title: String } => {
            zh: "{indent}「{title}」之後",
            en: "{indent}After \"{title}\"",
            ja: "{indent}「{title}」の直後",
        },
        SectionEnd { indent: String, title: String } => {
            zh: "{indent}「{title}」這一節的最後",
            en: "{indent}End of the section \"{title}\"",
            ja: "{indent}セクション「{title}」の末尾",
        },
    }

    pub(crate) enum Split {
        Level => {
            zh: "依哪一層標題拆分",
            en: "Heading level to split at",
            ja: "分割する見出しのレベル",
        },
        ByLevel { level: u8, sections: usize } => {
            zh: "依 {level} 級標題（{sections} 節）",
            en: "Level {level} ({count})" with (count = counted(sections, "section", "sections")),
            ja: "レベル {level}（{sections} 個のセクション）",
        },
        NewDocuments => { zh: "新文件", en: "New documents", ja: "新しいドキュメント" },
        Folder { path: String } => {
            zh: "放在 {path}",
            en: "Location: {path}",
            ja: "場所：{path}",
        },
        Name => { zh: "檔名", en: "File name", ja: "ファイル名" },
        Note => {
            zh: "原檔保留前言，被拆走的各節換成連到新文件的清單。",
            en: "The original file keeps its introduction. The sections that are split off are \
                 replaced with a list of links to the new documents.",
            ja: "元のファイルには前書きが残り、分割したセクションは新しいドキュメントへのリンクの一覧に\
                 置き換わります。",
        },
    }

    pub(crate) enum Merge {
        Order => { zh: "合併的順序", en: "Merge order", ja: "結合の順序" },
        FirstRow { number: usize, title: String, place: String } => {
            zh: "{number}. {title}　{place}（合併到這份）",
            en: "{number}. {title} · {place} (merge into this one)",
            ja: "{number}. {title}　{place}（ここに結合）",
        },
        Row { number: usize, title: String, place: String } => {
            zh: "{number}. {title}　{place}",
            en: "{number}. {title} · {place}",
            ja: "{number}. {title}　{place}",
        },
        MoveUp => { zh: "往上移", en: "Move up", ja: "上へ移動" },
        MoveDown => { zh: "往下移", en: "Move down", ja: "下へ移動" },
        LeaveOut => {
            zh: "不合併這份文件",
            en: "Don't merge this document",
            ja: "このドキュメントは結合しない",
        },
        Add => {
            zh: "加入其他文件（點一下加到最後）",
            en: "Add other documents (click one to add it to the end)",
            ja: "他のドキュメントを追加（クリックすると末尾に追加）",
        },
        Demote => {
            zh: "被併入文件的標題層級各下移一層",
            en: "Move the headings of the documents being merged in down one level",
            ja: "取り込むドキュメントの見出しのレベルを 1 つずつ下げる",
        },
        Redirect => {
            zh: "保留被併入的原檔，內容換成一行連到新位置的轉址（不勾則把原檔移到資源回收筒）",
            en: "Keep the original files that are merged in, and replace their content with a \
                 one-line redirect to the new location (if not selected, the original files are \
                 moved to the Recycle Bin)",
            ja: "取り込んだ元のファイルを残し、内容を新しい場所への 1 行のリダイレクトに置き換える\
                 （選択しない場合、元のファイルはごみ箱に移動します）",
        },
    }
}
