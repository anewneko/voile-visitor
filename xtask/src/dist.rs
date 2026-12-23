use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::licenses::third_party_notices;

const SCRIPT: &str = "packaging/voile-visitor.iss";
const NOTICES: &str = "THIRD-PARTY-LICENSES.txt";
const ISCC: &str = "ISCC.exe";
const INNO_DIR: &str = "Inno Setup 6";
const INSTALL_HINT: &str = "winget install --id JRSoftware.InnoSetup -e --scope user";

pub(crate) fn run(root: &Path) -> ExitCode {
    let version = match fs::read_to_string(root.join("Cargo.toml")) {
        Ok(manifest) => match workspace_version(&manifest) {
            Some(version) => version,
            None => return fail("Cargo.toml 的 [workspace.package] 沒有 version"),
        },
        Err(err) => return fail(&format!("無法讀取 Cargo.toml：{err}")),
    };
    let Some(iscc) = find_iscc() else {
        return fail(&format!(
            "找不到 Inno Setup 6 的 {ISCC}。請先安裝：{INSTALL_HINT}，或用環境變數 ISCC 指定路徑"
        ));
    };

    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = root.join("target").join("dist");
    let notices = output.join(NOTICES);
    let written = third_party_notices(root, &cargo).and_then(|text| {
        fs::create_dir_all(&output)
            .and_then(|()| fs::write(&notices, text))
            .map_err(|err| format!("無法寫入 {}：{err}", notices.display()))
    });
    if let Err(message) = written {
        return fail(&message);
    }

    let built = Command::new(cargo)
        .current_dir(root)
        .args([
            "build",
            "--release",
            "--package",
            "voile-app",
            "--package",
            "voile-mcp",
        ])
        .status();
    match built {
        Ok(status) if status.success() => {}
        Ok(_) => return fail("release 版建置失敗"),
        Err(err) => return fail(&format!("無法執行 cargo：{err}")),
    }

    let compiled = Command::new(&iscc)
        .current_dir(root)
        .arg("/Q")
        .arg(format!("/DAppVersion={version}"))
        .arg(format!("/DOutputDir={}", output.display()))
        .arg(format!("/DNotices={}", notices.display()))
        .arg(root.join(SCRIPT))
        .status();
    match compiled {
        Ok(status) if status.success() => {
            let setup = output.join(format!("voile-visitor-{version}-setup.exe"));
            println!("安裝程式：{}", setup.display());
            ExitCode::SUCCESS
        }
        Ok(_) => fail("Inno Setup 編譯失敗（拿掉 /Q 重跑 ISCC 可看到詳細訊息）"),
        Err(err) => fail(&format!("無法執行 {}：{err}", iscc.display())),
    }
}

fn fail(message: &str) -> ExitCode {
    eprintln!("{message}");
    ExitCode::FAILURE
}

fn find_iscc() -> Option<PathBuf> {
    if let Some(path) = env::var_os("ISCC").filter(|path| !path.is_empty()) {
        return Some(PathBuf::from(path));
    }
    let bases = [
        env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("Programs")),
        env::var_os("ProgramFiles(x86)").map(PathBuf::from),
        env::var_os("ProgramFiles").map(PathBuf::from),
    ];
    bases
        .into_iter()
        .flatten()
        .map(|base| base.join(INNO_DIR).join(ISCC))
        .find(|path| path.is_file())
}

fn workspace_version(manifest: &str) -> Option<String> {
    let mut in_package = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_package = line == "[workspace.package]";
            continue;
        }
        if !in_package {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() == "version" {
            return Some(value.trim().trim_matches('"').to_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::workspace_version;

    #[test]
    fn reads_the_version_from_the_workspace_package_table() {
        let manifest = "[workspace]\nversion = \"9\"\n\n[workspace.package]\nedition = \"2024\"\nversion = \"0.3.1\"\n\n[dependencies]\nversion = \"1\"\n";
        assert_eq!(workspace_version(manifest).as_deref(), Some("0.3.1"));
    }

    #[test]
    fn a_manifest_without_the_table_has_no_version() {
        assert_eq!(workspace_version("[package]\nversion = \"1.0.0\"\n"), None);
    }
}
