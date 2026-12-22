use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};

use iced::advanced::graphics::text::{cosmic_text, font_system};

pub(crate) const SANS: &str = "Noto Sans TC";
pub(crate) const SERIF: &str = "Noto Serif TC";
pub(crate) const MONO: &str = "DejaVu Sans Mono";
pub(crate) const SANS_FALLBACK: &str = "Microsoft JhengHei";
pub(crate) const MONO_FALLBACK: &str = "Consolas";

const FILES: [&[u8]; 6] = [
    include_bytes!("../../../assets/fonts/NotoSansTC-Regular.otf"),
    include_bytes!("../../../assets/fonts/NotoSansTC-Bold.otf"),
    include_bytes!("../../../assets/fonts/NotoSerifTC-Bold.otf"),
    include_bytes!("../../../assets/fonts/DejaVuSansMono.ttf"),
    include_bytes!("../../../assets/fonts/DejaVuSansMono-Bold.ttf"),
    include_bytes!("../../../assets/fonts/DejaVuSansMono-Oblique.ttf"),
];

static FALLBACK: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
pub(crate) fn bundled() -> Vec<Cow<'static, [u8]>> {
    FILES.iter().map(|bytes| Cow::Borrowed(*bytes)).collect()
}

pub(crate) fn load() -> bool {
    let Ok(mut system) = font_system().write() else {
        FALLBACK.store(true, Ordering::Relaxed);
        return false;
    };
    for bytes in FILES {
        system.load_font(Cow::Borrowed(bytes));
    }
    let loaded = [SANS, SERIF, MONO]
        .iter()
        .all(|family| has_family(system.raw().db(), family));
    FALLBACK.store(!loaded, Ordering::Relaxed);
    loaded
}

fn has_family(db: &cosmic_text::fontdb::Database, family: &str) -> bool {
    db.faces()
        .any(|face| face.families.iter().any(|(name, _)| name == family))
}

pub(crate) fn uses_fallback() -> bool {
    FALLBACK.load(Ordering::Relaxed)
}
