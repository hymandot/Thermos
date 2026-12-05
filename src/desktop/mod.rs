mod files;
mod plot;
mod style;

use self::files::{FileAction, FileRequest, Files};
use self::style::{ACCENT, BACKGROUND, COOL, MUTED, PANEL, TEXT, WARM};
use egui::{
    Align, Button, Color32, ComboBox, Context, DragValue, Frame, Grid, Id, Key, Layout, Modal,
    Modifiers, RichText, ScrollArea, Stroke, TextEdit, Ui, pos2, vec2,
};
use std::path::{Path, PathBuf};
use thermos::engineering::{
    Analysis, AnnualEnergy, EnergySettings, Invalid, Layer, MAX_LAYERS, MAX_THICKNESS_M,
    MODEL_SCOPE, analyze, annual_energy, metres, millimetres, savings,
};
use thermos::materials::MATERIALS;
use thermos::optimization::{TargetKind, optimize};
use thermos::persistence::{
    self, Alternative, MAX_ALTERNATIVES, Project, REGRESSION, REVERSED, WINTER_WALL,
};
use thermos::reports::{self, display_number, interface_name};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Tab {
    Define,
    Analyze,
    Optimize,
    Compare,
}

impl Tab {
    fn name(self) -> &'static str {
        match self {
            Self::Define => "Define structure",
            Self::Analyze => "Analyze",
            Self::Optimize => "Optimize",
            Self::Compare => "Compare",
        }
    }

    fn detail(self) -> &'static str {
        match self {
            Self::Define => {
                "Set the boundary conditions and order material layers from indoors to outdoors."
            }
            Self::Analyze => {
                "Inspect the thermal resistance network, interface temperatures and annual energy estimate."
            }
            Self::Optimize => {
                "Find the minimum added insulation thickness for a performance limit."
            }
            Self::Compare => {
                "Compare assemblies under the same boundary conditions and energy settings."
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Pending {
    FileOpen,
    New,
    Example(&'static [u8]),
    Quit,
}

pub struct Desktop {
    project: Project,
    saved: Project,
    saved_path: Option<PathBuf>,
    directory: PathBuf,
    tab: Tab,
    file_dialog: Option<Files>,
    pending: Option<Pending>,
    model_open: bool,
    message: Option<Result<String, Invalid>>,
    target: TargetKind,
    target_limit: f64,
    insulation: Layer,
    optimization_cost: Option<f64>,
    alternative_index: usize,
    pub quitting: bool,
}

impl Desktop {
    pub fn new(context: &Context, launch_path: Option<&Path>) -> Self {
        style::install(context);
        let mut project =
            persistence::decode(REGRESSION).expect("valid bundled regression project");
        let mut message = None;
        let mut saved_path = None;
        if let Some(path) = launch_path {
            match persistence::load(path) {
                Ok(opened) => {
                    project = opened;
                    saved_path = Some(path.to_path_buf());
                }
                Err(error) => message = Some(Err(error)),
            }
        }
        Self {
            saved: project.clone(),
            project,
            saved_path,
            directory: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            tab: Tab::Define,
            file_dialog: None,
            pending: None,
            model_open: false,
            message,
            target: TargetKind::UValue,
            target_limit: 0.25,
            insulation: MATERIALS[4].layer(0.01),
            optimization_cost: None,
            alternative_index: 0,
            quitting: false,
        }
    }

    pub fn request_close(&mut self) {
        self.request(Pending::Quit);
    }

    fn dirty(&self) -> bool {
        self.project != self.saved
    }

    fn swap_project(&mut self, project: Project, path: Option<PathBuf>) {
        self.saved = project.clone();
        self.project = project;
        self.saved_path = path;
        self.alternative_index = 0;
        self.tab = Tab::Define;
        self.message = None;
    }

    fn request(&mut self, pending: Pending) {
        if self.dirty() {
            self.pending = Some(pending);
        } else {
            self.perform(pending);
        }
    }

    fn perform(&mut self, pending: Pending) {
        match pending {
            Pending::FileOpen => self.open_files(FileAction::Open),
            Pending::New => {
                let mut project =
                    persistence::decode(REGRESSION).expect("valid bundled regression project");
                project.name = "Untitled structure".into();
                project.alternatives.clear();
                project.layers = vec![MATERIALS[2].layer(0.10)];
                project.energy.price_per_kwh = None;
                self.swap_project(project, None);
            }
            Pending::Example(bytes) => match persistence::decode(bytes) {
                Ok(project) => self.swap_project(project, None),
                Err(error) => self.message = Some(Err(error)),
            },
            Pending::Quit => self.quitting = true,
        }
    }

    fn open_files(&mut self, action: FileAction) {
        self.file_dialog = Some(Files::new(action, &self.directory));
    }

    fn save(&mut self) {
        if let Some(path) = self.saved_path.clone() {
            self.message = Some(self.execute_file(FileAction::Save, &path, true));
        } else {
            self.open_files(FileAction::Save);
        }
    }

    fn execute_file(
        &mut self,
        action: FileAction,
        path: &Path,
        overwrite: bool,
    ) -> Result<String, Invalid> {
        match action {
            FileAction::Open => {
                self.swap_project(persistence::load(path)?, Some(path.to_path_buf()))
            }
            FileAction::Save => {
                persistence::write_file(path, &persistence::encode(&self.project)?, overwrite)?;
                self.saved = self.project.clone();
                self.saved_path = Some(path.to_path_buf());
            }
            FileAction::Csv => {
                persistence::write_file(path, reports::csv(&self.project)?.as_bytes(), overwrite)?
            }
            FileAction::Html => {
                persistence::write_file(path, reports::html(&self.project)?.as_bytes(), overwrite)?
            }
        }
        if let Some(directory) = path.parent() {
            self.directory = directory.to_path_buf();
        }
        let verb = match action {
            FileAction::Open => "Opened",
            FileAction::Save => "Saved",
            _ => "Exported",
        };
        Ok(format!("{verb} {}", path.display()))
    }

    pub fn show(&mut self, context: &Context) {
        if self.file_dialog.is_none() && self.pending.is_none() && !self.model_open {
            if context.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::O)) {
                self.request(Pending::FileOpen);
            }
            if context.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::S)) {
                self.save();
            }
        }
        self.header(context);
        egui::TopBottomPanel::bottom("scope_footer")
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(20, 7)),
            )
            .show(context, |ui| {
                ui.horizontal(|ui| {
                    style::muted(ui, "Planar layers  ·  Steady-state estimate");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Model & sources").clicked() {
                            self.model_open = true;
                        }
                        if self.dirty() {
                            ui.label(RichText::new("Unsaved changes").color(WARM).small());
                        }
                    });
                });
            });
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(BACKGROUND)
                    .inner_margin(egui::Margin::symmetric(20, 15)),
            )
            .show(context, |ui| {
                ScrollArea::vertical()
                    .id_salt(self.tab)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let project_title = if self.project.name.trim().is_empty() {
                            "Untitled structure"
                        } else {
                            &self.project.name
                        };
                        ui.label(RichText::new(project_title).size(27.0).strong());
                        style::muted(ui, self.tab.detail());
                        ui.add_space(6.0);
                        if let Some(message) = &self.message {
                            let mut dismiss = false;
                            ui.horizontal_wrapped(|ui| {
                                match message {
                                    Ok(text) => {
                                        ui.label(RichText::new(text).color(ACCENT));
                                    }
                                    Err(error) => {
                                        style::error(ui, error.to_string());
                                    }
                                }
                                dismiss = ui.small_button("Dismiss").clicked();
                            });
                            if dismiss {
                                self.message = None;
                            }
                        }
                        match self.tab {
                            Tab::Define => self.define(ui),
                            Tab::Analyze => self.analyze(ui),
                            Tab::Optimize => self.optimize(ui),
                            Tab::Compare => self.compare(ui),
                        }
                    });
            });
        self.modals(context);
    }

    fn header(&mut self, context: &Context) {
        egui::TopBottomPanel::top("toolbar")
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(20, 12)),
            )
            .show(context, |ui| {
                ui.horizontal(|ui| {
                    let (mark, _) = ui.allocate_exact_size(vec2(31.0, 31.0), egui::Sense::hover());
                    ui.painter().rect_filled(mark, 8, ACCENT);
                    for (offset, height) in [(0.0, 6.0), (5.0, 11.0), (10.0, 16.0)] {
                        let x = mark.left() + 10.0 + offset;
                        ui.painter().line_segment(
                            [
                                pos2(x, mark.bottom() - 8.0),
                                pos2(x, mark.bottom() - 8.0 - height),
                            ],
                            Stroke::new(2.4, BACKGROUND),
                        );
                    }
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Thermos").size(23.0).strong());
                    });
                    if ui.available_width() > 495.0 {
                        style::muted(ui, "Thermal engineering & insulation analyzer");
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.menu_button("Export", |ui| {
                            if ui.button("Printable HTML report").clicked() {
                                self.open_files(FileAction::Html);
                                ui.close();
                            }
                            if ui.button("Results CSV").clicked() {
                                self.open_files(FileAction::Csv);
                                ui.close();
                            }
                        });
                        if ui
                            .button("Save")
                            .on_hover_text("Save project (Ctrl+S)")
                            .clicked()
                        {
                            self.save();
                        }
                        ui.menu_button("Project", |ui| {
                            if ui.button("New structure").clicked() {
                                self.request(Pending::New);
                                ui.close();
                            }
                            if ui.button("Open…").clicked() {
                                self.request(Pending::FileOpen);
                                ui.close();
                            }
                            if ui.button("Save as…").clicked() {
                                self.open_files(FileAction::Save);
                                ui.close();
                            }
                            ui.separator();
                            style::muted(ui, "Example projects");
                            for (label, file) in [
                                ("Two-layer reference wall", REGRESSION),
                                ("Winter masonry retrofit", WINTER_WALL),
                                ("Inward heat gain", REVERSED),
                            ] {
                                if ui.button(label).clicked() {
                                    self.request(Pending::Example(file));
                                    ui.close();
                                }
                            }
                        });
                    });
                });
                ui.add_space(4.0);
                ui.separator();
                ui.horizontal(|ui| {
                    for tab in [Tab::Define, Tab::Analyze, Tab::Optimize, Tab::Compare] {
                        let active = self.tab == tab;
                        let text = RichText::new(tab.name())
                            .color(if active { ACCENT } else { MUTED })
                            .strong();
                        let selected = Button::new(text)
                            .fill(if active {
                                Color32::from_rgb(28, 57, 57)
                            } else {
                                PANEL
                            })
                            .stroke(Stroke::new(
                                1.0,
                                if active {
                                    Color32::from_rgb(59, 105, 97)
                                } else {
                                    PANEL
                                },
                            ))
                            .min_size(vec2(if tab == Tab::Define { 123.0 } else { 82.0 }, 30.0));
                        if ui.add(selected).clicked() {
                            self.tab = tab;
                        }
                    }
                });
            });
    }

    fn modals(&mut self, context: &Context) {
        if let Some(dialog) = &mut self.file_dialog
            && let Some(request) = dialog.show(context)
        {
            match request {
                FileRequest::Cancel => self.file_dialog = None,
                FileRequest::Execute(action, path, overwrite) => {
                    match self.execute_file(action, &path, overwrite) {
                        Ok(message) => {
                            self.file_dialog = None;
                            self.message = Some(Ok(message));
                        }
                        Err(error) => {
                            if let Some(dialog) = &mut self.file_dialog {
                                dialog.failed(error);
                            }
                        }
                    }
                }
            }
        }
        if let Some(pending) = self.pending {
            let response = Modal::new(Id::new("dirty_project")).show(context, |ui| {
                style::title(ui, "Unsaved changes");
                ui.label("Save the current project before leaving to keep your edits.");
                ui.horizontal(|ui| {
                    let cancel = ui.button("Keep editing").clicked();
                    let discard = ui.button("Discard changes and continue").clicked();
                    (cancel, discard)
                })
                .inner
            });
            if response.inner.1 {
                self.pending = None;
                self.perform(pending);
            } else if response.inner.0 || response.should_close() {
                self.pending = None;
            }
        }
        if self.model_open {
            let modal = Modal::new(Id::new("model_information")).show(context, |ui| {
                ui.set_width(470.0);
                style::title(ui, "Model assumptions & material sources");
                ui.label(MODEL_SCOPE);
                ui.label(reports::ENERGY_SCOPE);
                ui.label("Material values are approximate dry, near-room-temperature references. Use manufacturer data for a specific product.");
                ui.label("Sources: ASHRAE Handbook—Fundamentals, U.S. DOE Building America, and the USDA Wood Handbook. See MATERIALS.md for references and assumptions.");
                ui.button("Close").clicked()
            });
            if modal.inner || modal.should_close() {
                self.model_open = false;
            }
        }
    }

    fn define(&mut self, ui: &mut Ui) {
        if ui.available_width() >= 960.0 {
            ui.columns(2, |columns| {
                self.inputs(&mut columns[0]);
                self.baseline_preview(&mut columns[1]);
            });
        } else {
            self.inputs(ui);
            ui.add_space(5.0);
            self.baseline_preview(ui);
        }
    }

    fn inputs(&mut self, ui: &mut Ui) {
        style::card(ui, |ui| {
            style::title(ui, "Boundary conditions");
            ui.label("Project name");
            ui.add(
                TextEdit::singleline(&mut self.project.name)
                    .desired_width(f32::INFINITY)
                    .char_limit(120),
            );
            ui.add_space(3.0);
            ui.columns(3, |columns| {
                columns[0].label(RichText::new("Indoor temperature").color(WARM).small());
                field(
                    &mut columns[0],
                    &mut self.project.conditions.indoor_c,
                    " °C",
                    0.25,
                    100.0,
                );
                columns[1].label(RichText::new("Outdoor temperature").color(COOL).small());
                field(
                    &mut columns[1],
                    &mut self.project.conditions.outdoor_c,
                    " °C",
                    0.25,
                    100.0,
                );
                columns[2].label(RichText::new("Surface area").color(MUTED).small());
                field(
                    &mut columns[2],
                    &mut self.project.conditions.area_m2,
                    " m²",
                    0.1,
                    100.0,
                );
            });
            ui.separator();
            ui.columns(2, |columns| {
                optional_number(
                    &mut columns[0],
                    "Interior convection",
                    &mut self.project.conditions.inside_h_w_m2k,
                    7.7,
                    " W/m²·K",
                    0.1,
                );
                optional_number(
                    &mut columns[1],
                    "Exterior convection",
                    &mut self.project.conditions.outside_h_w_m2k,
                    25.0,
                    " W/m²·K",
                    0.1,
                );
            });
            if self.project.conditions.inside_h_w_m2k.is_none()
                || self.project.conditions.outside_h_w_m2k.is_none()
            {
                style::muted(
                    ui,
                    "With convection off, the entered temperature is prescribed at that surface.",
                );
            }
        });
        ui.add_space(5.0);
        style::card(ui, |ui| {
            layer_editor(ui, "baseline_layers", &mut self.project.layers)
        });
        ui.add_space(5.0);
        style::card(ui, |ui| {
            style::title(ui, "Energy settings");
            energy_editor(ui, &mut self.project.energy);
        });
    }

    fn baseline_preview(&self, ui: &mut Ui) {
        let result = analyze(&self.project.conditions, &self.project.layers);
        style::card(ui, |ui| {
            style::title(ui, "Assembly cross-section");
            match &result {
                Ok(analysis) => {
                    plot::cross_section(
                        ui,
                        &self.project.conditions,
                        &self.project.layers,
                        analysis,
                    );
                    ui.separator();
                    style::title(ui, "Temperature profile");
                    plot::profile(
                        ui,
                        &self.project.conditions,
                        &self.project.layers,
                        analysis,
                        154.0,
                    );
                    film_note(ui, &self.project);
                }
                Err(error) => style::error(ui, error.to_string()),
            }
        });
        ui.add_space(5.0);
        style::card(ui, |ui| {
            style::title(ui, "Baseline results");
            if let Ok(analysis) = result {
                summary(ui, &self.project, &analysis);
            } else {
                style::muted(
                    ui,
                    "Valid boundary conditions and layers are required to calculate results.",
                );
            }
        });
    }

    fn analyze(&self, ui: &mut Ui) {
        let result = analyze(&self.project.conditions, &self.project.layers);
        let analysis = match &result {
            Ok(analysis) => analysis,
            Err(error) => {
                style::error(ui, error.to_string());
                return;
            }
        };
        style::card(ui, |ui| summary(ui, &self.project, analysis));
        ui.add_space(5.0);
        responsive_pair(ui, |column, is_first| {
            if is_first {
                style::card(column, |ui| {
                    style::title(ui, "Temperature profile");
                    plot::profile(
                        ui,
                        &self.project.conditions,
                        &self.project.layers,
                        analysis,
                        215.0,
                    );
                    film_note(ui, &self.project);
                    ui.separator();
                    interface_table(ui, analysis, self.project.layers.len());
                });
            } else {
                style::card(column, |ui| {
                    style::title(ui, "Area-specific resistances");
                    measurements(ui, "resistance_table", |ui| {
                        table_pair(
                            ui,
                            "Interior surface film",
                            format!(
                                "{} m²·K/W",
                                display_number(analysis.inside_resistance_m2k_w)
                            ),
                        );
                        for (layer, value) in self
                            .project
                            .layers
                            .iter()
                            .zip(&analysis.layer_resistances_m2k_w)
                        {
                            table_pair(
                                ui,
                                &layer.name,
                                format!("{} m²·K/W", display_number(*value)),
                            );
                        }
                        table_pair(
                            ui,
                            "Exterior surface film",
                            format!(
                                "{} m²·K/W",
                                display_number(analysis.outside_resistance_m2k_w)
                            ),
                        );
                        table_pair(
                            ui,
                            "Total",
                            format!("{} m²·K/W", display_number(analysis.resistance_m2k_w)),
                        );
                    });
                    ui.separator();
                    style::title(ui, "Annual energy");
                    match annual_energy(analysis, &self.project.energy) {
                        Ok(energy) => energy_table(ui, energy, &self.project.energy),
                        Err(error) => style::error(ui, error.to_string()),
                    }
                });
            }
        });
    }

    fn optimize(&mut self, ui: &mut Ui) {
        let result = optimize(
            &self.project.conditions,
            &self.project.layers,
            &self.insulation,
            self.target,
            self.target_limit,
        );
        responsive_pair(ui, |column, is_first| {
            if is_first {
                style::card(column, |ui| {
                    style::title(ui, "Optimization target");
                    ui.label("Maximum permitted value");
                    ComboBox::from_id_salt("target_kind")
                        .selected_text(self.target.label())
                        .show_ui(ui, |ui| {
                            for (kind, initial) in
                                TargetKind::ALL.into_iter().zip([0.25, 5.0, 15.0])
                            {
                                if ui
                                    .selectable_value(&mut self.target, kind, kind.label())
                                    .changed()
                                {
                                    self.target_limit = initial;
                                }
                            }
                        });
                    field(
                        ui,
                        &mut self.target_limit,
                        &format!(" {}", self.target.unit()),
                        0.01,
                        145.0,
                    );
                    ui.separator();
                    style::title(ui, "Additional insulation");
                    ui.horizontal(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut self.insulation.name)
                                .desired_width(200.0)
                                .char_limit(120),
                        );
                        material_picker(
                            ui,
                            "new_insulation",
                            &mut self.insulation,
                            "Material library",
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label("Conductivity");
                        if field(
                            ui,
                            &mut self.insulation.conductivity_w_mk,
                            " W/m·K",
                            0.001,
                            139.0,
                        ) {
                            self.insulation.reference_id = None;
                        }
                    });
                    optional_number(
                        ui,
                        "Installed cost for payback",
                        &mut self.optimization_cost,
                        100.0,
                        &format!(" {}", self.project.energy.currency),
                        1.0,
                    );
                    style::muted(
                        ui,
                        "Insulation is added outside the existing layers. Area, temperatures and convection stay fixed.",
                    );
                });
            } else {
                style::card(column, |ui| {
                    style::title(ui, "Minimum added thickness");
                    match &result {
                        Err(error) => style::error(ui, error.to_string()),
                        Ok(result) => {
                            let thickness = result
                                .added_layer
                                .as_ref()
                                .map_or(0.0, |layer| layer.thickness_m);
                            kpi(ui, "Required thickness", thickness * 1000.0, "mm", ACCENT);
                            if thickness == 0.0 {
                                style::muted(ui, "The existing assembly already meets this limit.");
                            } else if thickness > result.ideal_thickness_m
                                && result.ideal_thickness_m < thermos::engineering::MIN_THICKNESS_M
                            {
                                style::muted(
                                    ui,
                                    "The analytical result is below the minimum representable layer thickness.",
                                );
                            }
                            ui.label(format!(
                                "Resulting {}: {} {}",
                                self.target.label().to_lowercase(),
                                display_number(self.target.metric(&result.analysis)),
                                self.target.unit()
                            ));
                            ui.separator();
                            let cost_result = analyze(
                                &self.project.conditions,
                                &self.project.layers,
                            )
                            .and_then(|before| {
                                let baseline = annual_energy(&before, &self.project.energy)?;
                                let improved =
                                    annual_energy(&result.analysis, &self.project.energy)?;
                                savings(baseline, improved, self.optimization_cost)
                            });
                            let can_add = cost_result.is_ok() || self.optimization_cost.is_none();
                            match cost_result {
                                Ok(saved) => {
                                    ui.label(format!(
                                        "Annual outward heat saved: {} kWh",
                                        display_number(saved.heat_loss_kwh)
                                    ));
                                    ui.label(format!(
                                        "Annual inward heat avoided: {} kWh",
                                        display_number(saved.heat_gain_avoided_kwh)
                                    ));
                                    ui.label(format!(
                                        "Annual heating cost saved: {}",
                                        optional_amount(
                                            saved.heating_cost,
                                            &self.project.energy.currency
                                        )
                                    ));
                                    ui.label(format!(
                                        "Simple payback: {}",
                                        optional_amount(saved.payback_years, "years")
                                    ));
                                }
                                Err(error) => style::error(ui, error.to_string()),
                            }
                            if self.project.alternatives.len() == MAX_ALTERNATIVES {
                                style::muted(
                                    ui,
                                    "Remove a comparison alternative before adding another.",
                                );
                            }
                            if let Some(layer) = &result.added_layer
                                && style::action(
                                    ui,
                                    "Add to comparison",
                                    can_add && self.project.alternatives.len() < MAX_ALTERNATIVES,
                                )
                            {
                                let mut layers = self.project.layers.clone();
                                layers.push(layer.clone());
                                let label: String = format!(
                                    "{} mm added {}",
                                    display_number(millimetres(thickness)),
                                    layer.name
                                )
                                .chars()
                                .take(120)
                                .collect();
                                self.push_alternative(Alternative {
                                    name: label,
                                    layers,
                                    installed_cost: self.optimization_cost,
                                });
                            }
                        }
                    }
                });
            }
        });
        ui.add_space(5.0);
        if let Ok(baseline) = analyze(&self.project.conditions, &self.project.layers)
            && thermos::engineering::validate_conductivity(self.insulation.conductivity_w_mk)
                .is_ok()
        {
            let thickness = result
                .as_ref()
                .ok()
                .and_then(|result| result.added_layer.as_ref())
                .map_or(0.0, |layer| layer.thickness_m);
            let extent = (thickness * 1.8).clamp(0.2, MAX_THICKNESS_M);
            let samples: Vec<_> = (0..=96)
                .map(|step| {
                    let additional_r =
                        extent * f64::from(step) / 96.0 / self.insulation.conductivity_w_mk;
                    baseline.rate_w.abs()
                        * (baseline.resistance_m2k_w / (baseline.resistance_m2k_w + additional_r))
                })
                .collect();
            style::card(ui, |ui| {
                style::title(ui, "Heat transfer versus insulation thickness");
                plot::sweep(ui, extent, &samples);
            });
        }
    }

    fn push_alternative(&mut self, alternative: Alternative) {
        if self.project.alternatives.len() < MAX_ALTERNATIVES {
            self.project.alternatives.push(alternative);
            self.alternative_index = self.project.alternatives.len() - 1;
            self.tab = Tab::Compare;
        }
    }

    fn compare(&mut self, ui: &mut Ui) {
        let total = self.project.alternatives.len();
        ui.horizontal_wrapped(|ui| {
            if total > 0 {
                ComboBox::from_id_salt("comparison_selected")
                    .width(210.0)
                    .selected_text(&self.project.alternatives[self.alternative_index].name)
                    .show_ui(ui, |ui| {
                        for (index, alternative) in self.project.alternatives.iter().enumerate() {
                            ui.selectable_value(
                                &mut self.alternative_index,
                                index,
                                &alternative.name,
                            );
                        }
                    });
            }
            if style::action(ui, "Duplicate baseline", total < MAX_ALTERNATIVES) {
                self.push_alternative(Alternative {
                    name: format!("Alternative {}", total + 1),
                    layers: self.project.layers.clone(),
                    installed_cost: None,
                });
            }
            if total > 0 && ui.button("Remove selected").clicked() {
                self.project.alternatives.remove(self.alternative_index);
                self.alternative_index = self
                    .alternative_index
                    .min(self.project.alternatives.len().saturating_sub(1));
            }
        });
        if self.project.alternatives.is_empty() {
            style::muted(
                ui,
                "Duplicate the baseline to edit a comparison, or add an optimized configuration from Optimize.",
            );
            return;
        }
        let index = self.alternative_index;
        let baseline = analyze(&self.project.conditions, &self.project.layers);
        responsive_pair(ui, |column, is_first| {
            if is_first {
                style::card(column, |ui| {
                    style::title(ui, "Baseline assembly");
                    match &baseline {
                        Ok(analysis) => {
                            plot::cross_section(
                                ui,
                                &self.project.conditions,
                                &self.project.layers,
                                analysis,
                            );
                            plot::profile(
                                ui,
                                &self.project.conditions,
                                &self.project.layers,
                                analysis,
                                155.0,
                            );
                            film_note(ui, &self.project);
                        }
                        Err(error) => style::error(ui, error.to_string()),
                    }
                });
            } else {
                style::card(column, |ui| {
                    let alternative = &mut self.project.alternatives[index];
                    style::title(ui, "Alternative assembly");
                    ui.label("Alternative name");
                    ui.add(
                        TextEdit::singleline(&mut alternative.name)
                            .desired_width(f32::INFINITY)
                            .char_limit(120),
                    );
                    layer_editor(ui, "alternative_layers", &mut alternative.layers);
                    optional_number(
                        ui,
                        "Installed cost",
                        &mut alternative.installed_cost,
                        100.0,
                        &format!(" {}", self.project.energy.currency),
                        1.0,
                    );
                    if let Ok(improved) = analyze(&self.project.conditions, &alternative.layers) {
                        plot::cross_section(
                            ui,
                            &self.project.conditions,
                            &alternative.layers,
                            &improved,
                        );
                    }
                });
            }
        });
        ui.add_space(5.0);
        let alternative = &self.project.alternatives[self.alternative_index];
        style::card(ui, |ui| {
            style::title(ui, "Performance comparison");
            let improved = analyze(&self.project.conditions, &alternative.layers);
            match (baseline, improved) {
                (Ok(baseline), Ok(improved)) => {
                    comparison_table(ui, &self.project, alternative, &baseline, &improved)
                }
                (Err(error), _) => style::error(ui, format!("Baseline: {error}")),
                (_, Err(error)) => style::error(ui, format!("Alternative: {error}")),
            }
        });
    }
}

