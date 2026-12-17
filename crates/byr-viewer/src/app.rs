//! Главное окно просмотрщика: панели, ввод, рендер и горячие клавиши.

use crate::channels::CHANNEL_NAMES;
use crate::config::{Config, Language, Theme};
use crate::i18n::I18n;
use crate::image;
use eframe::egui;
use egui::{Color32, Modifiers, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use std::path::{Path, PathBuf};

/// Минимальный и максимальный масштаб (10% … 800%).
const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 8.0;

/// Размер одной плитки шахматного фона в пикселях экрана.
const CHECKER_TILE: f32 = 256.0;

/// Состояние приложения.
pub struct ViewerApp {
    i18n: I18n,
    config: Config,
    /// Контекст egui (дешёвый клон на базе `Arc`), нужен вне кадра.
    ctx: egui::Context,

    // Открытый файл.
    path: Option<PathBuf>,
    header: Option<botyris::header::Header>,
    file_size: u64,
    decoded: Option<image::DecodedImage>,
    password: String,

    // Текстуры.
    texture: Option<TextureHandle>,
    checker: Option<TextureHandle>,
    /// Размер текстуры превью.
    tex_size: [usize; 2],
    /// Исходный размер изображения.
    full_size: [usize; 2],
    downscaled: bool,
    full_render: bool,

    // Масштаб и панорама.
    zoom: f32,
    pan: Vec2,

    // Статус-бар.
    status_error: Option<String>,
    status_message: Option<String>,

    // Первый запуск.
    show_language_dialog: bool,

    // Отложенные действия (файловые диалоги блокируют поток).
    wants_open: bool,
    wants_save: bool,
    wants_close: bool,
    wants_fullscreen: bool,

    last_dir: Option<PathBuf>,
    last_title: Option<String>,
}

impl ViewerApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: Config, first_run: bool) -> Self {
        let i18n = I18n::new(config.language);
        let checker = Some(cc.egui_ctx.load_texture(
            "byr-checker",
            image::checker_image(config.theme),
            TextureOptions::LINEAR_REPEAT,
        ));
        Self {
            i18n,
            config,
            ctx: cc.egui_ctx.clone(),
            path: None,
            header: None,
            file_size: 0,
            decoded: None,
            password: String::new(),
            texture: None,
            checker,
            tex_size: [0, 0],
            full_size: [0, 0],
            downscaled: false,
            full_render: false,
            zoom: 1.0,
            pan: Vec2::ZERO,
            status_error: None,
            status_message: None,
            show_language_dialog: first_run,
            wants_open: false,
            wants_save: false,
            wants_close: false,
            wants_fullscreen: false,
            last_dir: None,
            last_title: None,
        }
    }

    /// Применяет выбранную тему и перестраивает шахматный фон под неё.
    pub fn apply_theme(&mut self, ctx: &egui::Context) {
        let visuals = match self.config.theme {
            Theme::Dark => egui::Visuals::dark(),
            Theme::Light => egui::Visuals::light(),
        };
        ctx.set_visuals(visuals);
        if let Some(checker) = &mut self.checker {
            checker.set(
                image::checker_image(self.config.theme),
                TextureOptions::LINEAR_REPEAT,
            );
        }
    }

    fn save_config(&mut self) {
        self.config.last_dir = self.last_dir.clone();
        self.config.save();
    }

    fn set_error(&mut self, error: &botyris::Error) {
        self.status_error = Some(image::error_text(self.i18n.lang, error));
        self.status_message = None;
    }

    /// Нужно ли ждать пароль для расшифровки открытого файла.
    fn needs_decrypt(&self) -> bool {
        self.header
            .as_ref()
            .is_some_and(|header| header.encrypted)
            && self.decoded.is_none()
    }

    fn clear_image(&mut self) {
        self.path = None;
        self.header = None;
        self.file_size = 0;
        self.decoded = None;
        self.texture = None;
        self.password.clear();
        self.tex_size = [0, 0];
        self.full_size = [0, 0];
        self.downscaled = false;
        self.full_render = false;
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.status_error = None;
        self.status_message = Some(self.i18n.t("no_file").to_owned());
    }

    /// Открывает файл: сначала читает заголовок, затем (если не зашифрован) декодирует.
    fn open_path(&mut self, path: &Path) {
        self.status_error = None;
        self.status_message = None;
        self.password.clear();
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.full_render = false;

        let file_size = std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
        let header = match botyris::encoder::read_header(path) {
            Ok(header) => header,
            Err(error) => {
                self.clear_image();
                self.set_error(&error);
                return;
            }
        };

        self.path = Some(path.to_path_buf());
        self.header = Some(header);
        self.file_size = file_size;
        self.full_size = [usize::from(header.width), usize::from(header.height)];
        self.decoded = None;
        self.texture = None;
        self.tex_size = [0, 0];
        self.downscaled = false;

        if header.encrypted {
            self.status_message = Some(self.i18n.t("encrypted_status").to_owned());
        } else {
            self.decode_with(None);
        }
    }

    /// Декодирует открытый файл с указанным паролем (или без него).
    fn decode_with(&mut self, password: Option<&str>) {
        let Some(path) = self.path.clone() else {
            return;
        };
        match image::decode_file(&path, password) {
            Ok(decoded) => {
                self.decoded = Some(decoded);
                self.status_error = None;
                self.status_message = Some(self.i18n.t("opened_status").to_owned());
                self.rebuild_texture();
            }
            Err(error) => {
                self.decoded = None;
                self.texture = None;
                self.set_error(&error);
            }
        }
    }

    /// Пересобирает текстуру превью с текущей маской каналов.
    fn rebuild_texture(&mut self) {
        let Some(decoded) = &self.decoded else {
            return;
        };
        let max_texture_side = self
            .ctx
            .input(|input| input.max_texture_side)
            .clamp(1024, 8192);
        let (color, size, downscaled) = image::build_color_image(
            decoded,
            &self.config.channel_mask,
            max_texture_side,
            self.full_render,
        );
        match &mut self.texture {
            Some(texture) => texture.set(color, TextureOptions::LINEAR),
            None => {
                self.texture = Some(
                    self.ctx
                        .load_texture("byr-image", color, TextureOptions::LINEAR),
                );
            }
        }
        self.tex_size = size;
        self.downscaled = downscaled;
    }

    /// Обновляет заголовок окна: «Botyris Viewer — {имя файла}».
    fn update_title(&mut self, ctx: &egui::Context) {
        let title = match self.path.as_ref().and_then(|path| path.file_name()) {
            Some(name) => format!(
                "{} — {}",
                self.i18n.t("app_title"),
                name.to_string_lossy()
            ),
            None => self.i18n.t("app_title").to_owned(),
        };
        if self.last_title.as_deref() != Some(title.as_str()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = Some(title);
        }
    }
}

