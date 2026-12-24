use std::sync::Arc;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{Json, ServerHandler, tool, tool_handler, tool_router};
use serde::Serialize;

use crate::books::Book;
use crate::creating::{self, CreateParams};
use crate::editing::{self, EditParams, InsertParams, Written};
use crate::listing::{self, Catalog, CatalogParams};
use crate::options::Options;
use crate::organizing::{self, Archived, MoveParams, Moved};
use crate::reading::{self, ReadParams};
use crate::retagging::{self, Change, Retagged, TagParams};
use crate::searching::{self, SeekParams, SeekResults};
use crate::tagging::{self, ListTagsParams, TagList};
use crate::versions::Versions;

const INSTRUCTIONS: &str = "ヴワルビジター（voile-visitor）的書庫：使用者新增的 Markdown 資料夾。\
可以用 seek 全文搜尋、catalog 依書庫／資料夾／標籤列出文件、list_tags 看有哪些標籤、read_book 讀全文，\
用 tag_book／untag_book 為文件新增或移除標籤（frontmatter 的 tags），\
用 move_book 移動或改名文件（連到它的連結一起更新），用 archive_book／unarchive_book 歸檔或取消歸檔。\
預設查全部書庫，用 library 參數（書庫名稱或根目錄）限定一個。回傳的 path 是絕對路徑。\
要修改內文時，先用 read_book 讀取，再把它回傳的 version 交給 edit_book（把一段文字換成另一段）或 insert_section（在一節的結尾加入內容）；\
新文件用 create_book 建立。這些工具只改指定的地方，沒有整份覆寫；請用它們修改書庫的文件，不要直接開啟或編輯 md 檔。\
回應說 version 不是目前的版本時，代表使用者或其他程式改過檔案，請重新讀取。\
使用者可以把書庫設成唯讀，這時會修改檔案的工具都會被拒絕；請把原因告訴使用者，不要改用直接編輯檔案的方式繞過。\
文件中用 >!…!< 包住的是使用者的防窺內容（例如帳號密碼，程式碼裡的也算），所有工具回傳時都換成 >!（已遮蔽）!<，seek 也不比對防窺的內容。標題不能使用防窺，標題裡的 >!…!< 是一般文字，不遮蔽。\
修改時不能碰到、移除或新增防窺，會影響防窺的修改會被拒絕；這時請改其他段落，或請使用者自己修改，不要設法取得防窺的原文。只有 create_book 的內容可以含防窺。";