fn responsive_pair(ui: &mut Ui, mut content: impl FnMut(&mut Ui, bool)) {
    if ui.available_width() >= 930.0 {
        ui.columns(2, |columns| {
            content(&mut columns[0], true);
            content(&mut columns[1], false);
        });
    } else {
        content(ui, true);
        ui.add_space(5.0);
        content(ui, false);
    }
}

fn field(ui: &mut Ui, value: &mut f64, suffix: &str, speed: f64, width: f32) -> bool {
    let entered = *value;
    let displayed = display_number(entered);
    let numeric_display = displayed
        .parse::<f64>()
        .ok()
        .filter(|rounded| (rounded - entered).abs() <= 2.0 * f64::EPSILON * entered.abs());
    let changed = ui
        .add_sized(
            [width.min(ui.available_width()), 27.0],
            DragValue::new(value)
                .speed(speed)
                .suffix(suffix)
                .custom_formatter(move |value, _| {
                    if value == entered && numeric_display.is_some() {
                        displayed.clone()
                    } else {
                        value.to_string()
                    }
                }),
        )
        .on_hover_text("Click to type a value, or drag to adjust.")
        .changed();
    if changed && numeric_display == Some(*value) {
        *value = entered;
        return false;
    }
    changed
}

fn optional_number(
    ui: &mut Ui,
    label: &str,
    value: &mut Option<f64>,
    initial: f64,
    suffix: &str,
    speed: f64,
) {
    let mut enabled = value.is_some();
    if ui.checkbox(&mut enabled, label).changed() {
        *value = enabled.then_some(initial);
    }
    if let Some(value) = value {
        field(ui, value, suffix, speed, 147.0);
    }
}

