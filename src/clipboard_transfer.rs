//! Private clipboard data survives document switches and separate Studio instances.
//! Keep original compressed bytes instead of PNG re-encoding or JSON byte arrays.
use crate::{duplex::BackImage, studio_clipboard::ArtworkCopy};
use base64::Engine as _;

const MAGIC: &[u8] = b"MC630-TRANSFER\x01";
const MAX_HEADER: usize = 16_000_000;
const MAX_SOURCE: usize = 30_000_000;
const MAX_TRANSFER: usize = MAX_HEADER + MAX_SOURCE + 64;

#[derive(serde::Serialize, serde::Deserialize)]
enum Header {
    Artwork {
        layout: mc630_plt_studio::sheet::Layout,
        indices: Vec<usize>,
    },
    Back {
        name: String,
        rect: [f64; 4],
        angle: f64,
        flip_x: bool,
        flip_y: bool,
    },
}
pub enum Transfer {
    Artwork(ArtworkCopy),
    Back(BackImage),
}
impl Transfer {
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let (header, source) = match self {
            Self::Artwork(copy) => (
                Header::Artwork {
                    layout: copy.layout.clone(),
                    indices: copy.indices.clone(),
                },
                std::borrow::Cow::Borrowed(copy.source.as_slice()),
            ),
            Self::Back(item) => (
                Header::Back {
                    name: item.name.clone(),
                    rect: item.rect,
                    angle: item.angle,
                    flip_x: item.flip_x,
                    flip_y: item.flip_y,
                },
                std::borrow::Cow::Owned(
                    base64::engine::general_purpose::STANDARD
                        .decode(&*item.image_base64)
                        .map_err(|e| e.to_string())?,
                ),
            ),
        };
        let header = serde_json::to_vec(&header).map_err(|e| e.to_string())?;
        if header.len() > MAX_HEADER || source.len() > MAX_SOURCE {
            return Err("Copied artwork exceeds the clipboard size limit.".into());
        }
        let mut data = Vec::with_capacity(MAGIC.len() + 8 + header.len() + source.len());
        data.extend_from_slice(MAGIC);
        data.extend_from_slice(&(header.len() as u32).to_le_bytes());
        data.extend_from_slice(&(source.len() as u32).to_le_bytes());
        data.extend(header);
        data.extend_from_slice(&source);
        Ok(data)
    }
    pub fn decode(data: &[u8]) -> Result<Self, String> {
        let invalid = || "Invalid Studio clipboard data.".to_owned();
        if data.len() > MAX_TRANSFER || !data.starts_with(MAGIC) {
            return Err(invalid());
        }
        let data = &data[MAGIC.len()..];
        if data.len() < 8 {
            return Err(invalid());
        }
        let h = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
        let s = u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize;
        if h > MAX_HEADER || s > MAX_SOURCE || 8 + h + s > data.len() {
            return Err(invalid());
        }
        let header: Header = serde_json::from_slice(&data[8..8 + h]).map_err(|_| invalid())?;
        let source = &data[8 + h..8 + h + s];
        match header {
            Header::Artwork { layout, indices } => {
                if indices.is_empty()
                    || indices.len() > 24
                    || indices.iter().any(|i| *i >= layout.count)
                    || layout.count > 1000
                {
                    return Err(invalid());
                }
                layout.editor_items()?;
                layout.validate_manual_cut_paths()?;
                Ok(Self::Artwork(ArtworkCopy {
                    source: source.to_vec(),
                    layout,
                    indices,
                }))
            }
            Header::Back {
                name,
                rect,
                angle,
                flip_x,
                flip_y,
            } => {
                if !angle.is_finite()
                    || rect.iter().any(|v| !v.is_finite() || v.abs() > 100_000.)
                    || rect[2] < 0.1
                    || rect[3] < 0.1
                {
                    return Err(invalid());
                }
                Ok(Self::Back(BackImage {
                    name,
                    rect,
                    angle,
                    flip_x,
                    flip_y,
                    image_base64: base64::engine::general_purpose::STANDARD
                        .encode(source)
                        .into(),
                }))
            }
        }
    }
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::ptr::null_mut;
    use windows_sys::Win32::{
        Foundation::GlobalFree,
        System::{DataExchange::*, Memory::*},
    };
    struct Open;
    impl Open {
        fn new() -> Result<Self, String> {
            for _ in 0..5 {
                if unsafe { OpenClipboard(null_mut()) } != 0 {
                    return Ok(Self);
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Err("Clipboard is busy. Try Copy/Paste again.".into())
        }
    }
    impl Drop for Open {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }
    fn format() -> Result<u32, String> {
        let name: Vec<u16> = "MC630 Studio Artwork v1\0".encode_utf16().collect();
        let value = unsafe { RegisterClipboardFormatW(name.as_ptr()) };
        if value == 0 {
            Err("Cannot register Studio clipboard format.".into())
        } else {
            Ok(value)
        }
    }
    pub fn write(data: &[u8]) -> Result<(), String> {
        let format = format()?;
        let _open = Open::new()?;
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, data.len());
            if memory.is_null() {
                return Err("Cannot allocate clipboard memory.".into());
            }
            let pointer = GlobalLock(memory);
            if pointer.is_null() {
                GlobalFree(memory);
                return Err("Cannot access clipboard memory.".into());
            }
            std::ptr::copy_nonoverlapping(data.as_ptr(), pointer.cast(), data.len());
            GlobalUnlock(memory);
            // Add a private format to the text/bitmap already set by arboard.
            // Never empty the clipboard here: Back copies keep their bitmap.
            if SetClipboardData(format, memory).is_null() {
                GlobalFree(memory);
                return Err("Cannot store Studio clipboard data.".into());
            }
        }
        Ok(())
    }
    pub fn read() -> Result<Option<Vec<u8>>, String> {
        let format = format()?;
        let _open = Open::new()?;
        unsafe {
            let memory = GetClipboardData(format);
            if memory.is_null() {
                return Ok(None);
            }
            let len = GlobalSize(memory);
            if len == 0 || len > MAX_TRANSFER {
                return Err("Invalid Studio clipboard size.".into());
            }
            let pointer = GlobalLock(memory);
            if pointer.is_null() {
                return Err("Cannot read Studio clipboard data.".into());
            }
            let data = std::slice::from_raw_parts(pointer.cast::<u8>(), len).to_vec();
            GlobalUnlock(memory);
            Ok(Some(data))
        }
    }
    pub fn sequence() -> u32 {
        unsafe { GetClipboardSequenceNumber() }
    }
}
#[cfg(windows)]
pub use native::sequence;
#[cfg(windows)]
pub fn write(copy: &Transfer) -> Result<(), String> {
    native::write(&copy.encode()?)
}
#[cfg(windows)]
pub fn read() -> Result<Option<Transfer>, String> {
    native::read()?
        .map(|data| Transfer::decode(&data))
        .transpose()
}

