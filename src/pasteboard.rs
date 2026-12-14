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

const MAX_TEXT_BYTES: usize = 1024 * 1024;
const MAX_URL_BYTES: usize = 64 * 1024;
const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;
const MAX_IMAGE_PIXELS: usize = 16 * 1024 * 1024;
const MAX_FILE_COUNT: usize = 256;
const MAX_FILE_PATH_BYTES: usize = 16 * 1024;
const MAX_FILE_PATHS_BYTES: usize = 1024 * 1024;

enum PasteboardRead<T> {
    Missing,
    Rejected,
    Value(T),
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
        match Self::read_files() {
            PasteboardRead::Value(files) if !files.is_empty() => {
                return Some(PasteboardItem::Files(files));
            }
            PasteboardRead::Rejected => return None,
            PasteboardRead::Missing | PasteboardRead::Value(_) => {}
        }

        if let Some(colour) = Self::read_colour() {
            return Some(PasteboardItem::Colour(colour));
        }

        match Self::read_url() {
            PasteboardRead::Value(url) => return Some(PasteboardItem::Urls(url)),
            PasteboardRead::Rejected => return None,
            PasteboardRead::Missing => {}
        }

        match Self::read_image() {
            PasteboardRead::Value(image) => return Some(PasteboardItem::Image(image)),
            PasteboardRead::Rejected => return None,
            PasteboardRead::Missing => {}
        }

        match Self::read_string() {
            PasteboardRead::Value(text) => Some(PasteboardItem::Text(text)),
            PasteboardRead::Missing | PasteboardRead::Rejected => None,
        }
    }

    pub(crate) fn change_count() -> isize {
        NSPasteboard::generalPasteboard().changeCount()
    }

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

    fn read_string() -> PasteboardRead<String> {
        let pasteboard = NSPasteboard::generalPasteboard();
        let pasteboard_classes: Retained<NSArray<AnyClass>> =
            NSArray::from_slice(&[NSString::class()]);

        let Some(objects) =
            (unsafe { pasteboard.readObjectsForClasses_options(&pasteboard_classes, None) })
        else {
            return PasteboardRead::Missing;
        };
        let Some(value) = objects
            .firstObject()
            .and_then(|value| value.downcast_ref::<NSString>())
        else {
            return PasteboardRead::Missing;
        };

        Self::copy_bounded_string(value, MAX_TEXT_BYTES)
    }

    fn read_image() -> PasteboardRead<Vec<u8>> {
        let pasteboard = NSPasteboard::generalPasteboard();

        if let Some(data) = unsafe { pasteboard.dataForType(NSPasteboardTypePNG) } {
            if !Self::image_data_is_bounded(&data, ImageFormat::Png) {
                return PasteboardRead::Rejected;
            }
            return PasteboardRead::Value(data.to_vec());
        }

        let Some(tiff) = (unsafe { pasteboard.dataForType(NSPasteboardTypeTIFF) }) else {
            return PasteboardRead::Missing;
        };
        if !Self::image_data_is_bounded(&tiff, ImageFormat::Tiff) {
            return PasteboardRead::Rejected;
        }

        let Some(rep) = NSBitmapImageRep::imageRepWithData(&tiff) else {
            return PasteboardRead::Missing;
        };
        if !dimensions_are_bounded(rep.pixelsWide(), rep.pixelsHigh()) {
            return PasteboardRead::Rejected;
        }
        let Some(png) = (unsafe {
            rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
        }) else {
            return PasteboardRead::Missing;
        };
        if png.length() > MAX_IMAGE_BYTES {
            return PasteboardRead::Rejected;
        }

        PasteboardRead::Value(png.to_vec())
    }

    fn read_files() -> PasteboardRead<Vec<PathBuf>> {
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
            let Some(path) = object
                .downcast_ref::<NSURL>()
                .and_then(|url| url.path())
            else {
                continue;
            };
            let path_bytes = path.lengthOfBytesUsingEncoding(NSUTF8StringEncoding);
            let Some(new_total) = total_bytes.checked_add(path_bytes) else {
                return PasteboardRead::Rejected;
            };
            if files.len() >= MAX_FILE_COUNT
                || path_bytes > MAX_FILE_PATH_BYTES
                || new_total > MAX_FILE_PATHS_BYTES
            {
                return PasteboardRead::Rejected;
            }
            total_bytes = new_total;
            files.push(PathBuf::from(path.to_string()));
        }

        PasteboardRead::Value(files)
    }

    fn read_url() -> PasteboardRead<String> {
        let pasteboard = NSPasteboard::generalPasteboard();
        let pasteboard_classes: Retained<NSArray<AnyClass>> =
            NSArray::from_slice(&[NSURL::class()]);

        let Some(objects) =
            (unsafe { pasteboard.readObjectsForClasses_options(&pasteboard_classes, None) })
        else {
            return PasteboardRead::Missing;
        };
        let Some(url) = objects
            .firstObject()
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

        Self::copy_bounded_string(&url, MAX_URL_BYTES)
    }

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

    fn copy_bounded_string(value: &NSString, max_bytes: usize) -> PasteboardRead<String> {
        if value.lengthOfBytesUsingEncoding(NSUTF8StringEncoding) > max_bytes {
            PasteboardRead::Rejected
        } else {
            PasteboardRead::Value(value.to_string())
        }
    }

    fn image_data_is_bounded(data: &NSData, format: ImageFormat) -> bool {
        if data.length() > MAX_IMAGE_BYTES {
            return false;
        }

        let bytes = unsafe {
            std::slice::from_raw_parts(data.bytes().cast::<u8>(), data.length())
        };
        format.dimensions(bytes).is_some_and(|(width, height)| {
            dimensions_are_bounded(width as isize, height as isize)
        })
    }
}

