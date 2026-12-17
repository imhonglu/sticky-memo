//! 메모 색상 선택과 사용자 색상 편집을 한 팝오버에서 처리합니다.

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, TITLE_BAR_HEIGHT,
    button::{Button, ButtonVariants as _},
    input::{Input, InputEvent, InputState},
    popover::{Popover, PopoverState},
    tooltip::Tooltip,
};
use gpui_kit::{
    Anchor, Div, Entity, Focusable as _, SharedString, Subscription, WeakEntity, Window,
    assets::IconName, base::Toggle, div, prelude::*, px,
};

use sticky_memo_domain::{ColorPresetId, CustomColorPreset, NoteColor, StickyColor};

use super::StickyNoteView;
use crate::theme::{
    self, DerivedStickyTheme, StickyThemeColors, derive_custom_sticky_theme, layout, radius, space,
    sticky_error_action_button, sticky_icon_button, typography,
};

const QUICK_SEEDS: [u32; 10] = [
    0xEF_E5_D1, 0xF3_E2_D8, 0xE4_E8_D4, 0xDD_EB_F2, 0xEA_E2_F4, 0xF4_E1_E8, 0x2B_2B_2E, 0x25_30_28,
    0x23_2A_38, 0x33_29_26,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    New,
    Edit(ColorPresetId),
}

/// 이름을 입력하기 전에도 유효한 HEX는 미리 볼 수 있습니다.
struct ColorDraft {
    preview: Option<DerivedStickyTheme>,
    save_values: Option<(String, u32)>,
}

impl ColorDraft {
    fn from_inputs(name: &str, hex: &str) -> Self {
        let rgb = CustomColorPreset::parse_rgb_hex(hex);
        Self {
            preview: rgb.map(derive_custom_sticky_theme),
            save_values: CustomColorPreset::normalize_name(name).ok().zip(rgb),
        }
    }
}

pub(super) struct ColorEditorState {
    mode: Option<Mode>,
    name_input: Entity<InputState>,
    hex_input: Entity<InputState>,
    _changes: [Subscription; 2],
}

impl ColorEditorState {
    pub(super) fn new(window: &mut Window, cx: &mut Context<'_, StickyNoteView>) -> Self {
        let name_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("색상 이름 (최대 32자)"));
        let hex_input = cx.new(|cx| InputState::new(window, cx).placeholder("#RRGGBB"));
        let changes = [&name_input, &hex_input].map(|input| {
            cx.subscribe(input, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            })
        });
        Self {
            mode: None,
            name_input,
            hex_input,
            _changes: changes,
        }
    }

    fn begin(
        &mut self,
        preset: Option<&CustomColorPreset>,
        window: &mut Window,
        cx: &mut Context<'_, StickyNoteView>,
    ) {
        let (mode, name, rgb) = match preset {
            Some(preset) => (
                Mode::Edit(preset.id),
                preset.name.as_str(),
                preset.background_rgb,
            ),
            None => (Mode::New, "", QUICK_SEEDS[0]),
        };
        self.mode = Some(mode);
        self.name_input.update(cx, |input, cx| {
            input.set_value(name, window, cx);
            input.focus(window, cx);
        });
        self.hex_input.update(cx, |input, cx| {
            input.set_value(CustomColorPreset::format_rgb_hex(rgb), window, cx);
        });
        cx.notify();
    }
}