impl eframe::App for ViewerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Первый запуск: модальный выбор языка, остальной UI не показываем.
        if self.show_language_dialog {
            self.draw_language_dialog(ctx);
            return;
        }

        self.show_top_panel(ctx);
        self.show_side_panel(ctx);
        self.show_bottom_panel(ctx);
        self.show_central(ctx);

        self.handle_shortcuts(ctx);
        self.handle_dropped_files(ctx);

        // Блокирующие файловые диалоги запускаем после отрисовки кадра.
        if self.wants_open {
            self.wants_open = false;
            self.open_dialog();
        }
        if self.wants_save {
            self.wants_save = false;
            self.save_png();
        }
        if self.wants_close {
            self.wants_close = false;
            self.clear_image();
        }
        if self.wants_fullscreen {
            self.wants_fullscreen = false;
            let fullscreen = ctx
                .input(|input| input.viewport().fullscreen)
                .unwrap_or(false);
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fullscreen));
        }

        self.update_title(ctx);
    }
}

// -----------------------------------------------------------------------------
// Панели
// -----------------------------------------------------------------------------

impl ViewerApp {
    /// Строка «метка: значение» в боковой панели.
    fn meta_row(ui: &mut egui::Ui, label: &str, value: &str) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(label).strong());
            ui.label(value);
        });
    }

    fn show_top_panel(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button(format!("{} …", self.i18n.t("open"))).clicked() {
                    self.wants_open = true;
                }
                if ui
                    .add_enabled(
                        self.decoded.is_some(),
                        egui::Button::new(self.i18n.t("save_png")),
                    )
                    .clicked()
                {
                    self.wants_save = true;
                }
                if ui
                    .add_enabled(
                        self.path.is_some(),
                        egui::Button::new(self.i18n.t("close")),
                    )
                    .clicked()
                {
                    self.wants_close = true;
                }

                ui.separator();

                // Масштаб: кнопки и текущее значение.
                if ui.button("−").clicked() {
                    self.zoom = (self.zoom / 1.2).clamp(MIN_ZOOM, MAX_ZOOM);
                }
                ui.label(format!("{:.0}%", self.zoom * 100.0));
                if ui.button("+").clicked() {
                    self.zoom = (self.zoom * 1.2).clamp(MIN_ZOOM, MAX_ZOOM);
                }
                if ui.button(self.i18n.t("reset_zoom")).clicked() {
                    self.zoom = 1.0;
                    self.pan = Vec2::ZERO;
                }

                ui.separator();

                // Язык интерфейса.
                egui::ComboBox::from_id_salt("byr-language")
                    .selected_text(self.i18n.lang.label())
                    .show_ui(ui, |ui| {
                        for language in [Language::Ru, Language::En] {
                            if ui
                                .selectable_value(
                                    &mut self.config.language,
                                    language,
                                    language.label(),
                                )
                                .changed()
                            {
                                self.i18n.lang = language;
                                self.save_config();
                            }
                        }
                    });

                // Тема оформления.
                let theme_label = match self.config.theme {
                    Theme::Dark => self.i18n.t("dark"),
                    Theme::Light => self.i18n.t("light"),
                };
                if ui.button(theme_label).clicked() {
                    self.config.theme = match self.config.theme {
                        Theme::Dark => Theme::Light,
                        Theme::Light => Theme::Dark,
                    };
                    self.apply_theme(ui.ctx());
                    self.save_config();
                }

                ui.separator();

                let fullscreen = ctx
                    .input(|input| input.viewport().fullscreen)
                    .unwrap_or(false);
                let label = if fullscreen {
                    self.i18n.t("exit_fullscreen")
                } else {
                    self.i18n.t("fullscreen")
                };
                if ui.button(label).clicked() {
                    self.wants_fullscreen = true;
                }
            });
        });
    }

    fn show_side_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("metadata")
            .resizable(false)
            .default_width(280.0)
            .show(ctx, |ui| {
                ui.heading(self.i18n.t("metadata"));
                ui.separator();

                if let Some(header) = &self.header {
                    let file_name = self
                        .path
                        .as_ref()
                        .and_then(|path| path.file_name())
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| self.i18n.t("no_file").to_owned());
                    Self::meta_row(ui, self.i18n.t("file_name"), &file_name);

                    let size = format!("{} {}", self.file_size, self.i18n.t("bytes"));
                    Self::meta_row(ui, self.i18n.t("file_size"), &size);

                    Self::meta_row(
                        ui,
                        self.i18n.t("format_version"),
                        &header.version.to_string(),
                    );
                    Self::meta_row(
                        ui,
                        self.i18n.t("resolution"),
                        &format!("{} × {}", header.width, header.height),
                    );
                    Self::meta_row(
                        ui,
                        self.i18n.t("depth"),
                        &format!("{} {}", header.depth, self.i18n.t("depth_unit")),
                    );

                    let encryption = if header.encrypted {
                        self.i18n.t("encrypted_value")
                    } else {
                        self.i18n.t("plaintext_value")
                    };
                    Self::meta_row(ui, self.i18n.t("encryption"), encryption);
                } else {
                    ui.label(self.i18n.t("no_file"));
                }

                // Пароль для зашифрованных файлов.
                if self.needs_decrypt() {
                    ui.separator();
                    ui.label(self.i18n.t("password"));
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut self.password)
                            .password(true)
                            .hint_text(self.i18n.t("password_hint")),
                    );
                    let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
                    if ui.button(self.i18n.t("decrypt")).clicked()
                        || (response.lost_focus() && enter)
                    {
                        let password = self.password.clone();
                        self.decode_with(Some(&password));
                    }
                }

                // Предупреждение о большом изображении.
                let large = self.full_size.iter().any(|&side| side > image::LARGE_IMAGE_SIDE);
                if large {
                    ui.separator();
                    ui.colored_label(
                        Color32::from_rgb(255, 170, 0),
                        self.i18n.t("large_image_warn"),
                    );
                    let label = if self.full_render {
                        self.i18n.t("preview_render")
                    } else {
                        self.i18n.t("full_render")
                    };
                    if ui.button(label).clicked() {
                        self.full_render = !self.full_render;
                        self.rebuild_texture();
                    }
                }

                if self.decoded.is_some() {
                    ui.separator();
                    let texture = format!("{}×{}", self.tex_size[0], self.tex_size[1]);
                    Self::meta_row(ui, self.i18n.t("texture"), &texture);
                    if self.downscaled {
                        let full = format!("{}×{}", self.full_size[0], self.full_size[1]);
                        ui.label(
                            egui::RichText::new(format!("{}: {full}", self.i18n.t("resolution")))
                                .weak(),
                        );
                    }
                }
            });
    }

    fn show_bottom_panel(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            // Инспектор каналов.
            if self.decoded.is_some() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(self.i18n.t("channels")).strong());
                    for (index, name) in CHANNEL_NAMES.iter().enumerate() {
                        if ui
                            .checkbox(&mut self.config.channel_mask[index], *name)
                            .changed()
                        {
                            self.rebuild_texture();
                            self.save_config();
                        }
                    }
                    ui.separator();
                    if ui.small_button(self.i18n.t("all")).clicked() {
                        self.config.channel_mask = [true; 8];
                        self.rebuild_texture();
                        self.save_config();
                    }
                    if ui.small_button(self.i18n.t("none")).clicked() {
                        self.config.channel_mask = [false; 8];
                        self.rebuild_texture();
                        self.save_config();
                    }
                });
                ui.label(egui::RichText::new(self.i18n.t("channels_hint")).weak());
                ui.separator();
            }

            // Статус-бар.
            ui.horizontal_wrapped(|ui| {
                let path = self
                    .path
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| self.i18n.t("no_file").to_owned());
                ui.label(format!("{}: {}", self.i18n.t("path"), path));
                ui.separator();
                ui.label(format!("{}: {} {}", self.i18n.t("file_size"), self.file_size, self.i18n.t("bytes")));
                ui.separator();

                let state = if self.needs_decrypt() {
                    self.i18n.t("encrypted_status")
                } else if self.decoded.is_some() {
                    self.i18n.t("opened_status")
                } else {
                    self.i18n.t("no_file")
                };
                ui.label(state);
                ui.separator();
                ui.label(format!("{}: {:.0}%", self.i18n.t("zoom"), self.zoom * 100.0));

                if let Some(message) = &self.status_message {
                    ui.separator();
                    ui.label(message);
                }
                if let Some(error) = &self.status_error {
                    ui.separator();
                    ui.colored_label(
                        Color32::from_rgb(255, 90, 90),
                        format!("{}: {}", self.i18n.t("error"), error),
                    );
                }
            });
        });
    }

    /// Центральная область: шахматный фон и изображение с масштабом и панорамой.
    fn show_central(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            let panel_rect = ui.max_rect();

            // Взаимодействие с мышью обрабатываем до отрисовки.
            let response = ui.allocate_rect(panel_rect, egui::Sense::drag());
            self.handle_zoom(ctx, &response, panel_rect);
            if response.dragged() {
                self.pan += response.drag_delta();
            }

            let painter = ui.painter().with_clip_rect(panel_rect);
            let background = if self.config.theme == Theme::Dark {
                Color32::from_rgb(22, 22, 26)
            } else {
                Color32::from_rgb(240, 240, 242)
            };
            painter.rect_filled(panel_rect, 0.0, background);

            match &self.texture {
                Some(texture) => {
                    let image_size = Vec2::new(self.tex_size[0] as f32, self.tex_size[1] as f32);
                    let fit = (panel_rect.width() / image_size.x)
                        .min(panel_rect.height() / image_size.y);
                    let base_size = image_size * fit;
                    let size = base_size * self.zoom;
                    let center = panel_rect.center() + self.pan;
                    let image_rect = Rect::from_center_size(center, size);

                    // Шахматный фон только под видимой частью изображения.
                    let visible = panel_rect.intersect(image_rect);
                    if let Some(checker) = &self.checker {
                        if visible.is_positive() {
                            let uv = Rect::from_min_max(
                                Pos2::new(
                                    visible.min.x / CHECKER_TILE,
                                    visible.min.y / CHECKER_TILE,
                                ),
                                Pos2::new(
                                    visible.max.x / CHECKER_TILE,
                                    visible.max.y / CHECKER_TILE,
                                ),
                            );
                            painter.image(checker.id(), visible, uv, Color32::WHITE);
                        }
                    }

                    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                    painter.image(texture.id(), image_rect, uv, Color32::WHITE);
                    painter.rect_stroke(
                        image_rect,
                        0.0,
                        egui::Stroke::new(1.0, Color32::from_gray(90)),
                        egui::StrokeKind::Inside,
                    );
                }
                None => {
                    let text = self.i18n.t("drop_hint");
                    let galley = painter.layout_no_wrap(
                        text.to_owned(),
                        egui::FontId::proportional(16.0),
                        Color32::from_gray(150),
                    );
                    let position = panel_rect.center() - galley.size() / 2.0;
                    painter.galley(position, galley, Color32::from_gray(150));
                }
            }

            // Подсветка при перетаскивании файла в окно.
            if !ctx.input(|input| input.raw.hovered_files.is_empty()) {
                painter.rect_filled(
                    panel_rect,
                    0.0,
                    Color32::from_rgba_unmultiplied(90, 140, 255, 40),
                );
                painter.rect_stroke(
                    panel_rect,
                    0.0,
                    egui::Stroke::new(2.0, Color32::from_rgb(90, 140, 255)),
                    egui::StrokeKind::Inside,
                );
            }
        });
    }

    /// Модальное окно выбора языка при первом запуске.
    fn draw_language_dialog(&mut self, ctx: &egui::Context) {
        egui::Window::new(self.i18n.t("choose_language"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(self.i18n.t("welcome"));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    for language in [Language::Ru, Language::En] {
                        if ui
                            .selectable_label(self.config.language == language, language.label())
                            .clicked()
                        {
                            self.config.language = language;
                            self.i18n.lang = language;
                            self.show_language_dialog = false;
                            self.apply_theme(ui.ctx());
                            self.save_config();
                        }
                    }
                });
            });
    }
}