fn energy_editor(ui: &mut Ui, energy: &mut EnergySettings) {
    ui.columns(3, |columns| {
        style::muted(&mut columns[0], "Operating hours / year");
        field(
            &mut columns[0],
            &mut energy.operating_hours_per_year,
            " h",
            1.0,
            110.0,
        );
        style::muted(&mut columns[1], "Heating efficiency");
        let mut percent = energy.heating_efficiency * 100.0;
        if field(&mut columns[1], &mut percent, " %", 0.1, 110.0) {
            energy.heating_efficiency = percent / 100.0;
        }
        style::muted(&mut columns[2], "Currency code");
        ui_with_code(&mut columns[2], &mut energy.currency);
    });
    optional_number(
        ui,
        "Use heating energy price",
        &mut energy.price_per_kwh,
        0.15,
        &format!(" {}/kWh", energy.currency),
        0.005,
    );
}

fn ui_with_code(ui: &mut Ui, currency: &mut String) {
    if ui
        .add_sized([69.0, 27.0], TextEdit::singleline(currency).char_limit(3))
        .changed()
    {
        currency.make_ascii_uppercase();
    }
}

fn material_picker(ui: &mut Ui, id: impl std::hash::Hash, layer: &mut Layer, label: &str) {
    ComboBox::from_id_salt(id)
        .width(if label.is_empty() { 26.0 } else { 112.0 })
        .selected_text(label)
        .show_ui(ui, |ui| {
            if ui.button("Custom material").clicked() {
                layer.reference_id = None;
                ui.close();
            }
            for material in MATERIALS {
                let (low, high) = material.range_w_mk;
                let text = format!(
                    "{} · k {}",
                    material.name,
                    display_number(material.nominal_w_mk)
                );
                if ui
                    .button(text)
                    .on_hover_text(format!(
                        "Typical range {low}–{high} W/(m·K). {}",
                        material.basis
                    ))
                    .clicked()
                {
                    *layer = material.layer(layer.thickness_m);
                    ui.close();
                }
            }
        });
}