impl StickyNoteView {
    pub(super) fn color_popover(
        &self,
        selected: NoteColor,
        theme: &StickyThemeColors,
        cx: &Context<'_, Self>,
    ) -> Popover {
        let label = theme::resolve_color_label(selected, self.store.read(cx).color_presets());
        let trigger = Button::new("color")
            .small()
            .rounded(px(radius::CONTROL))
            .custom(sticky_icon_button(theme, false, cx))
            .compact()
            .w_6()
            .p_0()
            .tooltip(format!("색상 변경 · {label}"))
            .child(
                div()
                    .size(px(layout::SWATCH_COMPACT))
                    .rounded_full()
                    .border_1()
                    .border_color(theme.muted_text)
                    .bg(theme.swatch),
            );
        let view = cx.weak_entity();
        let theme = *theme;
        Popover::new("color-popover")
            .anchor(Anchor::TopRight)
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .rounded(px(radius::CARD))
            .p(px(layout::POPOVER_COMPACT_PADDING))
            .trigger(trigger)
            .on_open_change(cx.listener(|this, open, _, cx| {
                if !open && this.color_editor.mode.take().is_some() {
                    cx.notify();
                }
            }))
            .content(move |_, window, cx| {
                let Some(owner) = view.upgrade() else {
                    return div();
                };
                let this = owner.read(cx);
                let presets = this.store.read(cx).color_presets();
                let editor = &this.color_editor;
                let (id, content) = if let Some(mode) = editor.mode {
                    ("color-form", editor.form(mode, &view, &theme, cx))
                } else {
                    (
                        "color-options",
                        color_options(selected, presets, &view, &theme, cx),
                    )
                };
                // 최소 크기 창에서도 마지막 버튼까지 접근할 수 있게 합니다.
                let viewport = window.viewport_size();
                let inset = px(
                    2.0 * (layout::POPOVER_COMPACT_PADDING + layout::DIVIDER_THICKNESS) + space::XL,
                );
                div().child(
                    div()
                        .id(id)
                        .max_h((viewport.height - TITLE_BAR_HEIGHT - inset).max(px(120.0)))
                        .overflow_y_scroll()
                        .child(content.max_w((viewport.width - inset).max(px(160.0)))),
                )
            })
    }
}

fn color_options(
    selected: NoteColor,
    presets: &[CustomColorPreset],
    view: &WeakEntity<StickyNoteView>,
    theme: &StickyThemeColors,
    cx: &Context<'_, PopoverState>,
) -> Div {
    let swatch = |color: NoteColor, option: StickyThemeColors, label: SharedString| {
        let view = view.clone();
        let popover = cx.entity().downgrade();
        let checked = color == selected;
        let hover_ring = theme.muted_text.opacity(layout::SWATCH_HOVER_RING_OPACITY);
        let focus_ring = cx.theme().ring;
        Toggle::new(color.to_string())
            .pressed(checked)
            .accessibility_label(label.clone())
            .flex_shrink_0()
            .p(px(layout::SWATCH_RING_GAP))
            .rounded_full()
            .border_2()
            .border_color(if checked {
                theme.text
            } else {
                cx.theme().transparent
            })
            .when(!checked, |ring| {
                ring.hover(move |s| s.border_color(hover_ring))
            })
            .focus_visible(move |s| s.border_color(focus_ring))
            .cursor_pointer()
            .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
            .child(
                div()
                    .size(px(layout::SWATCH_POPOVER))
                    .rounded_full()
                    .border_1()
                    .border_color(option.border)
                    .bg(option.swatch)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(option.text)
                    .when(checked, |dot| {
                        dot.child(Icon::new(IconName::Check).xsmall())
                    }),
            )
            .on_change(move |_, _, window, cx| {
                if let Ok(true) = view.update(cx, |this, cx| this.set_color(color, cx)) {
                    let _ = popover.update(cx, |state, cx| state.dismiss(window, cx));
                }
            })
    };
    let current = presets.iter().find(|p| selected == NoteColor::Custom(p.id));
    let row = || div().flex().flex_wrap().gap(px(space::XS)).occlude();
    div()
        .w(px(layout::CONFIRM_POPOVER_MIN_WIDTH))
        .flex()
        .flex_col()
        .gap(px(space::MD))
        .child(row().children(StickyColor::ALL.map(|color| {
            swatch(
                NoteColor::BuiltIn(color),
                theme::sticky_theme(color),
                theme::color_label(color).into(),
            )
        })))
        .when(!presets.is_empty(), |list| {
            list.child(
                row()
                    .border_t_1()
                    .border_color(theme.border)
                    .pt(px(space::MD))
                    .children(presets.iter().map(|preset| {
                        swatch(
                            NoteColor::Custom(preset.id),
                            derive_custom_sticky_theme(preset.background_rgb).theme,
                            preset.name.clone().into(),
                        )
                    })),
            )
        })
        .child(management_buttons(current, view, theme, cx))
}

