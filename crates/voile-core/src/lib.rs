//! voile-visitor 的核心邏輯：文件模型、書庫、索引、檢索、整理操作。
//! GUI（voile-app）與 MCP（voile-mcp）都只透過這個 crate 操作文件。

#![warn(missing_docs)]

pub mod amend;
pub mod batch;
pub mod bookmarks;
pub mod create;
pub mod delete;
pub mod diff;
pub mod disk;
pub mod document;
pub mod draft;
pub mod graph;
pub mod instance;
pub mod language;
pub mod library;
pub mod link;
pub mod markup;
pub mod organize;
pub mod preferences;
pub mod privacy;
pub mod search;
pub mod session;
pub mod tags;
pub mod watch;