fn layer_editor(ui: &mut Ui, id: &'static str, layers: &mut Vec<Layer>) {
    ui.push_id(id, |ui| {
        ui.horizontal(|ui| {
            style::title(ui, "Material layers");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(layers.len() < MAX_LAYERS, |ui| {
                    ui.menu_button("Add layer", |ui| {
                        if ui.button("Custom material").clicked() {
                            layers.push(Layer {
                                name: "Custom material".into(),
                                thickness_m: 0.025,
                                conductivity_w_mk: 0.06,
                                reference_id: None,
                            });
                            ui.close();
                        }
                        for material in MATERIALS {
                            if ui
                                .button(material.name)
                                .on_hover_text(material.basis)
                                .clicked()
                            {
                                layers.push(material.layer(0.05));
                                ui.close();
                            }
                        }
                    });
                });
            });
        });
        if layers.is_empty() {
            style::muted(ui, "Add at least one layer to analyze this assembly.");
        }
        let available = ui.available_width();
        let show_moves = available >= 370.0;
        let name_width = (available - if show_moves { 310.0 } else { 210.0 }).max(60.0);
        let mut delete = None;
        let mut reorder = None;
        Grid::new("rows")
            .striped(true)
            .spacing(vec2(6.0, 5.0))
            .show(ui, |ui| {
                for label in ["", "Material", "mm", "k (W/m·K)", "Actions"] {
                    style::muted(ui, label);
                }
                ui.end_row();
                let count = layers.len();
                for (index, layer) in layers.iter_mut().enumerate() {
                    let (marker, _) =
                        ui.allocate_exact_size(vec2(20.0, 23.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        marker.shrink2(vec2(1.0, 2.0)),
                        4,
                        plot::layer_color(layer, index),
                    );
                    ui.painter().text(
                        marker.center(),
                        egui::Align2::CENTER_CENTER,
                        (index + 1).to_string(),
                        egui::FontId::proportional(11.0),
                        BACKGROUND,
                    );
                    ui.horizontal(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut layer.name)
                                .desired_width(name_width)
                                .char_limit(120),
                        );
                        material_picker(ui, ("layer", index), layer, "");
                    });
                    let mut thickness = millimetres(layer.thickness_m);
                    if field(ui, &mut thickness, "", 1.0, 61.0) {
                        layer.thickness_m = metres(thickness);
                    }
                    if field(ui, &mut layer.conductivity_w_mk, "", 0.001, 65.0) {
                        layer.reference_id = None;
                    }
                    ui.horizontal(|ui| {
                        if show_moves {
                            if ui
                                .add_enabled(index > 0, Button::new("Up").small())
                                .on_hover_text("Move toward indoors")
                                .clicked()
                            {
                                reorder = Some((index, index - 1));
                            }
                            if ui
                                .add_enabled(index + 1 < count, Button::new("Down").small())
                                .on_hover_text("Move toward outdoors")
                                .clicked()
                            {
                                reorder = Some((index, index + 1));
                            }
                        }
                        if ui
                            .small_button("×")
                            .on_hover_text("Remove this layer")
                            .clicked()
                        {
                            delete = Some(index);
                        }
                    });
                    ui.end_row();
                }
            });
        if let Some(index) = delete {
            layers.remove(index);
        }
        if let Some((from, to)) = reorder {
            layers.swap(from, to);
        }
    });
}

