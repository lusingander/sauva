pub mod platform;

use std::{collections::HashSet, sync::Arc};

use fontdb::{Database, Family, Query};
use skrifa::{
    FontRef, MetadataProvider,
    raw::{TableProvider, tables::head::Flags},
    string::StringId,
};

use crate::glyph::{
    GlyphRenderError, font::platform::PlatformFontResolver, settings::GlyphPreviewSettings,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct FontHandle(fontdb::ID);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontInfo {
    family: String,
    style: String,
    version: Option<String>,
}

impl FontInfo {
    pub fn family(&self) -> &str {
        &self.family
    }

    pub fn style(&self) -> &str {
        &self.style
    }

    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedFont {
    handle: FontHandle,
    info: Arc<FontInfo>,
}

impl ResolvedFont {
    pub fn info(&self) -> &Arc<FontInfo> {
        &self.info
    }
}

pub struct FontCollection {
    database: Database,
    preferred: Vec<ResolvedFont>,
    system_default: Option<ResolvedFont>,
    emoji: Vec<ResolvedFont>,
    platform: PlatformFontResolver,
    loaded: Option<(FontHandle, LoadedFont)>,
}

#[derive(Clone)]
pub struct LoadedFont {
    pub data: Arc<Vec<u8>>,
    pub index: u32,
    pub shaping: harfrust::Font,
    pub drawing: vello_cpu::peniko::FontData,
}

impl LoadedFont {
    pub fn new(data: Vec<u8>, index: u32) -> Option<Self> {
        let data = Arc::new(data);
        let shared: Arc<dyn AsRef<[u8]> + Send + Sync> = data.clone();
        let shaping = harfrust::Font::new(shared.clone(), index)?;
        let drawing = vello_cpu::peniko::FontData::new(vello_cpu::peniko::Blob::new(shared), index);
        Some(Self {
            data,
            index,
            shaping,
            drawing,
        })
    }
}

impl FontCollection {
    #[cfg(test)]
    pub fn from_data(data: &[u8]) -> Self {
        let mut database = Database::new();
        database.load_font_data(data.to_vec());
        let preferred = database
            .faces()
            .map(|face| resolved_font(&database, face.id))
            .collect();
        Self {
            database,
            preferred,
            system_default: None,
            emoji: Vec::new(),
            platform: PlatformFontResolver::new(),
            loaded: None,
        }
    }

    pub fn new(settings: &GlyphPreviewSettings) -> Result<Self, GlyphRenderError> {
        let mut database = Database::new();
        database.load_system_fonts();

        let preferred = query_families(&database, &settings.font_families);
        let emoji = query_families(&database, &settings.emoji_font_families);
        let platform = PlatformFontResolver::new();
        let system_default = platform
            .default_font(&database)
            .map(|id| resolved_font(&database, id));

        Ok(Self {
            database,
            preferred,
            system_default,
            emoji,
            platform,
            loaded: None,
        })
    }

    pub fn resolve(&self, character: char, needs_dotted_circle: bool) -> Option<ResolvedFont> {
        let configured = self
            .preferred
            .iter()
            .chain(self.system_default.iter())
            .chain(&self.emoji)
            .find(|font| self.supports(font, character, needs_dotted_circle))
            .cloned();
        if configured.is_some() {
            return configured;
        }

        self.platform
            .fallback_font(&self.database, character, needs_dotted_circle)
            .map(|id| resolved_font(&self.database, id))
            .filter(|font| self.supports(font, character, needs_dotted_circle))
    }

    pub fn with_face_data<T>(
        &self,
        font: &ResolvedFont,
        operation: impl FnOnce(&[u8], u32) -> T,
    ) -> Option<T> {
        self.database.with_face_data(font.handle.0, operation)
    }

    pub fn load(&mut self, font: &ResolvedFont) -> Option<LoadedFont> {
        if let Some((handle, loaded)) = &self.loaded
            && *handle == font.handle
        {
            return Some(loaded.clone());
        }
        let loaded =
            self.with_face_data(font, |data, index| LoadedFont::new(data.to_vec(), index))??;
        // Retain only the current face: color fonts can contain large bitmap tables.
        self.loaded = Some((font.handle, loaded.clone()));
        Some(loaded)
    }

    fn supports(&self, font: &ResolvedFont, character: char, needs_dotted_circle: bool) -> bool {
        self.with_face_data(font, |data, index| {
            supports(data, index, character, needs_dotted_circle)
        })
        .unwrap_or(false)
    }
}

pub fn supports(data: &[u8], index: u32, character: char, needs_dotted_circle: bool) -> bool {
    let Ok(font) = FontRef::from_index(data, index) else {
        return false;
    };
    if font
        .head()
        .is_ok_and(|head| head.flags().contains(Flags::LAST_RESORT_FONT))
    {
        return false;
    }
    let charmap = font.charmap();
    charmap.map(character).is_some() && (!needs_dotted_circle || charmap.map('\u{25cc}').is_some())
}

fn query_families(database: &Database, families: &[String]) -> Vec<ResolvedFont> {
    let mut seen = HashSet::new();
    families
        .iter()
        .filter_map(|family| {
            database.query(&Query {
                families: &[Family::Name(family)],
                ..Query::default()
            })
        })
        .filter(|id| seen.insert(*id))
        .map(|id| resolved_font(database, id))
        .collect()
}

fn resolved_font(database: &Database, id: fontdb::ID) -> ResolvedFont {
    ResolvedFont {
        handle: FontHandle(id),
        info: font_info(database, id),
    }
}

fn font_info(database: &Database, id: fontdb::ID) -> Arc<FontInfo> {
    let face = database.face(id).expect("a queried font face exists");
    let family = face
        .families
        .first()
        .map(|(family, _)| family.clone())
        .unwrap_or_else(|| face.post_script_name.clone());
    let style = match face.style {
        fontdb::Style::Normal => "Regular",
        fontdb::Style::Italic => "Italic",
        fontdb::Style::Oblique => "Oblique",
    }
    .to_owned();
    let version = database.with_face_data(id, font_version).flatten();

    Arc::new(FontInfo {
        family,
        style,
        version,
    })
}

fn font_version(data: &[u8], index: u32) -> Option<String> {
    FontRef::from_index(data, index)
        .ok()?
        .localized_strings(StringId::VERSION_STRING)
        .english_or_first()
        .map(|version| version.to_string())
}

pub fn fixture_font_info() -> Arc<FontInfo> {
    Arc::new(FontInfo {
        family: "Test Font".to_owned(),
        style: "Regular".to_owned(),
        version: None,
    })
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::{font_version, supports};
    use crate::glyph::{font::FontCollection, settings::GlyphPreviewSettings};

    #[rstest]
    #[case(include_bytes!("../../tests/fonts/outline.ttf"), 0, true, "Version 1.250")]
    #[case(include_bytes!("../../tests/fonts/collection.ttc"), 0, false, "Version 2.500")]
    #[case(include_bytes!("../../tests/fonts/collection.ttc"), 1, true, "Version 1.250")]
    fn reads_character_coverage_and_version_for_the_selected_face(
        #[case] data: &[u8],
        #[case] index: u32,
        #[case] dotted_circle: bool,
        #[case] version: &str,
    ) {
        assert!(supports(data, index, 'A', false));
        assert!(supports(data, index, '\u{3d000}', false));
        assert!(!supports(data, index, '\u{10ffff}', false));
        assert_eq!(supports(data, index, '\u{301}', true), dotted_circle);
        assert_eq!(font_version(data, index).as_deref(), Some(version));
    }

    #[rstest]
    #[case(b"invalid", 0)]
    #[case(include_bytes!("../../tests/fonts/outline.ttf"), 1)]
    #[case(include_bytes!("../../tests/fonts/collection.ttc"), 2)]
    fn rejects_invalid_font_data_and_face_indices(#[case] data: &[u8], #[case] index: u32) {
        assert!(!supports(data, index, 'A', false));
        assert_eq!(font_version(data, index), None);
    }

    #[test]
    fn last_resort_symbols_do_not_count_as_character_coverage() {
        assert!(!supports(
            include_bytes!("../../tests/fonts/last-resort.ttf"),
            0,
            'A',
            false
        ));
    }

    #[test]
    fn missing_configured_families_are_skipped() {
        let settings = GlyphPreviewSettings {
            font_families: vec!["A font family that does not exist".to_owned()],
            emoji_font_families: Vec::new(),
            ..GlyphPreviewSettings::default()
        };
        let fonts = FontCollection::new(&settings).unwrap();

        assert!(fonts.resolve('A', false).is_some());
    }

    #[test]
    fn system_default_resolves_ordinary_text_before_later_fallbacks() {
        let fonts = FontCollection::new(&GlyphPreviewSettings::default()).unwrap();
        let resolved = fonts.resolve('1', false).unwrap();
        let system_default = fonts.system_default.as_ref().unwrap();

        assert_eq!(resolved.handle, system_default.handle);
    }

    #[test]
    fn configured_family_is_checked_before_the_system_default() {
        let system = FontCollection::new(&GlyphPreviewSettings::default()).unwrap();
        let family = system.resolve('A', false).unwrap().info.family.clone();
        let configured = FontCollection::new(&GlyphPreviewSettings {
            font_families: vec![family],
            ..GlyphPreviewSettings::default()
        })
        .unwrap();

        assert_eq!(
            configured.resolve('A', false).unwrap().handle,
            configured.preferred[0].handle
        );
    }
}
