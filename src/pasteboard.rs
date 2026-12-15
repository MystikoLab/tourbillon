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
use objc2_foundation::{
    NSArray, NSData, NSDictionary, NSNumber, NSString, NSURL, NSUTF8StringEncoding,
};

/// Clipboard read and history limits. Oversized reads are discarded.
/// History evicts the oldest entries when an accepted item exceeds the remaining budget.
#[derive(Clone, Copy, Debug)]
pub struct ClipboardLimits {
    /// History entries retained, default 100. Zero disables retention.
    pub max_history_items: usize,
    /// Total history payload in bytes, default 32 MiB.
    pub max_history_bytes: usize,
    /// UTF-8 bytes per text item, default 1 MiB.
    pub max_text_bytes: usize,
    /// UTF-8 bytes per URL, default 64 KiB.
    pub max_url_bytes: usize,
    /// Encoded bytes per image, including converted PNGs, default 8 MiB.
    pub max_image_bytes: usize,
    /// Pixels per image, default 16,777,216.
    pub max_image_pixels: usize,
    /// Paths per file list, default 256.
    pub max_file_count: usize,
    /// UTF-8 bytes per file path, default 16 KiB.
    pub max_file_path_bytes: usize,
    /// Combined UTF-8 bytes per file list, default 1 MiB.
    pub max_file_paths_bytes: usize,
}

impl Default for ClipboardLimits {
    /// Use the standard clipboard budgets.
    fn default() -> Self {
        Self {
            max_history_items: 100,
            max_history_bytes: 32 * 1024 * 1024,
            max_text_bytes: 1024 * 1024,
            max_url_bytes: 64 * 1024,
            max_image_bytes: 8 * 1024 * 1024,
            max_image_pixels: 16 * 1024 * 1024,
            max_file_count: 256,
            max_file_path_bytes: 16 * 1024,
            max_file_paths_bytes: 1024 * 1024,
        }
    }
}

enum PasteboardRead<T> {
    Missing,
    Rejected,
    Value(T),
}

impl<T> PasteboardRead<T> {
    /// Try the next representation only when this one is absent.
    fn select(
        self,
        item: impl FnOnce(T) -> PasteboardItem,
        next: impl FnOnce() -> Option<PasteboardItem>,
    ) -> Option<PasteboardItem> {
        match self {
            Self::Value(value) => Some(item(value)),
            Self::Rejected => None,
            Self::Missing => next(),
        }
    }
}

/// Colour data
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

/// An item that was either retrieved from the clipboard, or wants to be written to the clipboard
#[derive(PartialEq, Clone, Debug)]
pub enum PasteboardItem {
    Files(Vec<PathBuf>),
    Image(Vec<u8>),
    Text(String),
    Urls(String),
    Colour(Rgba),
}

impl PasteboardItem {
    /// Get what's currently in the clipboard
    pub fn get_current_pasteboard_item() -> Option<Self> {
        Self::get_current_pasteboard_item_with_limits(&ClipboardLimits::default())
    }

    /// Read the preferred representation, stopping if it exceeds the supplied limits.
    pub fn get_current_pasteboard_item_with_limits(limits: &ClipboardLimits) -> Option<Self> {
        Self::read_files(limits).select(Self::Files, || {
            Self::read_colour().map(Self::Colour).or_else(|| {
                Self::read_url(limits).select(Self::Urls, || {
                    Self::read_image(limits).select(Self::Image, || {
                        Self::read_string(limits).select(Self::Text, || None)
                    })
                })
            })
        })
    }

    /// Read the general pasteboard generation counter.
    pub(crate) fn get_change_count() -> isize {
        NSPasteboard::generalPasteboard().changeCount()
    }