fn management_buttons(
    current: Option<&CustomColorPreset>,
    view: &WeakEntity<StickyNoteView>,
    theme: &StickyThemeColors,
    cx: &Context<'_, PopoverState>,
) -> Div {
    let add = view.clone();
    div()
        .flex()
        .items_center()
        .gap(px(space::XS))
        .occlude()
        .child(
            Button::new("add-color")
                .xsmall()
                .rounded(px(radius::CONTROL))
                .custom(sticky_icon_button(theme, false, cx))
                .icon(IconName::Plus)
                .label("색상 추가")
                .on_click(move |_, window, cx| {
                    let _ = add.update(cx, |this, cx| this.color_editor.begin(None, window, cx));
                }),
        )
        .when_some(current, |row, preset| {
            let edit = view.clone();
            let delete = view.clone();
            let id = preset.id;
            let preset = preset.clone();
            row.child(div().flex_1())
                .child(
                    Button::new("edit-color")
                        .xsmall()
                        .rounded(px(radius::CONTROL))
                        .custom(sticky_icon_button(theme, false, cx))
                        .label("수정")
                        .on_click(move |_, window, cx| {
                            let _ = edit.update(cx, |this, cx| {
                                this.color_editor.begin(Some(&preset), window, cx);
                            });
                        }),
                )
                .child(
                    Button::new("delete-color")
                        .xsmall()
                        .rounded(px(radius::CONTROL))
                        .custom(sticky_error_action_button(theme, cx))
                        .label("삭제")
                        .on_click(cx.listener(move |state, _, window, cx| {
                            let _ = delete.update(cx, |this, cx| {
                                this.store
                                    .update(cx, |store, cx| store.delete_color_preset(id, cx));
                            });
                            state.dismiss(window, cx);
                        })),
                )
        })
}

impl ColorEditorState {
    fn form(
        &self,
        mode: Mode,
        view: &WeakEntity<StickyNoteView>,
        theme: &StickyThemeColors,
        cx: &Context<'_, PopoverState>,
    ) -> Div {
        let draft = ColorDraft::from_inputs(
            &self.name_input.read(cx).value(),
            &self.hex_input.read(cx).value(),
        );
        let preview = match &draft.preview {
            Some(derived) => color_preview(derived, theme),
            None => div()
                .text_color(theme.danger)
                .child("#RRGGBB 형식으로 입력하세요."),
        };
        let cancel = view.clone();
        let save = view.clone();
        div()
            .w(px(260.0))
            .flex()
            .flex_col()
            .gap(px(space::MD))
            .text_size(px(typography::CAPTION.size))
            .line_height(px(typography::CAPTION.line_height))
            .text_color(theme.text)
            .child(Input::new(&self.name_input).small())
            .child(Input::new(&self.hex_input).small())
            .child(self.seed_chips(cx))
            .child(preview)
            .child(
                div()
                    .flex()
                    .gap(px(space::XS))
                    .justify_end()
                    .occlude()
                    .child(
                        Button::new("cancel-color")
                            .small()
                            .rounded(px(radius::CONTROL))
                            .custom(sticky_icon_button(theme, false, cx))
                            .label("취소")
                            .on_click(cx.listener(move |state, _, window, cx| {
                                let _ = cancel.update(cx, |this, cx| {
                                    this.color_editor.mode = None;
                                    cx.notify();
                                });
                                state.focus_handle(cx).focus(window, cx);
                            })),
                    )
                    .child(
                        Button::new("save-color")
                            .small()
                            .rounded(px(radius::CONTROL))
                            .custom(sticky_icon_button(theme, true, cx))
                            .border_1()
                            .border_color(theme.border)
                            .label("저장")
                            .disabled(draft.save_values.is_none())
                            .on_click(cx.listener(move |state, _, window, cx| {
                                let Some((name, rgb)) = &draft.save_values else {
                                    return;
                                };
                                if let Ok(true) = save.update(cx, |this, cx| {
                                    this.save_color_preset(mode, name, *rgb, cx)
                                }) {
                                    if mode == Mode::New {
                                        state.dismiss(window, cx);
                                    } else {
                                        state.focus_handle(cx).focus(window, cx);
                                    }
                                }
                            })),
                    ),
            )
    }

