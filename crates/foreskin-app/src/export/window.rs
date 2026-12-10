//! The form of `ImageExportForm`.

use std::path::{Path, PathBuf};

use eframe::egui;

use super::{
    DEFAULT_SCALE, Framing, MISSING_DIRECTORY, NOTHING_TO_EXPORT, SAVE_FAILED, SCALES, View, full_framing, render,
    save, view_framing,
};
use crate::document::Document;
use crate::settings::store::Settings;

const FILE_NAME: &str = "Foreskin Production Flowchart.png";
const WIDTH: f32 = 340.0;

/// What a frame of the window led to.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    /// "Export" was pressed with a usable file name.
    pub exporting: bool,
    /// The window is done with.
    pub closed: bool,
    /// To be shown to the user.
    pub message: Option<&'static str>,
}

pub struct ExportWindow {
    pub(super) file: String,
    /// Index into [`SCALES`].
    pub(super) scale: usize,
    pub(super) transparent: bool,
    pub(super) view_limit: bool,
    view: Option<View>,
    /// Where "Browse..." starts.
    folder: PathBuf,
}

/// A number with thousands separators.
fn grouped(number: u32) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

impl ExportWindow {
    /// `view` is the canvas as last drawn.
    pub fn open(view: Option<View>, folder: PathBuf) -> Self {
        Self {
            file: String::new(),
            scale: DEFAULT_SCALE,
            transparent: false,
            view_limit: false,
            view,
            folder,
        }
    }

    fn framing(&self, document: &Document) -> Option<Framing> {
        let scale = SCALES[self.scale].0;
        if self.view_limit {
            view_framing(self.view?, scale)
        } else {
            full_framing(document, scale)
        }
    }

    pub(super) fn size_label(&self, document: &Document) -> String {
        match self.framing(document) {
            Some(framing) => format!("Image Size: {} x {}", grouped(framing.width), grouped(framing.height)),
            None => "Image Size: — (nothing to export)".to_string(),
        }
    }

    /// `ExportButton_Click`.
    pub(super) fn export(&self, document: &Document, settings: &Settings, graphics_dir: PathBuf) -> Shown {
        let mut shown = Shown::default();
        let path = Path::new(&self.file);
        if !path.parent().is_some_and(Path::is_dir) {
            shown.message = Some(MISSING_DIRECTORY);
            return shown;
        }
        shown.exporting = true;
        let Some(framing) = self.framing(document) else {
            shown.message = Some(NOTHING_TO_EXPORT);
            return shown;
        };
        let Some(image) = render(document, settings, graphics_dir, framing, self.transparent) else {
            log::error!(
                "Error saving image: {} x {} is too large",
                framing.width,
                framing.height
            );
            shown.message = Some(SAVE_FAILED);
            return shown;
        };
        match save(&image, path) {
            Ok(()) => shown.closed = true,
            Err(error) => {
                log::error!("Error saving image '{}': {error}", path.display());
                shown.message = Some(SAVE_FAILED);
            }
        }
        shown
    }

    fn browse(&mut self) {
        if let Err(error) = std::fs::create_dir_all(&self.folder) {
            log::warn!("Cannot create '{}': {error}", self.folder.display());
        }
        let chosen = rfd::FileDialog::new()
            .add_filter("PNG files (*.png)", &["png"])
            .set_directory(&self.folder)
            .set_file_name(FILE_NAME)
            .save_file();
        if let Some(mut path) = chosen {
            // `AddExtension`.
            if path.extension().is_none() {
                path.set_extension("png");
            }
            self.file = path.to_string_lossy().into_owned();
        }
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
        settings: &Settings,
        graphics_dir: PathBuf,
    ) -> Shown {
        let mut export = false;
        let mut close = false;
        let response = egui::Modal::new(egui::Id::unique("image-export")).show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.strong("Export an Image");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.file).desired_width(240.0));
                if ui.button("Browse...").clicked() {
                    self.browse();
                }
            });
            ui.group(|ui| {
                ui.set_width(ui.available_width());
                ui.label("Scale");
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("export-scale")
                        .width(100.0)
                        .selected_text(SCALES[self.scale].1)
                        .show_ui(ui, |ui| {
                            for (index, (_, name)) in SCALES.iter().enumerate() {
                                ui.selectable_value(&mut self.scale, index, *name);
                            }
                        });
                    ui.label(self.size_label(document));
                });
            });
            ui.checkbox(&mut self.transparent, "Transparent Background");
            ui.checkbox(&mut self.view_limit, "Limit to View");
            ui.separator();
            ui.horizontal(|ui| {
                export = ui.button("Export").clicked();
                close = ui.button("Close").clicked();
            });
        });
        if export {
            return self.export(document, settings, graphics_dir);
        }
        Shown {
            closed: close || response.should_close(),
            ..Shown::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::grouped;

    #[test]
    fn sizes_have_thousands_separators() {
        assert_eq!(grouped(7), "7");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1000), "1,000");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }
}
