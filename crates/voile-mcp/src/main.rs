mod books;
mod creating;
mod editing;
mod guarding;
mod libraries;
mod listing;
mod options;
mod organizing;
mod reading;
mod retagging;
mod searching;
mod server;
mod tagging;
mod versions;

#[cfg(test)]
mod access_tests;
#[cfg(test)]
mod fixture;

use std::error::Error;
use std::io::{self, Write};
use std::process::ExitCode;

use rmcp::ServiceExt;
use rmcp::transport::stdio;

use options::Options;
use server::Server;

const BAD_ARGUMENTS: u8 = 2;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<ExitCode, Box<dyn Error>> {
    let arguments = std::env::args_os().skip(1);
    let options = match Options::parse(arguments, voile_core::draft::config_dir) {
        Ok(options) => options,
        Err(reason) => {
            writeln!(io::stderr(), "vwv-mcp 無法啟動：{reason}")?;
            return Ok(ExitCode::from(BAD_ARGUMENTS));
        }
    };
    let service = Server::new(options).serve(stdio()).await?;
    service.waiting().await?;
    Ok(ExitCode::SUCCESS)
}
