use super::style;
use egui::{Context, Id, Modal, RichText, ScrollArea, TextEdit, Ui};
use std::path::{Path, PathBuf};
use thermos::engineering::Invalid;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FileAction {
    Open,
    Save,
    Csv,
    Html,
}

impl FileAction {
    fn title(self) -> &'static str {
        match self {
            Self::Open => "Open project",
            Self::Save => "Save project",
            Self::Csv => "Export CSV",
            Self::Html => "Export printable HTML",
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Self::Open | Self::Save => "json",
            Self::Csv => "csv",
            Self::Html => "html",
        }
    }
}

pub struct Files {
    action: FileAction,
    directory: PathBuf,
    path: String,
    selected_path: Option<PathBuf>,
    entries: Vec<(PathBuf, bool)>,
    replacement: Option<PathBuf>,
    error: Option<String>,
}

pub enum FileRequest {
    Cancel,
    Execute(FileAction, PathBuf, bool),
}

impl Files {
    pub fn new(action: FileAction, directory: &Path) -> Self {
        let path = if action == FileAction::Open {
            String::new()
        } else {
            format!("thermos-project.{}", action.extension())
        };
        let mut files = Self {
            action,
            directory: directory.into(),
            path,
            selected_path: None,
            entries: Vec::new(),
            replacement: None,
            error: None,
        };
        files.navigate(directory.into());
        files
    }

    pub fn failed(&mut self, error: Invalid) {
        self.error = Some(error.to_string());
        self.replacement = None;
    }

    fn navigate(&mut self, directory: PathBuf) {
        let entries = match std::fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) => {
                self.error = Some(format!("Could not browse {}: {error}", directory.display()));
                return;
            }
        };
        self.entries = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let path = entry.path();
                if path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with('.'))
                {
                    return None;
                }
                let is_dir = path.is_dir();
                (is_dir
                    || path
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .is_some_and(|extension| {
                            extension.eq_ignore_ascii_case(self.action.extension())
                        }))
                .then_some((path, is_dir))
            })
            .collect();
        self.entries
            .sort_by(|(a, a_dir), (b, b_dir)| b_dir.cmp(a_dir).then_with(|| a.cmp(b)));
        self.directory = directory;
        self.error = None;
        self.replacement = None;
        self.selected_path = None;
    }

    fn submit(&mut self) -> Option<FileRequest> {
        let entered = self.path.trim();
        if entered.is_empty() {
            self.error = Some("Enter a file name or an absolute path.".into());
            return None;
        }
        let mut path = self
            .selected_path
            .clone()
            .unwrap_or_else(|| self.directory.join(entered));
        if path.is_dir() {
            self.navigate(path);
            self.path.clear();
            return None;
        }
        if path.extension().is_none() {
            path.set_extension(self.action.extension());
        }
        if self.action != FileAction::Open && path.exists() {
            self.replacement = Some(path);
            self.error = None;
            return None;
        }
        Some(FileRequest::Execute(self.action, path, false))
    }

    fn contents(&mut self, ui: &mut Ui) -> Option<FileRequest> {
        ui.set_width(470.0);
        style::title(ui, self.action.title());
        if let Some(path) = self.replacement.clone() {
            ui.label(format!("Replace the existing file {}?", path.display()));
            return ui
                .horizontal(|ui| {
                    if ui.button("Back").clicked() {
                        self.replacement = None;
                    }
                    style::action(ui, "Replace file", true).then_some(FileRequest::Execute(
                        self.action,
                        path,
                        true,
                    ))
                })
                .inner;
        }
        ui.horizontal(|ui| {
            if let Some(parent) = self.directory.parent().map(Path::to_path_buf)
                && ui.button("Parent folder").clicked()
            {
                self.navigate(parent);
            }
            ui.add(
                egui::Label::new(
                    RichText::new(self.directory.display().to_string())
                        .monospace()
                        .small(),
                )
                .truncate(),
            );
        });
        let mut next_directory = None;
        let mut chosen = None;
        ScrollArea::vertical()
            .id_salt("project_file_listing")
            .max_height(225.0)
            .min_scrolled_height(95.0)
            .show(ui, |ui| {
                if self.entries.is_empty() {
                    style::muted(ui, "No matching files in this folder.");
                }
                for (file, is_directory) in &self.entries {
                    let filename = file.file_name().unwrap_or_default().to_string_lossy();
                    let caption = if *is_directory {
                        format!("{filename}/")
                    } else {
                        filename.to_string()
                    };
                    let item = ui.add(
                        egui::Button::new(caption)
                            .truncate()
                            .min_size(egui::vec2(ui.available_width(), 0.0)),
                    );
                    if item.clicked() {
                        if *is_directory {
                            next_directory = Some(file.clone());
                        } else {
                            self.path = filename.to_string();
                            self.selected_path = Some(file.clone());
                        }
                    }
                    if item.double_clicked() && !*is_directory {
                        chosen = self.submit();
                        break;
                    }
                }
            });
        if let Some(directory) = next_directory {
            self.navigate(directory);
        }
        let path_response = ui.add(
            TextEdit::singleline(&mut self.path)
                .desired_width(f32::INFINITY)
                .hint_text("File name or absolute path"),
        );
        if path_response.changed() {
            self.selected_path = None;
        }
        let enter =
            path_response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        if let Some(error) = &self.error {
            style::error(ui, error);
        }
        ui.horizontal(|ui| {
            if ui.button("Cancel").clicked() {
                chosen = Some(FileRequest::Cancel);
            }
            let label = match self.action {
                FileAction::Open => "Open",
                FileAction::Save => "Save",
                _ => "Export",
            };
            if style::action(ui, label, true) || enter {
                chosen = self.submit();
            }
        });
        chosen
    }

    pub fn show(&mut self, context: &Context) -> Option<FileRequest> {
        let modal = Modal::new(Id::new("thermos_file_modal")).show(context, |ui| self.contents(ui));
        let close = modal.should_close();
        modal.inner.or_else(|| close.then_some(FileRequest::Cancel))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    #[test]
    fn selected_project_keeps_its_native_filename() {
        let directory = tempfile::tempdir().unwrap();
        let native_name = OsString::from_vec(b"wall-\xff.json".to_vec());
        let path = directory.path().join(native_name);
        let mut picker = Files::new(FileAction::Open, directory.path());
        picker.path = path.file_name().unwrap().to_string_lossy().into_owned();
        picker.selected_path = Some(path.clone());
        assert!(
            matches!(picker.submit(), Some(FileRequest::Execute(FileAction::Open, selected, false)) if selected == path)
        );
    }
}