fn kpi(ui: &mut Ui, label: &str, value: f64, unit: &str, color: Color32) {
    ui.label(RichText::new(label).color(MUTED).size(12.0));
    ui.label(
        RichText::new(display_number(value))
            .color(color)
            .size(24.0)
            .strong(),
    );
    ui.label(RichText::new(unit).color(MUTED).size(12.0));
}

fn summary(ui: &mut Ui, project: &Project, analysis: &Analysis) {
    let wide = ui.available_width() >= 470.0;
    let metrics = [
        ("U-value", analysis.u_value_w_m2k, "W/(m²·K)", ACCENT),
        ("Heat flux", analysis.flux_w_m2, "W/m²", TEXT),
        (
            "Total resistance",
            analysis.resistance_m2k_w,
            "m²·K/W",
            TEXT,
        ),
        ("Heat transfer", analysis.rate_w, "W", TEXT),
    ];
    for group in metrics.chunks(if wide { 4 } else { 2 }) {
        ui.columns(group.len(), |columns| {
            for (column, (label, value, unit, color)) in
                columns.iter_mut().zip(group.iter().copied())
            {
                kpi(column, label, value, unit, color);
            }
        });
    }
    ui.separator();
    let direction = if analysis.rate_w > 0.0 {
        "Outward heat flow"
    } else if analysis.rate_w < 0.0 {
        "Inward heat flow"
    } else {
        "No heat flow"
    };
    ui.label(
        RichText::new(direction)
            .color(if analysis.rate_w < 0.0 { COOL } else { WARM })
            .strong(),
    );
    match annual_energy(analysis, &project.energy) {
        Ok(energy) => {
            let (label, amount) = if analysis.rate_w < 0.0 {
                ("Annual heat gain", energy.heat_gain_kwh)
            } else {
                ("Annual heat loss", energy.heat_loss_kwh)
            };
            ui.label(format!(
                "{label}  {} kWh/year  ·  Heating cost  {}",
                display_number(amount),
                optional_amount(
                    energy.heating_cost,
                    &format!("{}/year", project.energy.currency)
                )
            ));
        }
        Err(error) => style::error(ui, error.to_string()),
    }
}

