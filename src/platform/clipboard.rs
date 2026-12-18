//! The clipboard.

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSPasteboard, NSPasteboardItem, NSPasteboardWriting};
use objc2_foundation::{NSArray, NSData, NSString};

use super::PlatformError;

/// The type of plain text. `AppKit` has a constant for it, but reading that takes `unsafe`.
const TEXT: &str = "public.utf8-plain-text";

/// A clipboard. Every application writes to the same one, at any time.
pub(crate) struct Clipboard(Retained<NSPasteboard>);

/// Everything that was on a clipboard, pictures and files included.
///
/// Cicero borrows the clipboard to read a selection and to paste. The user must find it as it was.
pub(crate) struct Saved(Vec<Contents>);

/// One thing on a clipboard, in every type its application offers.
type Contents = Vec<(Retained<NSString>, Retained<NSData>)>;

impl Clipboard {
    /// The one ⌘C writes to.
    pub(crate) fn system() -> Self {
        Self(NSPasteboard::generalPasteboard())
    }

    /// Grows with every change, whoever makes it.
    pub(crate) fn change_count(&self) -> isize {
        self.0.changeCount()
    }

    /// Empty when there is no text.
    pub(crate) fn text(&self) -> String {
        let text = self.0.stringForType(&NSString::from_str(TEXT));
        text.map_or_default(|text| text.to_string())
    }

    pub(crate) fn set_text(&self, text: &str) -> Result<(), PlatformError> {
        self.0.clearContents();
        let is_taken = self
            .0
            .setString_forType(&NSString::from_str(text), &NSString::from_str(TEXT));
        is_taken.then_some(()).ok_or(PlatformError::Clipboard)
    }

    pub(crate) fn save(&self) -> Saved {
        let items = self
            .0
            .pasteboardItems()
            .map_or_default(|items| items.to_vec());
        let contents = |item: &Retained<NSPasteboardItem>| {
            let types = item.types().to_vec().into_iter();
            types
                .filter_map(|kind| item.dataForType(&kind).map(|data| (kind, data)))
                .collect()
        };
        Saved(items.iter().map(contents).collect())
    }

    pub(crate) fn restore(&self, saved: &Saved) -> Result<(), PlatformError> {
        self.0.clearContents();
        if saved.0.is_empty() {
            return Ok(());
        }
        let items = saved.0.iter().map(|contents| {
            let item = NSPasteboardItem::new();
            for (kind, data) in contents {
                item.setData_forType(data, kind);
            }
            ProtocolObject::<dyn NSPasteboardWriting>::from_retained(item)
        });
        let items: Vec<_> = items.collect();
        let is_taken = self.0.writeObjects(&NSArray::from_retained_slice(&items));
        is_taken.then_some(()).ok_or(PlatformError::Clipboard)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A clipboard nobody else sees, so that tests leave the developer's alone.
    pub(crate) fn private() -> Clipboard {
        Clipboard(NSPasteboard::pasteboardWithUniqueName())
    }

    #[test]
    fn text_comes_back_as_it_was() {
        let clipboard = private();
        let before = clipboard.change_count();
        assert_eq!(clipboard.text(), "");

        clipboard.set_text("naïve façade — こんにちは 🌍").unwrap();

        assert_eq!(clipboard.text(), "naïve façade — こんにちは 🌍");
        assert!(clipboard.change_count() > before);
    }

    #[test]
    fn a_picture_survives_being_borrowed() {
        let clipboard = private();
        let picture = NSString::from_str("public.png");
        let bytes = NSData::with_bytes(b"not really a picture");
        clipboard.0.clearContents();
        assert!(clipboard.0.setData_forType(Some(&bytes), &picture));

        let saved = clipboard.save();
        clipboard.set_text("borrowed").unwrap();
        clipboard.restore(&saved).unwrap();

        assert_eq!(clipboard.text(), "");
        let kept = clipboard.0.dataForType(&picture).unwrap();
        assert_eq!(kept.to_vec(), b"not really a picture");
    }

    #[test]
    fn an_empty_clipboard_is_empty_again() {
        let clipboard = private();

        let saved = clipboard.save();
        clipboard.set_text("borrowed").unwrap();
        clipboard.restore(&saved).unwrap();

        assert_eq!(clipboard.text(), "");
    }
}