#[derive(Clone, Copy)]
enum ImageFormat {
    Png,
    Tiff,
}

impl ImageFormat {
    fn dimensions(self, bytes: &[u8]) -> Option<(usize, usize)> {
        match self {
            ImageFormat::Png => png_dimensions(bytes),
            ImageFormat::Tiff => tiff_dimensions(bytes),
        }
    }
}

fn dimensions_are_bounded(width: isize, height: isize) -> bool {
    let (Ok(width), Ok(height)) = (usize::try_from(width), usize::try_from(height)) else {
        return false;
    };
    width > 0
        && height > 0
        && width
            .checked_mul(height)
            .is_some_and(|pixels| pixels <= MAX_IMAGE_PIXELS)
}

fn png_dimensions(bytes: &[u8]) -> Option<(usize, usize)> {
    const PNG_HEADER: &[u8; 16] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR";
    if bytes.get(..PNG_HEADER.len())? != PNG_HEADER {
        return None;
    }

    let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?) as usize;
    let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?) as usize;
    Some((width, height))
}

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
    entries_start.checked_add(entries_bytes).filter(|end| *end <= bytes.len())?;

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
    fn parses_bounded_png_dimensions() {
        let mut png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR".to_vec();
        png.extend_from_slice(&640u32.to_be_bytes());
        png.extend_from_slice(&480u32.to_be_bytes());

        assert_eq!(png_dimensions(&png), Some((640, 480)));
        assert!(dimensions_are_bounded(640, 480));
        assert!(!dimensions_are_bounded(5000, 5000));
        assert!(!dimensions_are_bounded(usize::MAX as isize, 2));
    }

    #[test]
    fn parses_bounded_tiff_dimensions() {
        let tiff = [
            b'I', b'I', 42, 0, 8, 0, 0, 0, 2, 0, 0, 1, 4, 0, 1, 0, 0, 0, 0x80, 2, 0, 0,
            1, 1, 4, 0, 1, 0, 0, 0, 0xe0, 1, 0, 0,
        ];

        assert_eq!(tiff_dimensions(&tiff), Some((640, 480)));
        assert_eq!(tiff_dimensions(b"not a tiff"), None);
    }
}