// -----------------------------------------------------------------------------
// Ввод
// -----------------------------------------------------------------------------

impl ViewerApp {
    /// Масштабирование колёсиком мыши (и жестом зума) вокруг курсора.
    fn handle_zoom(&mut self, ctx: &egui::Context, response: &egui::Response, panel_rect: Rect) {
        let mut wheel = 0.0_f32;
        let mut gesture = 1.0_f32;
        ctx.input(|input| {
            for event in &input.events {
                match event {
                    egui::Event::MouseWheel { delta, .. } => wheel += delta.y,
                    egui::Event::Zoom(factor) => gesture *= factor,
                    _ => {}
                }
            }
        });

        let factor = if gesture != 1.0 {
            gesture
        } else {
            (-wheel * 0.2).exp()
        };
        if (factor - 1.0).abs() < f32::EPSILON {
            return;
        }

        let old_zoom = self.zoom;
        let new_zoom = (old_zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        if new_zoom == old_zoom {
            return;
        }

        // Точка под курсором должна остаться на месте.
        let cursor = response.hover_pos().unwrap_or(panel_rect.center());
        let center = panel_rect.center() + self.pan;
        let relative = cursor - center;
        let new_center = cursor - relative * (new_zoom / old_zoom);
        self.pan = new_center - panel_rect.center();
        self.zoom = new_zoom;
    }

    /// Горячие клавиши: Ctrl+O/S/W/0/=/−, F11 и Escape.
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let mut open = false;
        let mut save = false;
        let mut close = false;
        let mut fullscreen = false;
        let mut reset_zoom = false;

        ctx.input_mut(|input| {
            let command = Modifiers::COMMAND;
            if input.consume_shortcut(&egui::KeyboardShortcut::new(command, egui::Key::O)) {
                open = true;
            }
            if input.consume_shortcut(&egui::KeyboardShortcut::new(command, egui::Key::S)) {
                save = true;
            }
            if input.consume_shortcut(&egui::KeyboardShortcut::new(command, egui::Key::W)) {
                close = true;
            }
            if input.consume_shortcut(&egui::KeyboardShortcut::new(
                Modifiers::NONE,
                egui::Key::F11,
            )) {
                fullscreen = true;
            }
            if input.consume_shortcut(&egui::KeyboardShortcut::new(
                Modifiers::NONE,
                egui::Key::Escape,
            )) {
                reset_zoom = true;
            }
            if input.consume_shortcut(&egui::KeyboardShortcut::new(
                command,
                egui::Key::Num0,
            )) {
                reset_zoom = true;
            }
            if input.consume_shortcut(&egui::KeyboardShortcut::new(
                command,
                egui::Key::Equals,
            )) || input.consume_shortcut(&egui::KeyboardShortcut::new(
                command,
                egui::Key::Plus,
            )) {
                self.zoom = (self.zoom * 1.2).clamp(MIN_ZOOM, MAX_ZOOM);
            }
            if input.consume_shortcut(&egui::KeyboardShortcut::new(
                command,
                egui::Key::Minus,
            )) {
                self.zoom = (self.zoom / 1.2).clamp(MIN_ZOOM, MAX_ZOOM);
            }
        });

        self.wants_open = self.wants_open || open;
        self.wants_save = self.wants_save || save;
        self.wants_close = self.wants_close || close;
        self.wants_fullscreen = self.wants_fullscreen || fullscreen;
        if reset_zoom {
            self.zoom = 1.0;
            self.pan = Vec2::ZERO;
        }
    }

