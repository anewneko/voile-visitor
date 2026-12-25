use super::{Phrase, counted, messages};

messages! {
    pub(crate) enum AccessMark {
        Label => { zh: "AI", en: "AI", ja: "AI" },
        ReadOnlyTip => {
            zh: "AI 可以經 MCP 讀取這個書庫，不能修改",
            en: "AI can read this library through MCP but not modify it",
            ja: "AI は MCP でこのライブラリを読み取れますが、変更はできません",
        },
        EditableTip => {
            zh: "AI 可以經 MCP 讀取和修改這個書庫",
            en: "AI can read and modify this library through MCP",
            ja: "AI は MCP でこのライブラリを読み取り、変更できます",
        },
    }

    pub(crate) enum AccessSwitch {
        Label => { zh: "AI 權限", en: "AI access", ja: "AI の権限" },
        HiddenTip => {
            zh: "AI 透過 MCP 查不到這個書庫",
            en: "AI can't find this library through MCP",
            ja: "AI は MCP でこのライブラリを見つけられません",
        },
        ReadOnlyTip => {
            zh: "AI 可以搜尋和讀取，不能修改",
            en: "AI can search and read but not modify",
            ja: "AI は検索と読み取りができますが、変更はできません",
        },
        EditableTip => {
            zh: "AI 可以讀取，也可以修改內文、新增文件、貼標籤、移動和歸檔",
            en: "AI can read, edit text, create documents, add tags, move, and archive",
            ja: "AI は読み取りのほか、本文の編集、ドキュメントの作成、タグ付け、移動、アーカイブ\
                 ができます",
        },
        Note => {
            zh: "「AI 權限」決定 AI 透過 MCP 能對書庫做什麼，改了立即生效，不影響你自己的操作。\
                 它只管 MCP：AI 如果能直接開啟資料夾裡的檔案，仍然讀得到、改得了。",
            en: "\"AI access\" controls what AI can do with a library through MCP. Changes take \
                 effect right away and don't affect what you can do. It covers MCP only: AI \
                 that can open files in the folder directly can still read and modify them.",
            ja: "「AI の権限」は、AI が MCP でライブラリに対してできることを決めます。変更はすぐ\
                 に反映され、自分の操作には影響しません。対象は MCP だけです。フォルダー内のファ\
                 イルを直接開ける AI は、読み取りも変更もできます。",
        },
    }

    pub(crate) enum Page {
        Intro => {
            zh: "新增書庫後，會掃描資料夾中所有的 Markdown 文件（.md、.markdown）並建立索引，供\
                 搜尋、標籤等功能使用。不會搬動或改寫原檔；資料夾內的變動會自動反映。",
            en: "When you add a library, all Markdown documents in the folder (.md, .markdown) \
                 are scanned and indexed for search, tags, and other features. Your files \
                 aren't moved or rewritten, and changes in the folder are picked up \
                 automatically.",
            ja: "ライブラリを追加すると、フォルダー内のすべての Markdown ドキュメント（.md、\
                 .markdown）をスキャンし、検索やタグなどに使うインデックスを作成します。元のファ\
                 イルは移動も書き換えもしません。フォルダー内の変更は自動的に反映されます。",
        },
        Rules => {
            zh: "以「.」開頭的檔案與資料夾、node_modules 不收錄；不跟進捷徑（符號連結）。彼此包\
                 含的資料夾不能同時新增為書庫。",
            en: "Files and folders that start with \".\", and node_modules, aren't included. \
                 Symbolic links aren't followed. Folders that contain one another can't both be \
                 added as libraries.",
            ja: "「.」で始まるファイルとフォルダー、node_modules は対象外です。シンボリックリン\
                 クはたどりません。一方がもう一方を含むフォルダーを、両方ともライブラリに追加す\
                 ることはできません。",
        },
        Empty => {
            zh: "還沒有書庫。按「新增書庫…」選一個資料夾。",
            en: "There are no libraries yet. Press \"Add library…\" and choose a folder.",
            ja: "ライブラリはまだありません。「ライブラリを追加…」を押してフォルダーを選んでくだ\
                 さい。",
        },
        Add => { zh: "新增書庫…", en: "Add library…", ja: "ライブラリを追加…" },
        SearchInput => { zh: "搜尋書庫…", en: "Search libraries…", ja: "ライブラリを検索…" },
        Search => { zh: "搜尋", en: "Search", ja: "検索" },
        Rescan => { zh: "重新掃描", en: "Rescan", ja: "再スキャン" },
        RescanTip => {
            zh: "清空這個書庫的索引後重新讀取所有文件（索引有問題時也用這個修復）",
            en: "Clears the index of this library and reads all documents again. Use this to \
                 repair the index too.",
            ja: "このライブラリのインデックスを消去し、すべてのドキュメントを読み込み直します。\
                 インデックスに問題があるときの修復にも使えます。",
        },
        Remove => { zh: "移除", en: "Remove", ja: "登録を解除" },
        RemoveTip => {
            zh: "從書庫清單移除並刪除索引；資料夾內的檔案不受影響",
            en: "Removes the library from the list and deletes its index. Files in the folder \
                 aren't affected.",
            ja: "ライブラリの一覧から外し、インデックスを削除します。フォルダー内のファイルには\
                 影響しません。",
        },
        FolderPicker => {
            zh: "選擇要新增為書庫的資料夾",
            en: "Choose a folder to add as a library",
            ja: "ライブラリに追加するフォルダーを選択",
        },
    }

    pub(crate) enum Summary {
        Title => { zh: "書庫", en: "Library", ja: "ライブラリ" },
        Empty => {
            zh: "還沒有書庫。新增書庫後，其中的文件會建立索引。",
            en: "There are no libraries yet. When you add one, its documents are indexed.",
            ja: "ライブラリはまだありません。追加すると、中のドキュメントのインデックスが作成さ\
                 れます。",
        },
        Manage => { zh: "管理書庫…", en: "Manage libraries…", ja: "ライブラリを管理…" },
    }

    pub(crate) enum Count {
        Documents { count: usize } => {
            zh: "文件 {count} 份",
            en: "{documents}" with (documents = counted(count, "document", "documents")),
            ja: "ドキュメント {count} 件",
        },
        WithArchived { count: usize, archived: usize } => {
            zh: "文件 {count} 份（已歸檔 {archived} 份）",
            en: "{documents} ({archived} archived)"
                with (documents = counted(count, "document", "documents")),
            ja: "ドキュメント {count} 件（アーカイブ済み {archived} 件）",
        },
        Unknown => {
            zh: "文件數尚未得知",
            en: "Number of documents not known yet",
            ja: "ドキュメント数はまだ不明",
        },
    }

    pub(crate) enum State {
        Opening => { zh: "準備中…", en: "Preparing…", ja: "準備中…" },
        Scanning { done: usize, total: usize } => {
            zh: "掃描中 {done}／{total}",
            en: "Scanning {done}/{total}",
            ja: "スキャン中 {done}／{total}",
        },
        Ready => { zh: "已就緒", en: "Ready", ja: "準備完了" },
        Unavailable => { zh: "無法存取", en: "Can't be accessed", ja: "アクセスできません" },
        UnavailableBecause { error: Phrase } => {
            zh: "無法存取（保留上次的索引）：{error}",
            en: "Can't be accessed, so the last index was kept: {error}",
            ja: "アクセスできないため、前回のインデックスを残しています：{error}",
        },
        Failed => {
            zh: "無法建立索引",
            en: "Couldn't create the index",
            ja: "インデックスを作成できませんでした",
        },
        FailedBecause { error: Phrase } => {
            zh: "無法建立索引：{error}",
            en: "Couldn't create the index: {error}",
            ja: "インデックスを作成できませんでした：{error}",
        },
    }

    pub(crate) enum Removal {
        Title => { zh: "移除書庫", en: "Remove library", ja: "ライブラリの登録を解除" },
        Question { name: String } => {
            zh: "要移除書庫「{name}」嗎？",
            en: "Remove the library \"{name}\"?",
            ja: "ライブラリ「{name}」の登録を解除しますか？",
        },
        Note => {
            zh: "只從書庫清單移除並刪除索引，資料夾裡的檔案不受影響。",
            en: "This only removes the library from the list and deletes its index. Files in \
                 the folder aren't affected.",
            ja: "ライブラリの一覧から外し、インデックスを削除するだけです。フォルダー内のファイ\
                 ルには影響しません。",
        },
    }

    pub(crate) enum Notice {
        ListUnreadable { error: Phrase } => {
            zh: "書庫清單無法讀取：{error}",
            en: "Couldn't read the library list: {error}",
            ja: "ライブラリの一覧を読み取れませんでした：{error}",
        },
        Added { name: String } => {
            zh: "已新增書庫「{name}」，開始掃描",
            en: "The library \"{name}\" was added and is being scanned",
            ja: "ライブラリ「{name}」を追加し、スキャンを開始しました",
        },
        NotAdded { error: Phrase } => {
            zh: "無法新增書庫：{error}",
            en: "Couldn't add the library: {error}",
            ja: "ライブラリを追加できませんでした：{error}",
        },
        Rescanning { name: String } => {
            zh: "開始重新掃描書庫「{name}」",
            en: "Rescanning the library \"{name}\"",
            ja: "ライブラリ「{name}」の再スキャンを開始しました",
        },
        Removed { name: String } => {
            zh: "已移除書庫「{name}」（資料夾內的檔案不受影響）",
            en: "The library \"{name}\" was removed. Files in the folder weren't affected.",
            ja: "ライブラリ「{name}」の登録を解除しました。フォルダー内のファイルには影響しませ\
                 ん。",
        },
        NotRemoved { error: Phrase } => {
            zh: "無法移除書庫：{error}",
            en: "Couldn't remove the library: {error}",
            ja: "ライブラリの登録を解除できませんでした：{error}",
        },
        IndexRebuilt { name: String } => {
            zh: "書庫「{name}」的索引已損毀，已重新建立",
            en: "The index of the library \"{name}\" was corrupted and has been rebuilt",
            ja: "ライブラリ「{name}」のインデックスが破損していたため、作成し直しました",
        },
        IndexFailed { name: String, error: Phrase } => {
            zh: "書庫「{name}」無法建立索引：{error}",
            en: "Couldn't create the index of the library \"{name}\": {error}",
            ja: "ライブラリ「{name}」のインデックスを作成できませんでした：{error}",
        },
        AccessChanged { name: String, access: Phrase } => {
            zh: "書庫「{name}」的 AI 權限是「{access}」",
            en: "AI access for the library \"{name}\" is now \"{access}\"",
            ja: "ライブラリ「{name}」の AI の権限を「{access}」にしました",
        },
        AccessGone => {
            zh: "這個書庫已經不在清單中，沒有變更 AI 權限",
            en: "This library is no longer in the list, so AI access wasn't changed",
            ja: "このライブラリはもう一覧にないため、AI の権限は変更していません",
        },
        AccessNotChanged { error: Phrase } => {
            zh: "無法變更 AI 權限，維持原本的設定：{error}",
            en: "Couldn't change AI access, so the previous setting was kept: {error}",
            ja: "AI の権限を変更できないため、元の設定のままです：{error}",
        },
    }
}
