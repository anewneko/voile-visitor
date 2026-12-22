use std::time::{Duration, Instant};

use super::Fixture;
use crate::editor::Message;
use crate::editor::inline::Action;
use crate::editor::inline::tests::perf::paragraph;

#[test]
#[ignore = "效能量測：cargo test --release -p voile-app inline_perf -- --ignored --nocapture"]
fn inline_perf_typing_through_the_document() {
    for chars in [500, 2000, 5000, 10000] {
        let body = paragraph(chars);
        let mut fixture = Fixture::new(&format!("# 標題\n\n{body}\n\n結尾段落。\n"));
        fixture.open("第0句");
        let mut samples = Vec::new();
        for _ in 0..30 {
            let started = Instant::now();
            fixture.send(Message::Inline(Action::Insert("字".to_owned())));
            samples.push(started.elapsed());
        }
        samples.sort();
        let median: Duration = samples[samples.len() / 2];
        println!("{chars} 字：寫入文件、復原紀錄、頁面更新 {median:?}／鍵");
    }
}
