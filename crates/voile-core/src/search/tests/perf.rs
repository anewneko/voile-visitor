use std::time::Instant;

use super::Shelf;

const DOCUMENTS: usize = 5000;
const WORDS: [&str; 16] = [
    "書庫", "索引", "檢索", "標籤", "文件", "編輯", "瀏覽", "分頁", "連結", "標題", "段落", "清單",
    "草稿", "存檔", "監看", "設定",
];

fn body(seed: u64) -> String {
    let mut state = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
    let mut text = format!("---\ntags: [t{}]\n---\n# 文件 {seed}\n\n", seed % 20);
    for line in 0..40 {
        for _ in 0..12 {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            text.push_str(WORDS[usize::try_from(state >> 60).unwrap()]);
        }
        text.push_str(if line % 8 == 7 {
            "。\n\n## 小節\n\n"
        } else {
            "，Rust 與 iced。\n"
        });
    }
    text
}

#[test]
#[ignore = "效能量測：cargo test --release -p voile-core search_perf -- --ignored --nocapture"]
fn search_perf() {
    let shelf = Shelf::new("perf", 1);
    for index in 0..DOCUMENTS {
        shelf.write(
            0,
            &format!("d{}/n{index}.md", index % 50),
            &body(index as u64),
        );
    }
    let start = Instant::now();
    let mut library = shelf.open(0);
    library.scan(|_| {}).unwrap();
    println!(
        "{DOCUMENTS} 份第一次掃描（含全文索引）：{:?}",
        start.elapsed()
    );
    let start = Instant::now();
    library.scan(|_| {}).unwrap();
    println!("沒有變動時重新比對：{:?}", start.elapsed());
    for text in [
        "書庫",
        "書庫索引",
        "檢索標籤 草稿",
        "Rust",
        "iced。",
        "不存在的詞",
        "小節",
    ] {
        let start = Instant::now();
        let results = shelf.search(text);
        println!(
            "「{text}」：{:?}，符合 {} 份，回傳 {} 筆",
            start.elapsed(),
            results.total,
            results.hits.len()
        );
    }
}
