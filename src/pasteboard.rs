//! The clipboard related code
use std::path::PathBuf;

use objc2::{
    ClassType,
    rc::Retained,
    runtime::{AnyClass, ProtocolObject},
};
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSColor, NSColorSpace, NSPasteboard, NSPasteboardItem,
    NSPasteboardTypePNG, NSPasteboardTypeTIFF, NSPasteboardURLReadingFileURLsOnlyKey,
    NSPasteboardWriting,
};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSNumber, NSString, NSURL};

/// Colour data
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    /// The red value
    pub r: f64,
    /// The green value
    pub g: f64,
    /// The blue value
    pub b: f64,
    /// The alpha value
    pub a: f64,
}

/// An item that was either retrieved from the clipboard, or wants to be written to the clipboard
#[derive(PartialEq, Clone, Debug)]
pub enum PasteboardItem {
    /// A set of paths
    Files(Vec<PathBuf>),
    /// An image's bytes
    Image(Vec<u8>),
    /// Regular text
    Text(String),
    /// URL / links
    Urls(String),
    /// A colour
    Colour(Rgba),
}

impl PasteboardItem {
    /// Get what's currently in the clipboard
    pub fn get_current_pasteboard_item() -> Option<Self> {
        let pasteboard = NSPasteboard::generalPasteboard();
        if let Some(files) = Self::read_files(&pasteboard)
            && !files.is_empty()
        {
            Some(PasteboardItem::Files(files))
        } else if let Some(colour) = Self::read_colour(&pasteboard) {
            Some(PasteboardItem::Colour(colour))
        } else if let Some(url) = Self::read_url(&pasteboard) {
            Some(PasteboardItem::Urls(url))
        } else if let Some(image) = Self::read_image(&pasteboard) {
            Some(PasteboardItem::Image(image))
        } else {
            Self::read_string(&pasteboard).map(PasteboardItem::Text)
        }
    }

    /// Write this item to the clipboard
    pub fn write_to_clipboard(&self) {
        let pasteboard = NSPasteboard::generalPasteboard();
        pasteboard.clearContents();

        let arr: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = match self {
            PasteboardItem::Files(files) => files
                .iter()
                .filter_map(|path| NSURL::from_path(path, path.is_dir(), None))
                .map(ProtocolObject::from_retained)
                .collect(),
            PasteboardItem::Text(str) | PasteboardItem::Urls(str) => {
                vec![ProtocolObject::from_retained(NSString::from_str(str))]
            }
            PasteboardItem::Colour(clr) => {
                vec![ProtocolObject::from_retained(
                    NSColor::colorWithRed_green_blue_alpha(clr.r, clr.g, clr.b, clr.a),
                )]
            }
            PasteboardItem::Image(bytes) => {
                let item = NSPasteboardItem::new();
                let data = NSData::with_bytes(bytes.as_slice());
                unsafe { item.setData_forType(&data, NSPasteboardTypePNG) };
                vec![ProtocolObject::from_retained(item)]
            }
        };

        // clear the contents to increment the change count
        pasteboard.clearContents();
        pasteboard.writeObjects(&NSArray::from_retained_slice(&arr));
    }

    fn read_string(pasteboard: &Retained<NSPasteboard>) -> Option<String> {
        let pasteboard_classes: Retained<NSArray<AnyClass>> =
            NSArray::from_slice(&[NSString::class()]);

        unsafe { pasteboard.readObjectsForClasses_options(&pasteboard_classes, None) }?
            .firstObject()?
            .downcast_ref::<NSString>()
            .map(|x| x.to_string())
    }

    fn read_image(pasteboard: &Retained<NSPasteboard>) -> Option<Vec<u8>> {
        if let Some(data) = unsafe { pasteboard.dataForType(NSPasteboardTypePNG) } {
            return Some(data.to_vec());
        }

        let tiff = unsafe { pasteboard.dataForType(NSPasteboardTypeTIFF) }?;
        let rep = NSBitmapImageRep::imageRepWithData(&tiff)?;
        let png = unsafe {
            rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
        }?;

        Some(png.to_vec())
    }

    fn read_files(pasteboard: &Retained<NSPasteboard>) -> Option<Vec<PathBuf>> {
        let pasteboard_classes = NSArray::from_slice(&[NSURL::class()]);

        let key = unsafe { NSPasteboardURLReadingFileURLsOnlyKey };
        let yes = NSNumber::new_bool(true);
        let options = NSDictionary::from_slices(&[key], &[yes.as_ref()]);

        Some(unsafe {
            pasteboard
                .readObjectsForClasses_options(&pasteboard_classes, Some(&options))
                .iter()
                .filter_map(|arr| {
                    let url = arr.downcast_ref::<NSURL>()?;
                    Some(PathBuf::from(url.path()?.to_string()))
                })
                .collect()
        })
    }

    fn read_url(pasteboard: &Retained<NSPasteboard>) -> Option<String> {
        let pasteboard_classes: Retained<NSArray<AnyClass>> =
            NSArray::from_slice(&[NSURL::class()]);

        unsafe { pasteboard.readObjectsForClasses_options(&pasteboard_classes, None) }?
            .firstObject()?
            .downcast_ref::<NSURL>()
            .and_then(|x| {
                if x.isFileURL() {
                    None
                } else {
                    x.absoluteString().map(|s| s.to_string())
                }
            })
    }

    fn read_colour(pasteboard: &Retained<NSPasteboard>) -> Option<Rgba> {
        let pasteboard_classes: Retained<NSArray<AnyClass>> =
            NSArray::from_slice(&[NSColor::class()]);

        unsafe { pasteboard.readObjectsForClasses_options(&pasteboard_classes, None) }?
            .firstObject()?
            .downcast_ref::<NSColor>()
            .and_then(|x| x.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()))
            .map(|x| Rgba {
                r: x.redComponent(),
                g: x.greenComponent(),
                b: x.blueComponent(),
                a: x.alphaComponent(),
            })
    }
}
