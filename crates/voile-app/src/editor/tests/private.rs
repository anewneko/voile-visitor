use iced::Settings;
use iced::widget::text_editor::Motion;
use iced_test::simulator::Simulator;

use super::Fixture;
use crate::editor::view;
use crate::render::{DEFAULT_FONT, Zoom, bundled_fonts};
use crate::theme;

const SOURCE: &str = "# 主機 >!內網!<\n\n\
    帳號 admin，密碼 >!hunter2 **粗體** 與 `code`!<，備用 >!pw2!<。\n\n\
    >!整行都是防窺!<\n\n\
    程式碼 `>!pw!<` 照原文顯示。\n\n\
    - 清單 >!pw3!<\n\n\
    | 帳號 | 密碼 |\n|---|---|\n| me | >!pw4!< |\n";

const EXPOSED: &str = "# 主機 >!內網!<\n\n\
    正常的 >!hunter2!<，漏寫結尾 >!hunter3 **粗體** 與 [連結](a.md)\n\n\
    >!hunter4!<\n---\n\n\
    >!行首漏寫\n\n\
    > 一般引言 >!漏寫\n\n\
    - 清單 >!漏寫\n- 正常的 >!pw!<\n\n\
    | 帳號 | 密碼 |\n|---|---|\n| >!漏寫 | >!pw2!< |\n";

fn write_snapshots(source: &str, name: &str, starting: Option<&str>, steps: usize) {
    let dir = std::env::var_os("VOILE_SNAPSHOT_DIR")
        .map_or_else(
            || std::env::temp_dir().join("voile-snapshots"),
            std::path::PathBuf::from,
        )
        .join("private")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let settings = Settings {
        default_font: DEFAULT_FONT,
        fonts: bundled_fonts(),
        ..Settings::default()
    };
    for (theme_name, theme) in [("light", theme::theme(false)), ("dark", theme::theme(true))] {
        let mut fixture = Fixture::new(source);
        fixture.page.set_theme(&theme);
        if let Some(starting) = starting {
            fixture.open(starting);
            for _ in 0..steps {
                fixture.go(Motion::Right);
            }
        }
        let element = view(
            &fixture.state,
            &fixture.document,
            &fixture.page,
            false,
            |_| (),
            |_| (),
            None,
            Zoom::default(),
            true,
        );
        let mut ui = Simulator::with_size(settings.clone(), (800.0, 560.0), element);
        let snapshot = ui.snapshot(&theme).expect("可截圖");
        let path = dir.join(format!("{theme_name}.png"));
        assert!(snapshot.matches_image(&path).expect("可寫入截圖"));
    }
    eprintln!("截圖：{}", dir.display());
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app snapshot -- --ignored --nocapture"]
fn report_private_snapshots() {
    write_snapshots(SOURCE, "reading", None, 0);
    write_snapshots(SOURCE, "editing-outside", Some("帳號 admin"), 1);
    write_snapshots(SOURCE, "editing-inside", Some("帳號 admin"), 14);
    write_snapshots(EXPOSED, "exposed-reading", None, 0);
    write_snapshots(EXPOSED, "exposed-editing", Some("正常的"), 26);
}
