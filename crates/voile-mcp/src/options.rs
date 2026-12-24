use std::ffi::OsString;
use std::path::PathBuf;

const CONFIG_DIR: &str = "--config-dir";
const READ_ONLY: &str = "--read-only";
const USAGE: &str = "用法：vwv-mcp [--read-only] [--config-dir <資料夾>]";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Options {
    pub(crate) config: PathBuf,
    pub(crate) read_only: bool,
}

impl Options {
    pub(crate) fn parse(
        arguments: impl IntoIterator<Item = OsString>,
        default_config: impl FnOnce() -> Option<PathBuf>,
    ) -> Result<Self, String> {
        let given = Given::read(arguments).map_err(|reason| format!("{reason}\n{USAGE}"))?;
        let config = match given.config {
            Some(config) => existing_folder(config)?,
            None => default_config().ok_or("找不到應用程式設定目錄")?,
        };
        Ok(Self {
            config,
            read_only: given.read_only,
        })
    }
}

#[derive(Default)]
struct Given {
    config: Option<PathBuf>,
    read_only: bool,
}

impl Given {
    fn read(arguments: impl IntoIterator<Item = OsString>) -> Result<Self, String> {
        let mut given = Self::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            let text = argument.to_string_lossy();
            if text == READ_ONLY {
                given.read_only = true;
            } else if text == CONFIG_DIR {
                let value = arguments
                    .next()
                    .filter(|value| !value.to_string_lossy().starts_with("--"));
                given.set_config(value.unwrap_or_default())?;
            } else if let Some(value) = argument.to_str().and_then(config_value) {
                given.set_config(value.into())?;
            } else if text.starts_with('-') {
                return Err(format!("不認識的參數：{text}"));
            } else {
                return Err(format!(
                    "多餘的參數：{text}（路徑含有空白或逗號時，可能被啟動它的程式拆成了兩個參數）"
                ));
            }
        }
        Ok(given)
    }

    fn set_config(&mut self, value: OsString) -> Result<(), String> {
        if value.is_empty() {
            return Err(format!("{CONFIG_DIR} 沒有指定資料夾"));
        }
        if self.config.replace(value.into()).is_some() {
            return Err(format!("{CONFIG_DIR} 只能指定一次"));
        }
        Ok(())
    }
}

fn config_value(argument: &str) -> Option<&str> {
    argument.strip_prefix(CONFIG_DIR)?.strip_prefix('=')
}

fn existing_folder(path: PathBuf) -> Result<PathBuf, String> {
    let shown = path.display();
    if !path.is_absolute() {
        return Err(format!("{CONFIG_DIR} 要用絕對路徑：{shown}"));
    }
    match path.metadata() {
        Ok(meta) if meta.is_dir() => Ok(path),
        Ok(_) => Err(format!("{CONFIG_DIR} 指定的不是資料夾：{shown}")),
        Err(error) => Err(format!(
            "{CONFIG_DIR} 指定的資料夾無法使用：{shown}（{error}）"
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::Options;
    use crate::fixture::Fixture;

    fn parse(arguments: &[&str]) -> Result<Options, String> {
        Options::parse(arguments.iter().map(Into::into), || {
            Some(PathBuf::from("預設"))
        })
    }

    fn text(path: &Path) -> String {
        path.display().to_string()
    }

    #[test]
    fn without_arguments_the_default_folder_is_editable() {
        let options = parse(&[]).unwrap();
        assert_eq!(options.config, Path::new("預設"));
        assert!(!options.read_only);
        assert!(Options::parse([], || None).is_err());
    }

    #[test]
    fn both_spellings_of_the_folder_win_over_the_default() {
        let fixture = Fixture::empty("options");
        let folder = fixture.config().join("有 空白, 與逗號");
        std::fs::create_dir(&folder).unwrap();
        let folder = text(&folder);
        let joined = format!("--config-dir={folder}");
        for arguments in [
            vec!["--config-dir", &folder, "--read-only"],
            vec!["--read-only", &joined],
        ] {
            let options = parse(&arguments).unwrap();
            assert_eq!(options.config, Path::new(&folder));
            assert!(options.read_only);
        }
    }

    #[test]
    fn mistakes_are_explained() {
        let fixture = Fixture::empty("options-mistakes");
        let folder = text(fixture.config());
        let missing = text(&fixture.config().join("沒有"));
        let file = text(&fixture.write("檔案.md", "x"));
        let cases: [(&[&str], &str); 16] = [
            (&["--readonly"], "不認識的參數：--readonly"),
            (&["--read-only=false"], "不認識的參數"),
            (&["--READ-ONLY"], "不認識的參數"),
            (&["--config-dirs", &folder], "不認識的參數"),
            (&["-r"], "不認識的參數"),
            (&["--"], "不認識的參數"),
            (&[""], "多餘的參數"),
            (&[&folder], "多餘的參數"),
            (&["--config-dir", &folder, "後半"], "多餘的參數：後半"),
            (&["--config-dir"], "沒有指定資料夾"),
            (&["--config-dir="], "沒有指定資料夾"),
            (&["--config-dir", "--read-only"], "沒有指定資料夾"),
            (
                &["--config-dir", &folder, "--config-dir", &folder],
                "只能指定一次",
            ),
            (&["--config-dir", "相對"], "絕對路徑"),
            (&["--config-dir", &missing], "無法使用"),
            (&["--config-dir", &file], "不是資料夾"),
        ];
        for (arguments, reason) in cases {
            let error = parse(arguments).unwrap_err();
            assert!(error.contains(reason), "{arguments:?}：{error}");
        }
    }
}