fn film_note(ui: &mut Ui, project: &Project) {
    if project.conditions.inside_h_w_m2k.is_some() || project.conditions.outside_h_w_m2k.is_some() {
        style::muted(
            ui,
            "Colored end segments show air-to-surface temperature drops on a schematic width.",
        );
    }
}

fn measurements(ui: &mut Ui, id: &str, content: impl FnOnce(&mut Ui)) {
    Grid::new(id)
        .striped(true)
        .num_columns(2)
        .spacing(vec2(20.0, 7.0))
        .show(ui, content);
}

fn table_pair(ui: &mut Ui, name: &str, value: String) {
    ui.add(egui::Label::new(name).truncate());
    ui.label(RichText::new(value).monospace().small());
    ui.end_row();
}

fn interface_table(ui: &mut Ui, analysis: &Analysis, layers: usize) {
    Grid::new("thermal_interfaces")
        .striped(true)
        .num_columns(3)
        .spacing(vec2(20.0, 7.0))
        .show(ui, |ui| {
            for label in ["Location", "Depth (mm)", "Temp. (°C)"] {
                style::muted(ui, label);
            }
            ui.end_row();
            for (index, (&depth, &temperature)) in analysis
                .depth_m
                .iter()
                .zip(&analysis.interface_c)
                .enumerate()
            {
                ui.label(interface_name(index, layers));
                ui.label(display_number(millimetres(depth)));
                ui.label(display_number(temperature));
                ui.end_row();
            }
        });
}