#[derive(Clone)]
pub(crate) struct Server {
    options: Arc<Options>,
    versions: Arc<Versions>,
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl Server {
    pub(crate) fn new(options: Options) -> Self {
        Self {
            options: Arc::new(options),
            versions: Arc::default(),
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        name = "seek",
        description = "在書庫中全文搜尋 Markdown 文件（中文單字、兩字詞也找得到，比對的是原文，但不比對防窺 >!…!< 的內容）。\
回傳依相關度排序的文件：路徑、標題、標籤、命中次數、所在章節、命中處的片段。"
    )]
    async fn search(
        &self,
        Parameters(params): Parameters<SeekParams>,
    ) -> Result<Json<SeekResults>, String> {
        let options = Arc::clone(&self.options);
        blocking(move || searching::seek(&options, &params))
            .await
            .map(Json)
    }

    #[tool(
        name = "read_book",
        description = "讀取書庫中一份 Markdown 文件的全文（原樣，只有防窺 >!…!< 的內容換成「（已遮蔽）」）。\
第一段是文件資訊（路徑、書庫、標題、標籤，以及修改時要用的 version），第二段是全文。"
    )]
    async fn read(
        &self,
        Parameters(params): Parameters<ReadParams>,
    ) -> Result<CallToolResult, String> {
        let options = Arc::clone(&self.options);
        let read = blocking(move || reading::read_book(&options, &params)).await?;
        let version = self.versions.issue(&read.book.path, read.stamp);
        let header = serde_json::to_string_pretty(&Header {
            book: &read.book,
            version,
        })
        .map_err(|error| format!("無法輸出文件資訊：{error}"))?;
        Ok(CallToolResult::success(vec![
            ContentBlock::text(header),
            ContentBlock::text(read.content),
        ]))
    }

    #[tool(
        name = "edit_book",
        description = "把書庫中一份文件的一段文字（old_text）換成另一段（new_text），其他部分不變。\
要先用 read_book 讀取並帶上它回傳的 version；文件在讀取之後被改過時不寫入。\
old_text 必須剛好出現一次，不能碰到「（已遮蔽）」的防窺內容；會影響防窺的修改會被拒絕。\
直接寫入檔案，無法復原。回傳文件資訊與新的 version。"
    )]
    async fn edit(
        &self,
        Parameters(params): Parameters<EditParams>,
    ) -> Result<Json<Written>, String> {
        let (options, versions) = (Arc::clone(&self.options), Arc::clone(&self.versions));
        blocking(move || editing::edit_book(&options, &versions, &params))
            .await
            .map(Json)
    }

    #[tool(
        name = "insert_section",
        description = "在書庫中一份文件的指定章節結尾（含子章節，到下一個同層或更高層的標題之前）加入 Markdown，其他部分不變。\
要先用 read_book 讀取並帶上它回傳的 version；文件在讀取之後被改過時不寫入。\
直接寫入檔案，無法復原。回傳文件資訊與新的 version。"
    )]
    async fn insert(
        &self,
        Parameters(params): Parameters<InsertParams>,
    ) -> Result<Json<Written>, String> {
        let (options, versions) = (Arc::clone(&self.options), Arc::clone(&self.versions));
        blocking(move || editing::insert_section(&options, &versions, &params))
            .await
            .map(Json)
    }

    #[tool(
        name = "create_book",
        description = "在書庫中建立一份新的 Markdown 文件，需要的資料夾會自動建立。已經有檔案時拒絕，不會覆蓋。\
內容可以用 >!…!< 包住機密內容（防窺）：要在同一行、不能在標題裡，沒有生效時會拒絕。\
回傳文件資訊與 version。"
    )]
    async fn create(
        &self,
        Parameters(params): Parameters<CreateParams>,
    ) -> Result<Json<Written>, String> {
        let (options, versions) = (Arc::clone(&self.options), Arc::clone(&self.versions));
        blocking(move || creating::create_book(&options, &versions, &params))
            .await
            .map(Json)
    }

    #[tool(
        name = "catalog",
        description = "列出書庫中的文件，可依書庫、資料夾、標籤篩選，依路徑排序並可分頁。\
也會列出範圍內的書庫（名稱、根目錄、文件數）；不知道有哪些書庫時，不帶參數呼叫。"
    )]
    async fn list(
        &self,
        Parameters(params): Parameters<CatalogParams>,
    ) -> Result<Json<Catalog>, String> {
        let options = Arc::clone(&self.options);
        blocking(move || listing::catalog(&options, &params))
            .await
            .map(Json)
    }

    #[tool(
        name = "list_tags",
        description = "列出書庫中所有文件的標籤（frontmatter 的 tags）與各自的文件數。"
    )]
    async fn tags(
        &self,
        Parameters(params): Parameters<ListTagsParams>,
    ) -> Result<Json<TagList>, String> {
        let options = Arc::clone(&self.options);
        blocking(move || tagging::list_tags(&options, &params))
            .await
            .map(Json)
    }

    #[tool(
        name = "tag_book",
        description = "為書庫中的一份文件新增標籤（寫進 frontmatter 的 tags；已有的略過）。\
只改 frontmatter 的 tags 那幾行，沒有 frontmatter 時在開頭新增，沿用原本的清單寫法。\
回傳文件現在的所有標籤、實際新增的、本來就有的。"
    )]
    async fn add_tags(
        &self,
        Parameters(params): Parameters<TagParams>,
    ) -> Result<Json<Retagged>, String> {
        self.retag(params, Change::Add).await
    }

    #[tool(
        name = "untag_book",
        description = "從書庫中的一份文件移除標籤（frontmatter 的 tags；沒有的略過）。\
只改 frontmatter 的 tags 那幾行。回傳文件現在的所有標籤、實際移除的、本來就沒有的。"
    )]
    async fn remove_tags(
        &self,
        Parameters(params): Parameters<TagParams>,
    ) -> Result<Json<Retagged>, String> {
        self.retag(params, Change::Remove).await
    }

    #[tool(
        name = "move_book",
        description = "移動或改名書庫中的一份文件，並改寫書庫內連到它的連結（以及它自己對外的相對連結）。\
只能在同一個書庫內移動，新位置要是 .md 或 .markdown 而且還沒有檔案；需要的資料夾會自動建立。\
回傳移動後的文件資訊、改寫了哪些文件、沒有改寫的文件與原因。"
    )]
    async fn relocate(
        &self,
        Parameters(params): Parameters<MoveParams>,
    ) -> Result<Json<Moved>, String> {
        let options = Arc::clone(&self.options);
        blocking(move || organizing::move_book(&options, &params))
            .await
            .map(Json)
    }

    #[tool(
        name = "archive_book",
        description = "把書庫中的一份文件歸檔：在 frontmatter 加上 archived: true，不移動檔案。\
歸檔的文件預設不會出現在 seek、catalog、list_tags 的結果中（include_archived 可以包含）。"
    )]
    async fn archive(
        &self,
        Parameters(params): Parameters<ReadParams>,
    ) -> Result<Json<Archived>, String> {
        self.mark_archived(params, true).await
    }

    #[tool(
        name = "unarchive_book",
        description = "取消一份文件的歸檔：刪掉 frontmatter 的 archived 那一行。"
    )]
    async fn unarchive(
        &self,
        Parameters(params): Parameters<ReadParams>,
    ) -> Result<Json<Archived>, String> {
        self.mark_archived(params, false).await
    }

    async fn mark_archived(
        &self,
        params: ReadParams,
        archived: bool,
    ) -> Result<Json<Archived>, String> {
        let options = Arc::clone(&self.options);
        blocking(move || organizing::set_archived(&options, &params, archived))
            .await
            .map(Json)
    }

    async fn retag(&self, params: TagParams, change: Change) -> Result<Json<Retagged>, String> {
        let options = Arc::clone(&self.options);
        blocking(move || retagging::retag(&options, &params, change))
            .await
            .map(Json)
    }
}

#[expect(
    clippy::unused_async_trait_impl,
    reason = "rmcp 的 tool_handler 巨集產生的 list_tools 等函式沒有 await"
)]
#[tool_handler(router = self.tool_router)]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("vwv-mcp", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }
}

#[derive(Serialize)]
struct Header<'a> {
    #[serde(flatten)]
    book: &'a Book,
    version: String,
}

async fn blocking<T, F>(work: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| format!("執行時發生內部錯誤：{error}"))?
}
