use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};

use iced::advanced::graphics::text::{FontSystem, cosmic_text, font_system};
use voile_core::language::Language;

pub(crate) const SANS: &str = "Noto Sans TC";
pub(crate) const SERIF: &str = "Noto Serif TC";
pub(crate) const MONO: &str = "DejaVu Sans Mono";
pub(crate) const JAPANESE_SANS: &str = "Noto Sans JP";
pub(crate) const JAPANESE_SERIF: &str = "Noto Serif JP";
pub(crate) const SANS_FALLBACK: &str = "Microsoft JhengHei";
pub(crate) const MONO_FALLBACK: &str = "Consolas";
pub(crate) const JAPANESE_FALLBACK: &str = "Yu Gothic UI";

const FILES: [&[u8]; 6] = [
    include_bytes!("../../../assets/fonts/NotoSansTC-Regular.otf"),
    include_bytes!("../../../assets/fonts/NotoSansTC-Bold.otf"),
    include_bytes!("../../../assets/fonts/NotoSerifTC-Bold.otf"),
    include_bytes!("../../../assets/fonts/DejaVuSansMono.ttf"),
    include_bytes!("../../../assets/fonts/DejaVuSansMono-Bold.ttf"),
    include_bytes!("../../../assets/fonts/DejaVuSansMono-Oblique.ttf"),
];

const JAPANESE_FILES: [&[u8]; 3] = [
    include_bytes!("../../../assets/fonts/NotoSansJP-Regular.otf"),
    include_bytes!("../../../assets/fonts/NotoSansJP-Bold.otf"),
    include_bytes!("../../../assets/fonts/NotoSerifJP-Bold.otf"),
];

const EMPTY_COLLECTION: &[u8] = b"ttcf\x00\x01\x00\x00\x00\x00\x00\x00";

static FALLBACK: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
pub(crate) fn bundled() -> Vec<Cow<'static, [u8]>> {
    let files = FILES.iter().chain(&JAPANESE_FILES);
    files.map(|bytes| Cow::Borrowed(*bytes)).collect()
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

pub(crate) fn follow_language(language: Language) {
    let Ok(mut system) = font_system().write() else {
        return;
    };
    if language == Language::Japanese {
        for bytes in JAPANESE_FILES {
            system.load_font(Cow::Borrowed(bytes));
        }
    }
    let family = super::body_family(language, uses_fallback());
    let current = system
        .raw()
        .db()
        .family_name(&cosmic_text::Family::SansSerif);
    if current == family {
        return;
    }
    system.raw().db_mut().set_sans_serif_family(family);
    refresh_laid_out_text(&mut system);
}

fn refresh_laid_out_text(system: &mut FontSystem) {
    system.load_font(Cow::Owned(EMPTY_COLLECTION.to_vec()));
}

fn has_family(db: &cosmic_text::fontdb::Database, family: &str) -> bool {
    db.faces()
        .any(|face| face.families.iter().any(|(name, _)| name == family))
}

pub(crate) fn uses_fallback() -> bool {
    FALLBACK.load(Ordering::Relaxed)
}
