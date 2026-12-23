#![expect(unsafe_code, reason = "移到資源回收筒要呼叫 Windows 的 IFileOperation")]

use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use windows::Win32::Foundation::E_ABORT;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    FOF_ALLOWUNDO, FOF_NO_UI, FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE, FileOperation,
    IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem,
    SHCreateItemFromParsingName, SIGDN_FILESYSPATH, TSF_DELETE_RECYCLE_IF_POSSIBLE,
};
use windows_core::{HRESULT, HSTRING, PCWSTR, Result, implement};

use super::RecycleError;

const UNEXPLAINED: &str = "可能有其他程式正在使用，或沒有權限";

#[derive(Default)]
struct Outcome {
    refused: Cell<bool>,
    deleted: Cell<bool>,
    failure: Cell<Option<HRESULT>>,
    recycled: RefCell<Option<PathBuf>>,
}

pub(super) fn recycle(path: &Path) -> std::result::Result<PathBuf, RecycleError> {
    let outcome = Rc::new(Outcome::default());
    let result = in_apartment(|| run(path, &outcome));
    if let Some(at) = outcome.recycled.take() {
        return Ok(at);
    }
    if outcome.deleted.get() {
        return Err(RecycleError::Destroyed);
    }
    if outcome.refused.get() {
        return Err(RecycleError::Unsupported);
    }
    let failure = outcome.failure.get().map(windows_core::Error::from);
    Err(RecycleError::Failed(failure.or(result.err()).map_or_else(
        || UNEXPLAINED.to_owned(),
        |error| explain(&error),
    )))
}

fn explain(error: &windows_core::Error) -> String {
    let message = error.message();
    if message.trim().is_empty() {
        let code = error.code().0.cast_unsigned();
        format!("{UNEXPLAINED}（代碼 0x{code:08X}）")
    } else {
        message
    }
}

fn in_apartment(run: impl FnOnce() -> Result<()>) -> Result<()> {
    // SAFETY: 這個執行緒只給這次刪除使用，成功初始化後一定在同一個執行緒結束。
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.ok()?;
    let result = run();
    // SAFETY: 對應上面成功的 CoInitializeEx；所有 COM 物件都在 run 裡釋放了。
    unsafe { CoUninitialize() };
    result
}

fn run(path: &Path, outcome: &Rc<Outcome>) -> Result<()> {
    let sink: IFileOperationProgressSink = Sink(Rc::clone(outcome)).into();
    // SAFETY: COM 已在這個執行緒初始化，傳入的字串與物件在呼叫期間都有效。
    unsafe {
        let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        operation.SetOperationFlags(
            FOF_ALLOWUNDO | FOF_NO_UI | FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE,
        )?;
        let name = HSTRING::from(path.as_os_str());
        let item: IShellItem = SHCreateItemFromParsingName(&name, None)?;
        operation.DeleteItem(&item, &sink)?;
        operation.PerformOperations()
    }
}

fn location(item: &IShellItem) -> Option<PathBuf> {
    // SAFETY: 系統配置的字串只在這裡讀一次，讀完就釋放。
    unsafe {
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = OsString::from_wide(name.as_wide());
        CoTaskMemFree(Some(name.0.cast_const().cast()));
        Some(PathBuf::from(path))
    }
}

#[implement(IFileOperationProgressSink)]
struct Sink(Rc<Outcome>);

impl IFileOperationProgressSink_Impl for Sink_Impl {
    fn PreDeleteItem(&self, flags: u32, _item: Option<&IShellItem>) -> Result<()> {
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0.cast_unsigned() == 0 {
            self.0.refused.set(true);
            return Err(E_ABORT.into());
        }
        Ok(())
    }

    fn PostDeleteItem(
        &self,
        _flags: u32,
        _item: Option<&IShellItem>,
        result: HRESULT,
        recycled: Option<&IShellItem>,
    ) -> Result<()> {
        if result.is_err() {
            self.0.failure.set(Some(result));
            return Ok(());
        }
        self.0.deleted.set(true);
        *self.0.recycled.borrow_mut() = recycled.map(|item| location(item).unwrap_or_default());
        Ok(())
    }

    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }

    fn FinishOperations(&self, _result: HRESULT) -> Result<()> {
        Ok(())
    }

    fn PreRenameItem(&self, _: u32, _: Option<&IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn PostRenameItem(
        &self,
        _: u32,
        _: Option<&IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Option<&IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn PreMoveItem(
        &self,
        _: u32,
        _: Option<&IShellItem>,
        _: Option<&IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }

    fn PostMoveItem(
        &self,
        _: u32,
        _: Option<&IShellItem>,
        _: Option<&IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Option<&IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn PreCopyItem(
        &self,
        _: u32,
        _: Option<&IShellItem>,
        _: Option<&IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }

    fn PostCopyItem(
        &self,
        _: u32,
        _: Option<&IShellItem>,
        _: Option<&IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Option<&IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn PreNewItem(&self, _: u32, _: Option<&IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn PostNewItem(
        &self,
        _: u32,
        _: Option<&IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Option<&IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }

    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }

    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }

    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}
