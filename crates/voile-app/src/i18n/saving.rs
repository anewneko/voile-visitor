use super::{Phrase, counted, messages};

messages! {
    pub(crate) enum Closing {
        Title => { zh: "關閉分頁", en: "Close tabs", ja: "タブを閉じる" },
        Question { count: usize } => {
            zh: "要關閉 {count} 個分頁嗎？",
            en: "Close {tabs}?" with (tabs = counted(count, "tab", "tabs")),
            ja: "{count} 個のタブを閉じますか？",
        },
        Unsaved { count: usize } => {
            zh: "{count} 個分頁有未存的變更，草稿會保留，重開檔案時會還原。",
            en: if one(count) "1 tab has unsaved changes. The draft will be kept and restored \
                 when you reopen the file."
                else "{count} tabs have unsaved changes. The drafts will be kept and restored \
                 when you reopen the files.",
            ja: "{count} 個のタブに未保存の変更があります。下書きを残し、ファイルを開き直したときに\
                 復元します。",
        },
        Close => { zh: "關閉", en: "Close", ja: "閉じる" },
        Cancel => { zh: "取消", en: "Cancel", ja: "キャンセル" },
    }

    pub(crate) enum Draft {
        NoFolder => {
            zh: "找不到應用程式設定目錄，無法寫入草稿",
            en: "The app's settings folder wasn't found, so the draft couldn't be saved",
            ja: "アプリの設定フォルダーが見つからないため、下書きを保存できませんでした",
        },
        CannotWrite => {
            zh: "無法寫入草稿",
            en: "Couldn't save the draft",
            ja: "下書きを保存できませんでした",
        },
        Restored { path: String } => {
            zh: "已還原上次未存的變更：{path}",
            en: "Restored the unsaved changes from last time: {path}",
            ja: "前回保存しなかった変更を復元しました：{path}",
        },
        NoneClosed { error: Phrase } => {
            zh: "無法保留草稿，沒有關閉任何分頁：{error}",
            en: "No tabs were closed because the drafts couldn't be kept: {error}",
            ja: "下書きを残せないため、タブは閉じていません：{error}",
        },
        Clashing { name: String } => {
            zh: "沒有關閉任何分頁：「{name}」開在多個分頁、內容不同，草稿只能保留一份。請先儲存或個別關閉",
            en: "No tabs were closed: \"{name}\" is open in more than one tab with different \
                 content, and only one draft can be kept. Save or close them individually first.",
            ja: "タブは閉じていません：「{name}」が複数のタブで開かれていて内容が異なりますが、残せる\
                 下書きは 1 件だけです。先に保存するか、個別に閉じてください。",
        },
        NotClosed { error: Phrase } => {
            zh: "無法保留草稿，分頁未關閉：{error}",
            en: "The tab wasn't closed because the draft couldn't be kept: {error}",
            ja: "下書きを残せないため、タブを閉じていません：{error}",
        },
        NotLeft { error: Phrase } => {
            zh: "無法寫入草稿，未離開這一頁：{error}",
            en: "Stayed on this page because the draft couldn't be saved: {error}",
            ja: "下書きを保存できないため、このページから移動していません：{error}",
        },
        ExitBlocked { problem: Phrase } => {
            zh: "{problem}。再關閉一次會直接結束，未存的變更將遺失。",
            en: "{problem}. Closing the window again will quit the app, and your unsaved changes \
                 will be lost.",
            ja: "{problem}。もう一度閉じるとそのまま終了し、未保存の変更は失われます。",
        },
    }

    pub(crate) enum Save {
        Failed { error: Phrase } => {
            zh: "儲存失敗：{error}",
            en: "Couldn't save: {error}",
            ja: "保存できませんでした：{error}",
        },
        Done { path: String } => {
            zh: "已儲存：{path}",
            en: "Saved: {path}",
            ja: "保存しました：{path}",
        },
        DoneExposed { count: usize, path: String } => {
            zh: "已儲存，有 {count} 處防窺沒有生效：{path}",
            en: "Saved, but private text in {places} is not protected: {path}"
                with (places = counted(count, "place", "places")),
            ja: "保存しましたが、{count} か所の非公開テキストが保護されていません：{path}",
        },
        DraftLeft { error: Phrase } => {
            zh: "已儲存，但{error}",
            en: "Saved, but there was a problem with the draft: {error}",
            ja: "保存しましたが、下書きに問題があります：{error}",
        },
        DraftLeftExposed { count: usize, error: Phrase } => {
            zh: "已儲存，有 {count} 處防窺沒有生效，但{error}",
            en: "Saved, but private text in {places} is not protected, and there was a problem \
                 with the draft: {error}" with (places = counted(count, "place", "places")),
            ja: "保存しましたが、{count} か所の非公開テキストが保護されておらず、下書きにも問題があり\
                 ます：{error}",
        },
    }

    pub(crate) enum Outside {
        Reloaded { path: String } => {
            zh: "檔案已被外部修改，已重新載入：{path}",
            en: "The file was modified outside the app and has been reloaded: {path}",
            ja: "ファイルが外部で変更されたため、再読み込みしました：{path}",
        },
        Unsaved { path: String } => {
            zh: "檔案已被外部修改，但有未存的變更：{path}",
            en: "The file was modified outside the app, but you have unsaved changes: {path}",
            ja: "ファイルが外部で変更されましたが、未保存の変更があります：{path}",
        },
        GoneWithoutDraft { error: Phrase } => {
            zh: "檔案已不存在，且無法保留草稿：{error}",
            en: "The file no longer exists, and the draft couldn't be kept: {error}",
            ja: "ファイルが存在しなくなり、下書きも残せませんでした：{error}",
        },
        GoneWithDraft { path: String } => {
            zh: "檔案已不存在，未存的變更已保留為草稿：{path}",
            en: "The file no longer exists. Your unsaved changes were kept as a draft: {path}",
            ja: "ファイルが存在しなくなったため、未保存の変更を下書きとして残しました：{path}",
        },
    }
}
