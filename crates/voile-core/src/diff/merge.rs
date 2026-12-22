use super::{Diff, Side};

/// 逐段選擇的合併進度：每段差異採用哪一邊，全部選好後才有合併結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merge {
    diff: Diff,
    choices: Vec<Option<Side>>,
}

impl Merge {
    /// 從比對結果開始，每段都還沒選。
    pub fn new(diff: Diff) -> Self {
        let choices = vec![None; diff.hunk_count()];
        Self { diff, choices }
    }

    /// 比對結果。
    pub fn diff(&self) -> &Diff {
        &self.diff
    }

    /// 第 `hunk` 段（從 0 起算）選了哪一邊；還沒選或沒有這段時為 `None`。
    pub fn choice(&self, hunk: usize) -> Option<Side> {
        self.choices.get(hunk).copied().flatten()
    }

    /// 第 `hunk` 段採用 `side`；沒有這段時不做任何事。
    pub fn choose(&mut self, hunk: usize, side: Side) {
        if let Some(choice) = self.choices.get_mut(hunk) {
            *choice = Some(side);
        }
    }

    /// 每一段都採用 `side`。
    pub fn choose_all(&mut self, side: Side) {
        self.choices.fill(Some(side));
    }

    /// 已經選好的段數。
    pub fn chosen(&self) -> usize {
        self.choices.iter().flatten().count()
    }

    /// 是否每一段都選好了（沒有差異時也算）。
    pub fn is_complete(&self) -> bool {
        self.choices.iter().all(Option::is_some)
    }

    /// 合併結果；還有沒選的段時為 `None`。規則見 [`Diff::merged`]。
    pub fn result(&self) -> Option<String> {
        let choices: Option<Vec<Side>> = self.choices.iter().copied().collect();
        self.diff.merged(&choices?)
    }
}