    fn seed_chips(&self, cx: &Context<'_, PopoverState>) -> Div {
        div()
            .flex()
            .flex_wrap()
            .gap(px(space::XS))
            .occlude()
            .children(QUICK_SEEDS.map(|rgb| {
                let palette = derive_custom_sticky_theme(rgb).theme;
                let hex_input = self.hex_input.clone();
                div()
                    .id(("seed", rgb))
                    .size(px(layout::SWATCH_POPOVER))
                    .flex_shrink_0()
                    .rounded_full()
                    .border_1()
                    .border_color(palette.border)
                    .bg(palette.swatch)
                    .cursor_pointer()
                    .hover(move |s| s.border_color(palette.text))
                    .tooltip(move |window, cx| {
                        Tooltip::new(CustomColorPreset::format_rgb_hex(rgb)).build(window, cx)
                    })
                    .on_click(cx.listener(move |_, _, window, cx| {
                        hex_input.update(cx, |input, cx| {
                            input.set_value(CustomColorPreset::format_rgb_hex(rgb), window, cx);
                        });
                        // set_value는 Change 이벤트를 보내지 않습니다.
                        cx.notify();
                    }))
            }))
    }
}

impl StickyNoteView {
    fn save_color_preset(
        &mut self,
        mode: Mode,
        name: &str,
        rgb: u32,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        match mode {
            Mode::New => {
                let Some(preset) = self
                    .store
                    .update(cx, |store, cx| store.create_color_preset(name, rgb, cx))
                else {
                    return false;
                };
                // 메모에 적용하지 못해도 이미 저장된 프리셋을 다시 생성하지 않습니다.
                self.color_editor.mode = None;
                self.set_color(NoteColor::Custom(preset.id), cx)
            }
            Mode::Edit(id) => {
                let saved = self
                    .store
                    .update(cx, |store, cx| store.update_color_preset(id, name, rgb, cx));
                if saved {
                    self.color_editor.mode = None;
                    cx.notify();
                }
                saved
            }
        }
    }
}

fn color_preview(derived: &DerivedStickyTheme, theme: &StickyThemeColors) -> Div {
    let paper = &derived.theme;
    div()
        .flex()
        .flex_col()
        .gap(px(space::XS))
        .child(
            div()
                .rounded(px(radius::SURFACE))
                .overflow_hidden()
                .border_1()
                .border_color(paper.border)
                .bg(paper.background)
                .child(
                    div()
                        .bg(paper.header)
                        .text_color(paper.text)
                        .font_weight(typography::CAPTION_STRONG.weight)
                        .px(px(space::MD))
                        .py(px(space::XS))
                        .child("미리보기 제목"),
                )
                .child(
                    div()
                        .text_color(paper.muted_text)
                        .p(px(space::MD))
                        .child("본문 가독성 확인"),
                ),
        )
        .child(
            div().flex().child(
                div()
                    .rounded(px(radius::CONTROL))
                    .bg(theme.header)
                    .text_color(theme.text)
                    .px(px(layout::BADGE_X))
                    .py(px(layout::BADGE_Y))
                    .child(format!("WCAG AA 통과 ({:.1}:1)", derived.min_contrast)),
            ),
        )
        .when(derived.adjusted, |preview| {
            preview.child(
                div()
                    .text_color(theme.muted_text)
                    .child("가독성을 위해 명도를 자동 보정했습니다"),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::{ColorDraft, CustomColorPreset, QUICK_SEEDS};

    #[test]
    fn invalid_names_disable_save_but_keep_the_preview() {
        let hex = CustomColorPreset::format_rgb_hex(QUICK_SEEDS[0]);
        assert_eq!(hex, "#EFE5D1");
        for name in ["", "  ", "새\n색상", &"가".repeat(33)] {
            let draft = ColorDraft::from_inputs(name, &hex);
            assert!(draft.preview.is_some());
            assert!(draft.save_values.is_none());
        }
    }

    #[test]
    fn incomplete_or_invalid_hex_disables_preview_and_save() {
        for hex in ["", "#EFE5D", "#EFE5D1FF", "#GGGGGG"] {
            let draft = ColorDraft::from_inputs("모래", hex);
            assert!(draft.preview.is_none());
            assert!(draft.save_values.is_none());
        }
    }

    #[test]
    fn quick_seeds_preview_aa_and_save_the_original_rgb() {
        let name = "가".repeat(32);
        for rgb in QUICK_SEEDS {
            let draft = ColorDraft::from_inputs(
                &format!(" {name} "),
                &CustomColorPreset::format_rgb_hex(rgb),
            );
            assert!(
                draft
                    .preview
                    .is_some_and(|preview| preview.min_contrast >= 4.5)
            );
            assert_eq!(draft.save_values, Some((name.clone(), rgb)));
        }
    }
}
