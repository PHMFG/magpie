use gpui::{ClipboardEntry, ClipboardItem, Context, Window};
use rookery::store::FolderId;
use rookery::ui::Notice;

use super::Screen;
use super::arrivals::Arrival;
use crate::paste::{PastedImage, add_image};

impl Screen {
    pub(super) fn paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match cx.read_from_clipboard().and_then(clipboard_arrival) {
            Some(arrival) => self.receive(arrival, self.place.folder_id(), window, cx),
            None => {
                let notice = Notice::new("Não há imagem nem arquivo para colar.");
                self.show_notice(notice, window, cx);
            }
        }
    }

    pub(super) fn add_pasted(
        &mut self,
        image: PastedImage,
        destination: Option<FolderId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.write(
            window,
            cx,
            move |library| add_image(library, &image, destination),
            |screen, _, window, cx| screen.show_notice(Notice::new("Imagem guardada."), window, cx),
        );
    }
}

fn clipboard_arrival(copied: ClipboardItem) -> Option<Arrival> {
    copied.into_entries().find_map(|entry| match entry {
        ClipboardEntry::ExternalPaths(paths) => Some(Arrival::Files(paths.paths().to_vec())),
        ClipboardEntry::Image(image) => Some(Arrival::Image(PastedImage {
            extension: image.format.extension(),
            bytes: image.bytes,
        })),
        ClipboardEntry::String(_) => None,
    })
}
