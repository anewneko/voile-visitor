use super::{Phrase, counted, messages};

messages! {
    pub(crate) enum Dialog {
        Title => { zh: "設定", en: "Settings", ja: "設定" },
        Appearance => { zh: "外觀", en: "Appearance", ja: "外観" },
        Images => { zh: "網路圖片", en: "Online images", ja: "オンライン画像" },
        Keys => { zh: "快捷鍵", en: "Keyboard shortcuts", ja: "キーボードショートカット" },
        About => { zh: "關於", en: "About", ja: "バージョン情報" },
    }

    pub(crate) enum Appearance {
        Theme => { zh: "主題", en: "Theme", ja: "テーマ" },
        ThemeNote => {
            zh: "介面與閱讀區的配色。",
            en: "The colors of the interface and the reading area.",
            ja: "画面と閲覧エリアの配色です。",
        },
        Light => { zh: "淺色", en: "Light", ja: "ライト" },
        Dark => { zh: "深色", en: "Dark", ja: "ダーク" },
        Zoom => { zh: "字級", en: "Text size", ja: "文字サイズ" },
        ZoomNote { min: u16, max: u16 } => {
            zh: "閱讀區的字級倍率（{min}%～{max}%），和 Ctrl＋＝／－ 是同一個值；介面不跟著縮放。",
            en: "The text size in the reading area ({min}%–{max}%), the same value that \
                 Ctrl+= and Ctrl+- change. The rest of the interface stays the same size.",
            ja: "閲覧エリアの文字サイズの倍率です（{min}%～{max}%）。Ctrl+= と Ctrl+- で変わる値と\
                 同じです。メニューなどの大きさは変わりません。",
        },
        Smaller => { zh: "縮小（Ctrl+－）", en: "Decrease (Ctrl+-)", ja: "縮小（Ctrl+-）" },
        Larger => { zh: "放大（Ctrl+＝）", en: "Increase (Ctrl+=)", ja: "拡大（Ctrl+=）" },
        ResetZoom => { zh: "回到 100%", en: "Reset to 100%", ja: "100% に戻す" },
        Language => { zh: "語言", en: "Language", ja: "言語" },
        LanguageNote => {
            zh: "介面文字使用的語言；跟隨系統時依照 Windows 的顯示語言。",
            en: "The language of the interface. The system language is the Windows display language.",
            ja: "画面の表示に使う言語です。システムの設定に従うときは、Windows の表示言語を使います。",
        },
        FollowSystem => {
            zh: "跟隨系統",
            en: "Use system language",
            ja: "システムの設定に従う",
        },
    }

    pub(crate) enum Images {
        Policy => { zh: "預設載入方式", en: "Default loading method", ja: "既定の読み込み方法" },
        PolicyNote => {
            zh: "載入網路圖片時，圖片所在的伺服器會得知你的 IP 位址與開啟時間。",
            en: "When an online image loads, the server that hosts it can see your IP address \
                 and the time you opened it.",
            ja: "オンライン画像を読み込むと、画像のあるサーバーに IP アドレスと開いた時刻が伝わります。",
        },
        Ask => { zh: "點了才載入", en: "Load on click", ja: "クリックで読み込む" },
        Always => { zh: "一律載入", en: "Always load", ja: "常に読み込む" },
        AskNote => {
            zh: "點了才載入時：在文件裡點一下圖片只載入那一張，按標籤列下方的「載入網路圖片」載入這份文件全部的網路圖片；這兩種允許只記到關閉程式為止。",
            en: "With \"Load on click\", clicking an image in a document loads only that image. \
                 \"Load online images\" below the tag bar loads all online images in the document. \
                 Both permissions last until you close the app.",
            ja: "「クリックで読み込む」では、ドキュメント内の画像をクリックするとその画像だけを\
                 読み込みます。タグの下にある「オンライン画像を読み込む」を押すと、そのドキュメントの\
                 すべてのオンライン画像を読み込みます。どちらの許可も、アプリを閉じるまで有効です。",
        },
        Hosts => { zh: "信任的網域", en: "Trusted domains", ja: "信頼するドメイン" },
        HostsNote => {
            zh: "這些網域（含子網域）的圖片不必點就會載入。",
            en: "Images from these domains and their subdomains load without a click.",
            ja: "これらのドメイン（サブドメインを含む）の画像は、クリックしなくても読み込まれます。",
        },
        NoHosts => {
            zh: "還沒有信任的網域。",
            en: "There are no trusted domains yet.",
            ja: "信頼するドメインはまだありません。",
        },
        RemoveHost => { zh: "移除", en: "Remove", ja: "削除" },
        HostInput => {
            zh: "輸入網域或網址，例如 example.com",
            en: "Enter a domain or URL, such as example.com",
            ja: "ドメインまたは URL を入力（例：example.com）",
        },
        AddHost => { zh: "加入", en: "Add", ja: "追加" },
        Cache => { zh: "圖片快取", en: "Image cache", ja: "画像キャッシュ" },
        CacheNote { days: u64, limit: String } => {
            zh: "下載過的圖片保留 {days} 天、上限 {limit}；快取裡有的圖片不必允許也會直接顯示（不連網）。",
            en: "Downloaded images are kept for {days}, up to {limit} in total. Cached images \
                 appear without permission, because showing them doesn't use the network."
                with (days = counted(days, "day", "days")),
            ja: "ダウンロードした画像は {days} 日間、合計 {limit} まで保存されます。キャッシュにある\
                 画像は、許可しなくても表示されます（通信はしません）。",
        },
        CacheUnavailable => {
            zh: "找不到設定資料夾，沒有圖片快取。",
            en: "The settings folder wasn't found, so there is no image cache.",
            ja: "設定フォルダーが見つからないため、画像キャッシュはありません。",
        },
        CacheMeasuring => {
            zh: "目前大小：計算中…",
            en: "Current size: Calculating…",
            ja: "現在のサイズ：計算中…",
        },
        CacheSize { size: String } => {
            zh: "目前大小：{size}",
            en: "Current size: {size}",
            ja: "現在のサイズ：{size}",
        },
        CacheClearing => { zh: "清除中…", en: "Clearing…", ja: "消去中…" },
        ClearCache => { zh: "清除快取", en: "Clear cache", ja: "キャッシュを消去" },
    }

    pub(crate) enum About {
        Tagline => {
            zh: "像逛書庫一樣，瀏覽 Markdown。",
            en: "Browse Markdown the way you browse a library.",
            ja: "書庫をめぐるように、Markdown を閲覧する。",
        },
        Description => {
            zh: "在本機 Markdown 文件之間透過分頁和連結瀏覽，\n並直接在排版後的畫面上編輯。",
            en: "Move between local Markdown documents with tabs and links,\n\
                 and edit them right on the formatted page.",
            ja: "PC 内の Markdown ドキュメントをタブとリンクで行き来し、\n\
                 整形された表示のまま直接編集できます。",
        },
        Version { version: &'static str } => {
            zh: "版本 {version}",
            en: "Version {version}",
            ja: "バージョン {version}",
        },
        Repository => { zh: "原始碼：", en: "Source code: ", ja: "ソースコード：" },
        Fonts => {
            zh: "字型：Noto Sans TC、Noto Serif TC、Noto Sans JP、Noto Serif JP（SIL OFL 1.1）、DejaVu Sans Mono",
            en: "Fonts: Noto Sans TC, Noto Serif TC, Noto Sans JP, Noto Serif JP (SIL OFL 1.1), DejaVu Sans Mono",
            ja: "フォント：Noto Sans TC、Noto Serif TC、Noto Sans JP、Noto Serif JP（SIL OFL 1.1）、DejaVu Sans Mono",
        },
    }

    pub(crate) enum Notice {
        CacheCleared => {
            zh: "已清除圖片快取",
            en: "The image cache was cleared",
            ja: "画像キャッシュを消去しました",
        },
        HostTrusted { host: String } => {
            zh: "已信任 {host}，這個網域的網路圖片之後會直接載入（可在設定中移除）",
            en: "{host} is now trusted. Online images from this domain will load right away. \
                 You can remove it in Settings.",
            ja: "{host} を信頼しました。このドメインのオンライン画像は、これからすぐに読み込まれます。\
                 設定で削除できます。",
        },
        FileSetAside { path: String } => {
            zh: "偏好設定檔已損毀，已改名為 {path} 保留，並改用預設值。",
            en: "The settings file was corrupted. It was kept as {path}, and the default \
                 settings are in use.",
            ja: "設定ファイルが破損しています。{path} に名前を変更して残し、既定の設定を使います。",
        },
        FileUnreadable { error: Phrase } => {
            zh: "偏好設定無法讀取，這次改用預設值、不會寫入：{error}",
            en: "Couldn't read the settings, so the defaults are in use and changes won't be \
                 saved this time: {error}",
            ja: "設定を読み取れないため、今回は既定の設定を使い、変更は保存しません：{error}",
        },
        SaveFailed { error: Phrase } => {
            zh: "無法寫入偏好設定：{error}",
            en: "Couldn't save the settings: {error}",
            ja: "設定を保存できませんでした：{error}",
        },
    }
}