fn optional_amount(amount: Option<f64>, unit: &str) -> String {
    amount.map_or_else(
        || "—".into(),
        |amount| format!("{} {unit}", display_number(amount)),
    )
}

fn energy_table(ui: &mut Ui, energy: AnnualEnergy, settings: &EnergySettings) {
    measurements(ui, "energy_details", |ui| {
        table_pair(
            ui,
            "Heat loss",
            format!("{} kWh/year", display_number(energy.heat_loss_kwh)),
        );
        table_pair(
            ui,
            "Heat gain",
            format!("{} kWh/year", display_number(energy.heat_gain_kwh)),
        );
        table_pair(
            ui,
            "Purchased heat",
            format!("{} kWh/year", display_number(energy.purchased_heating_kwh)),
        );
        table_pair(
            ui,
            "Heating cost",
            optional_amount(energy.heating_cost, &format!("{}/year", settings.currency)),
        );
    });
    if settings.price_per_kwh.is_none() {
        style::muted(ui, "Set a heating energy price to estimate cost.");
    }
    if energy.heat_gain_kwh > 0.0 {
        style::muted(
            ui,
            "Inward heat gain is reported separately. Cooling energy and cost are outside the model.",
        );
    }
}

fn comparison_table(
    ui: &mut Ui,
    project: &Project,
    alternative: &Alternative,
    before: &Analysis,
    after: &Analysis,
) {
    let currency = format!("{}/year", project.energy.currency);
    let base_energy = annual_energy(before, &project.energy);
    let improved_energy = annual_energy(after, &project.energy);
    let row = |ui: &mut Ui, label: &str, baseline: String, improved: String| {
        ui.label(label);
        ui.label(RichText::new(baseline).monospace().small());
        ui.label(RichText::new(improved).monospace().small().color(ACCENT));
        ui.end_row();
    };
    Grid::new("comparison_metrics")
        .striped(true)
        .spacing(vec2(25.0, 7.0))
        .show(ui, |ui| {
            for label in ["Quantity", "Baseline", "Alternative"] {
                style::muted(ui, label);
            }
            ui.end_row();
            for (label, base, improved, unit) in [
                (
                    "Total resistance",
                    before.resistance_m2k_w,
                    after.resistance_m2k_w,
                    "m²·K/W",
                ),
                (
                    "U-value",
                    before.u_value_w_m2k,
                    after.u_value_w_m2k,
                    "W/(m²·K)",
                ),
                (
                    "Signed heat flux",
                    before.flux_w_m2,
                    after.flux_w_m2,
                    "W/m²",
                ),
                ("Signed heat transfer", before.rate_w, after.rate_w, "W"),
            ] {
                row(
                    ui,
                    label,
                    optional_amount(Some(base), unit),
                    optional_amount(Some(improved), unit),
                );
            }
            if let (Ok(base), Ok(improved)) = (&base_energy, &improved_energy) {
                for (label, b, i) in [
                    (
                        "Annual heat loss",
                        base.heat_loss_kwh,
                        improved.heat_loss_kwh,
                    ),
                    (
                        "Annual heat gain",
                        base.heat_gain_kwh,
                        improved.heat_gain_kwh,
                    ),
                    (
                        "Purchased heating energy",
                        base.purchased_heating_kwh,
                        improved.purchased_heating_kwh,
                    ),
                ] {
                    row(
                        ui,
                        label,
                        optional_amount(Some(b), "kWh/year"),
                        optional_amount(Some(i), "kWh/year"),
                    );
                }
                row(
                    ui,
                    "Heating cost",
                    optional_amount(base.heating_cost, &currency),
                    optional_amount(improved.heating_cost, &currency),
                );
            }
        });
    ui.separator();
    match base_energy.and_then(|base| savings(base, improved_energy?, alternative.installed_cost)) {
        Ok(saved) => {
            ui.label(format!(
                "Annual heat loss avoided: {} kWh  ·  Annual heat gain avoided: {} kWh",
                display_number(saved.heat_loss_kwh),
                display_number(saved.heat_gain_avoided_kwh)
            ));
            ui.label(format!(
                "Annual heating cost saved: {}  ·  Simple payback: {}",
                optional_amount(saved.heating_cost, &project.energy.currency),
                optional_amount(saved.payback_years, "years")
            ));
            if saved.payback_years.is_none() {
                style::muted(
                    ui,
                    "Payback requires an installed cost and positive annual heating cost savings.",
                );
            }
        }
        Err(error) => style::error(ui, error.to_string()),
    }
}
