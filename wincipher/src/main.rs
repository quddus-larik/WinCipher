#![allow(dead_code)]

mod ui;

use std::path::PathBuf;

// GPUI Kit core
use gpui_kit::*;

// GPUI Kit components
use gpui_kit::component::{
    ActiveTheme,
    Disableable as _,
    button::{Button, ButtonVariants},
    label::Label,
};

// GPUI Kit utilities
use gpui_kit::prelude::FluentBuilder;

use ui::app::AppConfig;
use ui::app_theme;
use ui::tabs::{Tab, Tabs};
use ui::theme::UiTheme;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveMode {
    Convert,
    Optimize,
}

pub struct MainApp {
    is_working: bool,
    active_mode: ActiveMode,
    files: Vec<PathBuf>,
    is_dragging_file: bool,
}

impl MainApp {
    pub fn new() -> Self {
        Self {
            is_working: false,
            active_mode: ActiveMode::Convert,
            files: Vec::new(),
            is_dragging_file: false,
        }
    }

    fn add_files(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if self.is_working || paths.is_empty() {
            return;
        }

        self.files.extend(paths);
        cx.notify();
    }

    fn remove_file(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.is_working || index >= self.files.len() {
            return;
        }

        self.files.remove(index);
        cx.notify();
    }
}

impl Render for MainApp {
    fn render(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let has_files = !self.files.is_empty();
        let disabled = self.is_working;
        let radius = UiTheme::read(cx).radius;
        let view = cx.entity();

        div()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(cx.theme().background)

            // Header
            .child(
                div()
                    .h(px(36.0))
                    .w_full()
                    .flex()
                    .items_center()
                    .px_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(Label::new("File Converter")),
            )

            // Main Content
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_col()

                    // File Drop Area
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .overflow_y_hidden()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .p_4()
                            .when(!has_files, |this| {
                                this.items_center().justify_center()
                            })
                            .when(has_files, |this| {
                                this.items_stretch().justify_start()
                            })

                            // Drag Events
                            .on_drag_move::<ExternalPaths>(
                                cx.listener(|this, _, _window, cx| {
                                    if !this.is_working && !this.is_dragging_file {
                                        this.is_dragging_file = true;
                                        cx.notify();
                                    }
                                }),
                            )
                            .on_drop::<ExternalPaths>(
                                cx.listener(|this, paths: &ExternalPaths, _window, cx| {
                                    this.is_dragging_file = false;
                                    this.add_files(paths.paths().to_vec(), cx);
                                }),
                            )

                            // File List / Empty State
                            .child(
                                if has_files {
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .children(
                                            self.files
                                                .iter()
                                                .enumerate()
                                                .map(|(idx, path)| {
                                                    let name = path
                                                        .file_name()
                                                        .and_then(|n| n.to_str())
                                                        .unwrap_or("unknown")
                                                        .to_string();

                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .px_3()
                                                        .py_2()
                                                        .rounded(radius.md)
                                                        .bg(cx.theme().muted)
                                                        .child(Label::new(name))
                                                        .child(
                                                            Button::new(("remove", idx))
                                                                .ghost()
                                                                .disabled(disabled)
                                                                .label("Remove")
                                                                .on_click(cx.listener(
                                                                    move |this, _, _window, cx| {
                                                                        this.remove_file(idx, cx);
                                                                    },
                                                                )),
                                                        )
                                                }),
                                        )
                                        .into_any_element()
                                } else {
                                    div()
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .gap_1()
                                        .child(Label::new(
                                            if self.is_dragging_file {
                                                "Drop files here"
                                            } else {
                                                "Drop images, audio, DOC/DOCX, or PDF files to start"
                                            },
                                        ))
                                        .into_any_element()
                                },
                            ),
                    )

                    // Bottom Toolbar
                    .child(
                        div()
                            .w_full()
                            .px_3()
                            .pb_3()
                            .flex()
                            .items_center()
                            .justify_between()

                            // Settings
                            .child(
                                Button::new("settings-btn")
                                    .secondary()
                                    .label("Settings")
                                    .disabled(true),
                            )

                            // Conversion Modes
                            .child(
                                Tabs::new("mode-tabs")
                                    .selected(match self.active_mode {
                                        ActiveMode::Convert => "convert",
                                        ActiveMode::Optimize => "optimize",
                                    })
                                    .aria_label("Conversion mode")
                                    .item(
                                        Tab::new("mode-convert", "convert", "Convert")
                                            .disabled(disabled),
                                    )
                                    .item(
                                        Tab::new("mode-optimize", "optimize", "Optimize")
                                            .disabled(true),
                                    )
                                    .on_change(move |value, _window, cx| {
                                        let mode = if value.as_ref() == "optimize" {
                                            ActiveMode::Optimize
                                        } else {
                                            ActiveMode::Convert
                                        };
                                        let _ = view.update(cx, |this, cx| {
                                            this.active_mode = mode;
                                            cx.notify();
                                        });
                                    }),
                            )

                            // Add Files
                            .child(
                                Button::new("add-files-btn")
                                    .secondary()
                                    .label("Add Files")
                                    .disabled(disabled)
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        let _ = (this, cx);
                                    })),
                            ),
                    ),
            )
    }
}

// Application Entry Point
fn main() {
    ui::app::run(
        AppConfig::new("File Converter")
            .themes(app_theme::light(), app_theme::dark())
            .appearance(app_theme::APPEARANCE),
        |_window, _cx| MainApp::new(),
    );
}
