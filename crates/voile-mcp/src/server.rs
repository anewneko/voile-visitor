use std::sync::Arc;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{Json, ServerHandler, tool, tool_handler, tool_router};

use crate::listing::{self, Catalog, CatalogParams};
use crate::options::Options;
use crate::organizing::{self, Archived, MoveParams, Moved};
use crate::reading::{self, ReadParams};
use crate::retagging::{self, Change, Retagged, TagParams};
use crate::searching::{self, SeekParams, SeekResults};
use crate::tagging::{self, ListTagsParams, TagList};

const INSTRUCTIONS: &str = "ヴワルビジター（voile-visitor）的書庫：使用者新增的 Markdown 資料夾。\
可以用 seek 全文搜尋、catalog 依書庫／資料夾／標籤列出文件、list_tags 看有哪些標籤、read_book 讀全文，\
用 tag_book／untag_book 為文件新增或移除標籤（frontmatter 的 tags），\
用 move_book 移動或改名文件（連到它的連結一起更新），用 archive_book／unarchive_book 歸檔或取消歸檔。\
預設查全部書庫，用 library 參數（書庫名稱或根目錄）限定一個。回傳的 path 是絕對路徑。\
使用者可以把書庫設成唯讀，這時標籤、移動、歸檔的工具會被拒絕；請把原因告訴使用者，不要改用直接編輯檔案的方式繞過。\
這個 server 不提供寫入內容的工具：要修改文件內容時，直接編輯 path 指向的 md 檔，voile-visitor 會自動反映。\
文件中用 >!…!< 包住的是使用者的防窺內容（例如帳號密碼，程式碼裡的也算），所有工具回傳時都換成 >!（已遮蔽）!<，seek 也不比對防窺的內容。標題不能使用防窺，標題裡的 >!…!< 是一般文字，不遮蔽。\
編輯含防窺的文件時只替換要改的地方，不要用讀到的遮蔽版本覆寫整份檔案，否則防窺的原文會遺失。";

#[derive(Clone)]
pub(crate) struct Server {
    options: Arc<Options>,
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl Server {
    pub(crate) fn new(options: Options) -> Self {
        Self {
            options: Arc::new(options),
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
第一段是文件資訊（路徑、書庫、標題、標籤），第二段是全文。"
    )]
    async fn read(
        &self,
        Parameters(params): Parameters<ReadParams>,
    ) -> Result<CallToolResult, String> {
        let options = Arc::clone(&self.options);
        let read = blocking(move || reading::read_book(&options, &params)).await?;
        let header = serde_json::to_string_pretty(&read.book)
            .map_err(|error| format!("無法輸出文件資訊：{error}"))?;
        Ok(CallToolResult::success(vec![
            ContentBlock::text(header),
            ContentBlock::text(read.content),
        ]))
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

async fn blocking<T, F>(work: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| format!("執行時發生內部錯誤：{error}"))?
}