    /// Return the payload size in bytes, or None on overflow.
    pub(crate) fn retained_bytes(&self) -> Option<usize> {
        match self {
            PasteboardItem::Files(files) => files.iter().try_fold(0usize, |total, path| {
                total.checked_add(path.as_os_str().len())
            }),
            PasteboardItem::Image(bytes) => Some(bytes.len()),
            PasteboardItem::Text(text) | PasteboardItem::Urls(text) => Some(text.len()),
            PasteboardItem::Colour(_) => Some(std::mem::size_of::<Rgba>()),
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

        pasteboard.writeObjects(&NSArray::from_retained_slice(&arr));
    }

    /// Read text within the UTF-8 byte budget.
    fn read_string(limits: &ClipboardLimits) -> PasteboardRead<String> {
        let pasteboard = NSPasteboard::generalPasteboard();
        let pasteboard_classes: Retained<NSArray<AnyClass>> =
            NSArray::from_slice(&[NSString::class()]);

        let Some(objects) =
            (unsafe { pasteboard.readObjectsForClasses_options(&pasteboard_classes, None) })
        else {
            return PasteboardRead::Missing;
        };
        let first = objects.firstObject();
        let Some(value) = first
            .as_deref()
            .and_then(|value| value.downcast_ref::<NSString>())
        else {
            return PasteboardRead::Missing;
        };

        Self::copy_bounded_string(value, limits.max_text_bytes)
    }

    /// Read bounded PNG data or convert a bounded TIFF to PNG.
    fn read_image(limits: &ClipboardLimits) -> PasteboardRead<Vec<u8>> {
        let pasteboard = NSPasteboard::generalPasteboard();

        if let Some(data) = unsafe { pasteboard.dataForType(NSPasteboardTypePNG) } {
            if !Self::image_data_is_bounded(&data, ImageFormat::Png, limits) {
                return PasteboardRead::Rejected;
            }
            return PasteboardRead::Value(data.to_vec());
        }

        let Some(tiff) = (unsafe { pasteboard.dataForType(NSPasteboardTypeTIFF) }) else {
            return PasteboardRead::Missing;
        };
        if !Self::image_data_is_bounded(&tiff, ImageFormat::Tiff, limits) {
            return PasteboardRead::Rejected;
        }

        let Some(rep) = NSBitmapImageRep::imageRepWithData(&tiff) else {
            return PasteboardRead::Missing;
        };
        if !dimensions_are_bounded(rep.pixelsWide(), rep.pixelsHigh(), limits.max_image_pixels) {
            return PasteboardRead::Rejected;
        }
        let Some(png) = (unsafe {
            rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
        }) else {
            return PasteboardRead::Missing;
        };
        if png.length() > limits.max_image_bytes {
            return PasteboardRead::Rejected;
        }

        PasteboardRead::Value(png.to_vec())
    }

    /// Collect file paths within the individual and combined limits.
    fn read_files(limits: &ClipboardLimits) -> PasteboardRead<Vec<PathBuf>> {
        let pasteboard = NSPasteboard::generalPasteboard();
        let pasteboard_classes = NSArray::from_slice(&[NSURL::class()]);

        let key = unsafe { NSPasteboardURLReadingFileURLsOnlyKey };
        let yes = NSNumber::new_bool(true);
        let options = NSDictionary::from_slices(&[key], &[yes.as_ref()]);

        let Some(objects) = (unsafe {
            pasteboard.readObjectsForClasses_options(&pasteboard_classes, Some(&options))
        }) else {
            return PasteboardRead::Missing;
        };

        let mut files = Vec::new();
        let mut total_bytes = 0usize;
        for object in objects.iter() {
            let Some(path) = object.downcast_ref::<NSURL>().and_then(|url| url.path()) else {
                continue;
            };
            let path_bytes = path.lengthOfBytesUsingEncoding(NSUTF8StringEncoding);
            let Some(new_total) = total_bytes.checked_add(path_bytes) else {
                return PasteboardRead::Rejected;
            };
            if files.len() >= limits.max_file_count
                || path_bytes > limits.max_file_path_bytes
                || new_total > limits.max_file_paths_bytes
            {
                return PasteboardRead::Rejected;
            }
            total_bytes = new_total;
            files.push(PathBuf::from(path.to_string()));
        }

        if files.is_empty() {
            PasteboardRead::Missing
        } else {
            PasteboardRead::Value(files)
        }
    }

    /// Read a non-file URL within the URL budget.
    fn read_url(limits: &ClipboardLimits) -> PasteboardRead<String> {
        let pasteboard = NSPasteboard::generalPasteboard();
        let pasteboard_classes: Retained<NSArray<AnyClass>> =
            NSArray::from_slice(&[NSURL::class()]);

        let Some(objects) =
            (unsafe { pasteboard.readObjectsForClasses_options(&pasteboard_classes, None) })
        else {
            return PasteboardRead::Missing;
        };
        let first = objects.firstObject();
        let Some(url) = first
            .as_deref()
            .and_then(|value| value.downcast_ref::<NSURL>())
        else {
            return PasteboardRead::Missing;
        };
        if url.isFileURL() {
            return PasteboardRead::Missing;
        }
        let Some(url) = url.absoluteString() else {
            return PasteboardRead::Missing;
        };

        Self::copy_bounded_string(&url, limits.max_url_bytes)
    }

    /// Read the first colour in the sRGB colour space.
    fn read_colour() -> Option<Rgba> {
        let pasteboard = NSPasteboard::generalPasteboard();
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

    /// Check the encoded length before copying a Foundation string.
    fn copy_bounded_string(value: &NSString, max_bytes: usize) -> PasteboardRead<String> {
        if value.lengthOfBytesUsingEncoding(NSUTF8StringEncoding) > max_bytes {
            PasteboardRead::Rejected
        } else {
            PasteboardRead::Value(value.to_string())
        }
    }

    /// Check encoded size and header dimensions before decoding.
    fn image_data_is_bounded(data: &NSData, format: ImageFormat, limits: &ClipboardLimits) -> bool {
        if data.length() > limits.max_image_bytes {
            return false;
        }

        let bytes = data.to_vec();
        format.dimensions(&bytes).is_some_and(|(width, height)| {
            dimensions_are_bounded(width as isize, height as isize, limits.max_image_pixels)
        })
    }
}

#[derive(Clone, Copy)]
enum ImageFormat {
    Png,
    Tiff,
}

impl ImageFormat {
    /// Read dimensions from the encoded image header.
    fn dimensions(self, bytes: &[u8]) -> Option<(usize, usize)> {
        match self {
            ImageFormat::Png => png_dimensions(bytes),
            ImageFormat::Tiff => tiff_dimensions(bytes),
        }
    }
}

/// Check that both dimensions are positive and fit the pixel budget.
fn dimensions_are_bounded(width: isize, height: isize, max_pixels: usize) -> bool {
    let (Ok(width), Ok(height)) = (usize::try_from(width), usize::try_from(height)) else {
        return false;
    };
    width > 0
        && height > 0
        && width
            .checked_mul(height)
            .is_some_and(|pixels| pixels <= max_pixels)
}

/// Read the dimensions from a PNG IHDR chunk.
fn png_dimensions(bytes: &[u8]) -> Option<(usize, usize)> {
    const PNG_HEADER: &[u8; 16] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR";
    if bytes.get(..PNG_HEADER.len())? != PNG_HEADER {
        return None;
    }

    let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?) as usize;
    let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?) as usize;
    Some((width, height))
}

