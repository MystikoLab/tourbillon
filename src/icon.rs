//! Different types of icons and functions for retrieving them

use std::path::PathBuf;

use objc2_app_kit::{
    NSFontWeightBlack, NSFontWeightBold, NSFontWeightHeavy, NSFontWeightLight, NSFontWeightMedium,
    NSFontWeightRegular, NSFontWeightSemibold, NSFontWeightUltraLight, NSImage,
    NSImageSymbolConfiguration, NSImageSymbolScale, NSWorkspace,
};
use objc2_foundation::NSString;

/// A type of an Icon
pub enum Icon {
    /// SFSymbol and it's code.
    SFSymbol(SFSymbolConfiguration),
    /// Raw bytes of the image
    Bytes(Vec<u8>),
    /// The icon for a specific path
    Path(PathBuf),
}

/// The configuration for an SFSymbol
#[derive(Default)]
pub struct SFSymbolConfiguration {
    /// The name of the SFSymbol, e.g. square.and.arrow.up
    pub name: String,

    /// How big the sf symbol should be ()
    pub size: f64,
    /// The font weight for the symbol
    pub font_weight: SFSymbolFontWeights,
    /// The colour for the symbol (rgba)
    pub colour: (f64, f64, f64, f64),
    /// What the symbol's screen reader value should be
    pub accessibility_description: Option<String>,
    /// How much the symbol should be scaled
    pub scale: SFSymbolScale,
}

impl SFSymbolConfiguration {
    /// The default SFSymbol Configuration
    pub fn new(name: String) -> SFSymbolConfiguration {
        SFSymbolConfiguration {
            name,
            ..Default::default()
        }
    }
}

/// How much the SFSymbol should be scaled
#[derive(Default)]
pub enum SFSymbolScale {
    /// Small
    Small,
    /// Medium
    #[default]
    Medium,
    /// Large
    Large,
}

impl From<SFSymbolScale> for NSImageSymbolScale {
    fn from(val: SFSymbolScale) -> Self {
        match val {
            SFSymbolScale::Small => NSImageSymbolScale::Small,
            SFSymbolScale::Medium => NSImageSymbolScale::Medium,
            SFSymbolScale::Large => NSImageSymbolScale::Large,
        }
    }
}

/// SFSymbol's font weight
#[derive(Default)]
pub enum SFSymbolFontWeights {
    /// Ultralight (thinnest)
    UltraLight,
    /// Thin (thicker than ultra light)
    Thin,
    /// Light (thicker than thin)
    Light,
    /// Regular (thicker than light)
    #[default]
    Regular,
    /// Medium (thicker than regular)
    Medium,
    /// Semibold (thicker than medium)
    Semibold,
    /// Bold (thicker than Semibold)
    Bold,
    /// Heavy (thicker than bold)
    Heavy,
    /// Black (thickest, and thicker than heavy)
    Black,
}

impl From<SFSymbolFontWeights> for f64 {
    fn from(val: SFSymbolFontWeights) -> Self {
        unsafe {
            match val {
                SFSymbolFontWeights::UltraLight => NSFontWeightUltraLight,
                SFSymbolFontWeights::Thin => NSFontWeightUltraLight,
                SFSymbolFontWeights::Light => NSFontWeightLight,
                SFSymbolFontWeights::Regular => NSFontWeightRegular,
                SFSymbolFontWeights::Medium => NSFontWeightMedium,
                SFSymbolFontWeights::Semibold => NSFontWeightSemibold,
                SFSymbolFontWeights::Bold => NSFontWeightBold,
                SFSymbolFontWeights::Heavy => NSFontWeightHeavy,
                SFSymbolFontWeights::Black => NSFontWeightBlack,
            }
        }
    }
}

impl Icon {
    /// Convert this icon into bytes of an image (SFSymbols are in tiff representation)
    pub fn to_image(self) -> Option<Vec<u8>> {
        match self {
            Icon::Bytes(bytes) => Some(bytes),
            Icon::SFSymbol(sf_symbol) => {
                let base_ns_image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
                    &NSString::from_str(&sf_symbol.name),
                    None,
                )?;

                let conf = NSImageSymbolConfiguration::configurationWithPointSize_weight_scale(
                    sf_symbol.size,
                    sf_symbol.font_weight.into(),
                    sf_symbol.scale.into(),
                );

                base_ns_image
                    .imageWithSymbolConfiguration(&conf)?
                    .TIFFRepresentation()
                    .map(|x| x.to_vec())
            }
            Icon::Path(path) => NSWorkspace::sharedWorkspace()
                .iconForFile(&NSString::from_str(path.to_str().unwrap_or_default()))
                .TIFFRepresentation()
                .map(|x| x.to_vec()),
        }
    }
}