#[cfg(not(windows))]
pub fn sequence() -> u32 {
    0
}
#[cfg(not(windows))]
pub fn write(_copy: &Transfer) -> Result<(), String> {
    Ok(())
}
#[cfg(not(windows))]
pub fn read() -> Result<Option<Transfer>, String> {
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn artwork() -> ArtworkCopy {
        let mut layout = mc630_plt_studio::sheet::Layout {
            count: 1,
            width: 30.,
            height: 40.,
            ..Default::default()
        };
        layout.custom.insert(
            0,
            mc630_plt_studio::sheet::Placement {
                x: 20.,
                y: 20.,
                width: 30.,
                height: 40.,
                orientation: Default::default(),
            }
            .with_rotation(90.),
        );
        layout.image_opacity.insert(0, 128);
        layout
            .link_cut_paths(
                0,
                vec![vec![[20., 25.], [45., 25.], [45., 45.], [20., 25.]]],
            )
            .unwrap();
        ArtworkCopy {
            source: include_bytes!("../examples/A4-DEMO/sample-sticker.png").to_vec(),
            layout,
            indices: vec![0],
        }
    }
    #[test]
    fn transfer_survives_serialization_without_a_process_local_cache() {
        let original = artwork();
        let payload = Transfer::Artwork(original.clone()).encode().unwrap();
        let Transfer::Artwork(copy) = Transfer::decode(&payload).unwrap() else {
            panic!("Wrong clipboard kind")
        };
        assert_eq!(copy.source, original.source);
        assert!(copy.layout == original.layout);
        assert_eq!(copy.indices, original.indices);
        let (_, pasted) = copy.compose(&Default::default(), &[], 0.).unwrap();
        assert_eq!(
            pasted.custom[&0].orientation,
            original.layout.custom[&0].orientation
        );
        assert_eq!(
            pasted.image_cut_paths[&0],
            original.layout.image_cut_paths[&0]
        );
        assert_eq!(pasted.opacity_for(0), 128);
        let mut back = crate::duplex::tests::image_item();
        back.rect = [15., 25., 45., 65.];
        back.angle = 270.;
        back.flip_x = true;
        let payload = Transfer::Back(back.clone()).encode().unwrap();
        let Transfer::Back(copy) = Transfer::decode(&payload).unwrap() else {
            panic!("Wrong clipboard kind")
        };
        assert_eq!(copy.rect, back.rect);
        assert_eq!(copy.angle, 270.);
        assert!(copy.flip_x);
        assert_eq!(&*copy.image_base64, &*back.image_base64);
    }
    #[test]
    fn truncated_oversized_or_invalid_transfer_is_rejected() {
        let payload = Transfer::Artwork(artwork()).encode().unwrap();
        for end in [0, MAGIC.len(), MAGIC.len() + 7, payload.len() - 1] {
            assert!(Transfer::decode(&payload[..end]).is_err());
        }
        let mut data = payload;
        data[MAGIC.len()..MAGIC.len() + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Transfer::decode(&data).is_err());
        let mut bad = artwork();
        bad.indices = vec![5000];
        assert!(Transfer::decode(&Transfer::Artwork(bad).encode().unwrap()).is_err());
        let mut back = crate::duplex::tests::image_item();
        back.rect[2] = 0.;
        assert!(Transfer::decode(&Transfer::Back(back).encode().unwrap()).is_err());
    }
    #[cfg(windows)]
    #[test]
    #[ignore = "manual Windows clipboard test across separate processes; changes clipboard"]
    fn windows_clipboard_cross_process() {
        if let Ok(kind) = std::env::var("MC630_CLIPBOARD_PROBE") {
            if kind == "artwork" {
                // This child has an empty process-local COPIED cache.
                let copy = crate::studio_clipboard::read()
                    .unwrap()
                    .expect("Missing cross-process artwork");
                assert!(copy.layout == artwork().layout);
                assert_eq!(copy.source, artwork().source);
            } else {
                let copy = crate::studio_clipboard::read_back()
                    .unwrap()
                    .expect("Missing cross-document Back image");
                assert_eq!(copy.angle, 270.);
                assert!(copy.flip_x);
                assert_eq!(copy.rect, [15., 25., 45., 65.]);
                let mut destination = crate::duplex::BackEditor::default();
                assert!(destination.paste_copied([210., 297.]));
                assert_eq!(destination.data.images.len(), 1);
                assert_eq!(destination.data.images[0].angle, 270.);
                assert_eq!(&destination.data.images[0].rect[2..], &[45., 65.]);
                assert!(destination.data.images[0].flip_x);
                assert!(
                    arboard::Clipboard::new().unwrap().get_image().is_ok(),
                    "External bitmap compatibility was lost"
                );
            }
            return;
        }
        struct Restore {
            text: Option<String>,
            image: Option<arboard::ImageData<'static>>,
            private: Option<Vec<u8>>,
        }
        impl Drop for Restore {
            fn drop(&mut self) {
                if let Ok(mut clipboard) = arboard::Clipboard::new() {
                    if let Some(image) = self.image.take() {
                        let _ = clipboard.set_image(image);
                    } else if let Some(text) = self.text.take() {
                        let _ = clipboard.set_text(text);
                    }
                    if let Some(data) = self.private.as_ref() {
                        let _ = native::write(data);
                    }
                }
            }
        }
        let mut original = arboard::Clipboard::new().unwrap();
        let _restore = Restore {
            text: original.get_text().ok(),
            image: original.get_image().ok().map(|image| arboard::ImageData {
                width: image.width,
                height: image.height,
                bytes: std::borrow::Cow::Owned(image.bytes.into_owned()),
            }),
            private: native::read().ok().flatten(),
        };
        let child = |kind: &str| {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "clipboard_transfer::tests::windows_clipboard_cross_process",
                    "--ignored",
                    "--nocapture",
                ])
                .env("MC630_CLIPBOARD_PROBE", kind)
                .status()
                .unwrap();
            assert!(status.success());
        };
        crate::studio_clipboard::store(artwork()).unwrap();
        child("artwork");
        let mut back = crate::duplex::tests::image_item();
        back.rect = [15., 25., 45., 65.];
        back.angle = 270.;
        back.flip_x = true;
        let mut clipboard = arboard::Clipboard::new().unwrap();
        clipboard
            .set_image(arboard::ImageData {
                width: 1,
                height: 1,
                bytes: std::borrow::Cow::Owned(vec![10, 20, 30, 255]),
            })
            .unwrap();
        crate::studio_clipboard::store_back(&back).unwrap();
        child("back");
        clipboard.set_text("external clipboard text").unwrap();
        assert!(crate::studio_clipboard::read().unwrap().is_none());
        assert!(crate::studio_clipboard::read_back().unwrap().is_none());
    }
}