/// Read the width and height entries from the first TIFF image directory.
fn tiff_dimensions(bytes: &[u8]) -> Option<(usize, usize)> {
    let little_endian = match bytes.get(..4)? {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => return None,
    };
    let read_u16 = |offset: usize| {
        let raw: [u8; 2] = bytes.get(offset..offset.checked_add(2)?)?.try_into().ok()?;
        Some(if little_endian {
            u16::from_le_bytes(raw)
        } else {
            u16::from_be_bytes(raw)
        })
    };
    let read_u32 = |offset: usize| {
        let raw: [u8; 4] = bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?;
        Some(if little_endian {
            u32::from_le_bytes(raw)
        } else {
            u32::from_be_bytes(raw)
        })
    };

    let ifd_offset = usize::try_from(read_u32(4)?).ok()?;
    let entry_count = usize::from(read_u16(ifd_offset)?);
    let entries_start = ifd_offset.checked_add(2)?;
    let entries_bytes = entry_count.checked_mul(12)?;
    entries_start
        .checked_add(entries_bytes)
        .filter(|end| *end <= bytes.len())?;

    let mut width = None;
    let mut height = None;
    for index in 0..entry_count {
        let entry = entries_start.checked_add(index.checked_mul(12)?)?;
        let tag = read_u16(entry)?;
        if tag != 256 && tag != 257 {
            continue;
        }

        let field_type = read_u16(entry.checked_add(2)?)?;
        let count = read_u32(entry.checked_add(4)?)?;
        if count != 1 {
            return None;
        }
        let value_offset = entry.checked_add(8)?;
        let value = match field_type {
            3 => usize::from(read_u16(value_offset)?),
            4 => usize::try_from(read_u32(value_offset)?).ok()?,
            _ => return None,
        };
        if tag == 256 {
            width = Some(value);
        } else {
            height = Some(value);
        }
    }

    Some((width?, height?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_missing_formats_try_the_fallback() {
        let fallback = || Some(PasteboardItem::Text(String::from("fallback")));
        assert_eq!(
            PasteboardRead::Missing.select(PasteboardItem::Text, fallback),
            fallback()
        );
        assert_eq!(
            PasteboardRead::Rejected.select(PasteboardItem::Text, || panic!("unexpected fallback")),
            None
        );
    }

    #[test]
    fn parses_bounded_png_dimensions() {
        let mut png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR".to_vec();
        png.extend_from_slice(&640u32.to_be_bytes());
        png.extend_from_slice(&480u32.to_be_bytes());

        assert_eq!(png_dimensions(&png), Some((640, 480)));
        assert!(dimensions_are_bounded(
            640,
            480,
            ClipboardLimits::default().max_image_pixels
        ));
        assert!(!dimensions_are_bounded(
            5000,
            5000,
            ClipboardLimits::default().max_image_pixels
        ));
        assert!(!dimensions_are_bounded(
            usize::MAX as isize,
            2,
            ClipboardLimits::default().max_image_pixels
        ));
    }

    #[test]
    fn parses_bounded_tiff_dimensions() {
        let tiff = [
            b'I', b'I', 42, 0, 8, 0, 0, 0, 2, 0, 0, 1, 4, 0, 1, 0, 0, 0, 0x80, 2, 0, 0, 1, 1, 4, 0,
            1, 0, 0, 0, 0xe0, 1, 0, 0,
        ];

        assert_eq!(tiff_dimensions(&tiff), Some((640, 480)));
        assert_eq!(tiff_dimensions(b"not a tiff"), None);
    }
}