    /// Обрабатывает файлы, перетащенные в окно.
    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|input| input.raw.dropped_files.clone());
        for file in dropped {
            if let Some(path) = file.path {
                self.last_dir = path.parent().map(|parent| parent.to_path_buf());
                self.open_path(&path);
                self.save_config();
            }
        }
    }

    /// Нативный диалог открытия .byr.
    fn open_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new();
        dialog = dialog.add_filter(self.i18n.t("filter_byr"), &["byr"]);
        if let Some(dir) = &self.last_dir {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.pick_file() {
            self.last_dir = path.parent().map(|parent| parent.to_path_buf());
            self.open_path(&path);
            self.save_config();
        }
    }

    /// Сохранение текущего состояния в PNG.
    fn save_png(&mut self) {
        let Some(decoded) = &self.decoded else {
            self.status_error = Some(self.i18n.t("no_file").to_owned());
            return;
        };

        let file_name = self
            .path
            .as_ref()
            .and_then(|path| path.file_stem())
            .map(|stem| format!("{}.png", stem.to_string_lossy()))
            .unwrap_or_else(|| "image.png".to_owned());

        let mut dialog = rfd::FileDialog::new();
        dialog = dialog
            .add_filter(self.i18n.t("filter_png"), &["png"])
            .set_file_name(file_name);
        if let Some(dir) = &self.last_dir {
            dialog = dialog.set_directory(dir);
        }

        if let Some(output) = dialog.save_file() {
            match image::export_png(decoded, &self.config.channel_mask, &output) {
                Ok(()) => {
                    self.status_error = None;
                    self.status_message = Some(self.i18n.t("export_ok").to_owned());
                }
                Err(error) => {
                    self.status_message = None;
                    self.set_error(&error);
                }
            }
        }
    }
}
