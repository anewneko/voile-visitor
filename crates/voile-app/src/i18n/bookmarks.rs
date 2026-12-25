use super::{Phrase, counted, messages};

messages! {
    pub(crate) enum Title {
        Bookmarks => { zh: "書籤", en: "Bookmarks", ja: "ブックマーク" },
        Visits => { zh: "閱讀紀錄", en: "Reading history", ja: "閲覧履歴" },
    }

    pub(crate) enum Button {
        AddTip => {
            zh: "把這份文件加入書籤，記下目前的章節（Ctrl+D）",
            en: "Bookmark this document at the current section (Ctrl+D)",
            ja: "このドキュメントを現在のセクションでブックマークに追加（Ctrl+D）",
        },
        RemoveTip => {
            zh: "移除這份文件的書籤（Ctrl+D）",
            en: "Remove the bookmark for this document (Ctrl+D)",
            ja: "このドキュメントのブックマークを削除（Ctrl+D）",
        },
    }

    pub(crate) enum Page {
        Filter => {
            zh: "篩選：名稱、章節或路徑…",
            en: "Filter by name, section, or path…",
            ja: "名前、セクション、パスで絞り込み…",
        },
        NoBookmarks => {
            zh: "還沒有書籤。在文件頁面按工具列的書籤圖示（Ctrl+D）加入；加入時會記下畫面頂端所\
                 在的章節，開啟時跳到那裡。",
            en: "There are no bookmarks yet. To add one, press the bookmark icon in the toolbar \
                 while viewing a document (Ctrl+D). The bookmark remembers the section at the \
                 top of the screen and opens there.",
            ja: "ブックマークはまだありません。ドキュメントを表示して、ツールバーのブックマーク\
                 のアイコン（Ctrl+D）を押すと追加できます。画面の一番上にあるセクションを記録\
                 し、開くとそこに移動します。",
        },
        NoVisits => {
            zh: "還沒有閱讀紀錄。開啟的文件會依時間記在這裡（每份文件一筆，最多 500 份）。",
            en: "There is no reading history yet. Documents you open are listed here, most recent \
                 first, with one entry per document and up to 500 entries.",
            ja: "閲覧履歴はまだありません。開いたドキュメントが新しい順にここに記録されます\
                 （1 つのドキュメントにつき 1 件、最大 500 件）。",
        },
        Missing => {
            zh: "失效：找不到檔案（可能已被刪除，或在書庫外、用其他程式移動）",
            en: "Unavailable: The file wasn't found. It may have been deleted, or moved outside \
                 the library or by another app.",
            ja: "無効：ファイルが見つかりません。削除されたか、ライブラリの外や別のアプリで移動\
                 された可能性があります。",
        },
        RemoveMissing { count: usize } => {
            zh: "移除失效的書籤（{count} 個）",
            en: "Remove {bookmarks}"
                with (bookmarks = counted(count, "unavailable bookmark", "unavailable bookmarks")),
            ja: "無効なブックマークを削除（{count} 件）",
        },
        RemoveBookmarkTip => {
            zh: "移除這個書籤",
            en: "Remove this bookmark",
            ja: "このブックマークを削除",
        },
        RemoveVisitTip => { zh: "刪除這筆紀錄", en: "Delete this entry", ja: "この履歴を削除" },
        ClearVisits => { zh: "清除閱讀紀錄…", en: "Clear reading history…", ja: "閲覧履歴を消去…" },
        ClearQuestion => {
            zh: "確定要清除全部的閱讀紀錄嗎？",
            en: "Clear all reading history?",
            ja: "閲覧履歴をすべて消去しますか？",
        },
        Clear => { zh: "清除", en: "Clear", ja: "消去" },
    }

    pub(crate) enum Count {
        AllBookmarks { total: usize } => {
            zh: "共 {total} 個書籤",
            en: "{bookmarks}" with (bookmarks = counted(total, "bookmark", "bookmarks")),
            ja: "ブックマーク {total} 件",
        },
        NoBookmarkFound { filter: String, total: usize } => {
            zh: "沒有符合「{filter}」的項目（共 {total} 個書籤）",
            en: "Nothing matches \"{filter}\" ({bookmarks} in total)"
                with (bookmarks = counted(total, "bookmark", "bookmarks")),
            ja: "「{filter}」に一致する項目はありません（ブックマーク 全 {total} 件）",
        },
        BookmarksFound { shown: usize, total: usize } => {
            zh: "符合 {shown} 個書籤（共 {total} 個書籤）",
            en: "Showing {shown} of {bookmarks}"
                with (bookmarks = counted(total, "bookmark", "bookmarks")),
            ja: "ブックマーク {total} 件中 {shown} 件が一致",
        },
        AllVisits { total: usize } => {
            zh: "共 {total} 份文件",
            en: "{documents}" with (documents = counted(total, "document", "documents")),
            ja: "ドキュメント {total} 件",
        },
        NoVisitFound { filter: String, total: usize } => {
            zh: "沒有符合「{filter}」的項目（共 {total} 份文件）",
            en: "Nothing matches \"{filter}\" ({documents} in total)"
                with (documents = counted(total, "document", "documents")),
            ja: "「{filter}」に一致する項目はありません（ドキュメント 全 {total} 件）",
        },
        VisitsFound { shown: usize, total: usize } => {
            zh: "符合 {shown} 份文件（共 {total} 份文件）",
            en: "Showing {shown} of {documents}"
                with (documents = counted(total, "document", "documents")),
            ja: "ドキュメント {total} 件中 {shown} 件が一致",
        },
    }

    pub(crate) enum Ago {
        Now => { zh: "剛剛", en: "Just now", ja: "たった今" },
        Minutes { count: u64 } => {
            zh: "{count} 分鐘前",
            en: "{time} ago" with (time = counted(count, "minute", "minutes")),
            ja: "{count} 分前",
        },
        Hours { count: u64 } => {
            zh: "{count} 小時前",
            en: "{time} ago" with (time = counted(count, "hour", "hours")),
            ja: "{count} 時間前",
        },
        Days { count: u64 } => {
            zh: "{count} 天前",
            en: "{time} ago" with (time = counted(count, "day", "days")),
            ja: "{count} 日前",
        },
        Months { count: u64 } => {
            zh: "{count} 個月前",
            en: "{time} ago" with (time = counted(count, "month", "months")),
            ja: "{count} か月前",
        },
        Years { count: u64 } => {
            zh: "{count} 年前",
            en: "{time} ago" with (time = counted(count, "year", "years")),
            ja: "{count} 年前",
        },
    }

    pub(crate) enum Added {
        Now => { zh: "剛剛加入", en: "Added just now", ja: "たった今追加" },
        Minutes { count: u64 } => {
            zh: "{count} 分鐘前加入",
            en: "Added {time} ago" with (time = counted(count, "minute", "minutes")),
            ja: "{count} 分前に追加",
        },
        Hours { count: u64 } => {
            zh: "{count} 小時前加入",
            en: "Added {time} ago" with (time = counted(count, "hour", "hours")),
            ja: "{count} 時間前に追加",
        },
        Days { count: u64 } => {
            zh: "{count} 天前加入",
            en: "Added {time} ago" with (time = counted(count, "day", "days")),
            ja: "{count} 日前に追加",
        },
        Months { count: u64 } => {
            zh: "{count} 個月前加入",
            en: "Added {time} ago" with (time = counted(count, "month", "months")),
            ja: "{count} か月前に追加",
        },
        Years { count: u64 } => {
            zh: "{count} 年前加入",
            en: "Added {time} ago" with (time = counted(count, "year", "years")),
            ja: "{count} 年前に追加",
        },
    }

    pub(crate) enum Notice {
        Added { name: String } => {
            zh: "已加入書籤：{name}",
            en: "The bookmark was added: {name}",
            ja: "ブックマークに追加しました：{name}",
        },
        Removed { name: String } => {
            zh: "已移除書籤：{name}",
            en: "The bookmark was removed: {name}",
            ja: "ブックマークから削除しました：{name}",
        },
        CannotAdd => {
            zh: "這份文件沒有開啟，無法加入書籤",
            en: "This document isn't open, so it can't be bookmarked",
            ja: "このドキュメントは開かれていないため、ブックマークに追加できません",
        },
        VisitsCleared => {
            zh: "已清除閱讀紀錄",
            en: "The reading history was cleared",
            ja: "閲覧履歴を消去しました",
        },
        BookmarksNotSaved { error: Phrase } => {
            zh: "無法寫入書籤：{error}",
            en: "Couldn't save the bookmarks: {error}",
            ja: "ブックマークを保存できませんでした：{error}",
        },
        VisitsNotSaved { error: Phrase } => {
            zh: "無法寫入閱讀紀錄：{error}",
            en: "Couldn't save the reading history: {error}",
            ja: "閲覧履歴を保存できませんでした：{error}",
        },
    }

    pub(crate) enum Problem {
        BookmarksCorrupt { path: String } => {
            zh: "書籤檔已損毀，已改名為 {path} 保留，並從空白開始。",
            en: "The bookmarks file was corrupted. It was kept as {path}, and the list started \
                 empty.",
            ja: "ブックマークのファイルが破損しています。{path} に名前を変更して残し、空の状態か\
                 ら始めます。",
        },
        BookmarksUnreadable { error: Phrase } => {
            zh: "書籤無法讀取，這次不會寫入書籤：{error}",
            en: "Couldn't read the bookmarks, so changes won't be saved this time: {error}",
            ja: "ブックマークを読み取れないため、今回は変更を保存しません：{error}",
        },
        VisitsCorrupt { path: String } => {
            zh: "閱讀紀錄檔已損毀，已改名為 {path} 保留，並從空白開始。",
            en: "The reading history file was corrupted. It was kept as {path}, and the list \
                 started empty.",
            ja: "閲覧履歴のファイルが破損しています。{path} に名前を変更して残し、空の状態から始\
                 めます。",
        },
        VisitsUnreadable { error: Phrase } => {
            zh: "閱讀紀錄無法讀取，這次不會寫入閱讀紀錄：{error}",
            en: "Couldn't read the reading history, so changes won't be saved this time: {error}",
            ja: "閲覧履歴を読み取れないため、今回は変更を保存しません：{error}",
        },
        Both { bookmarks: Phrase, visits: Phrase } => {
            zh: "{bookmarks}\n{visits}",
            en: "{bookmarks}\n{visits}",
            ja: "{bookmarks}\n{visits}",
        },
    }
}
