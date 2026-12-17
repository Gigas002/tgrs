//! Shared GPUI view primitives and formatting helpers.

use gpui::{App, SharedString, Window, div, prelude::*, px, svg};
use tgrs_core::model::{PrivacyRules, PrivacySetting};
use tgrs_gpui_ui::tokens::NightPalette;

pub(crate) fn icon_btn(
    id: &'static str,
    icon_path: &'static str,
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .size(px(34.))
        .rounded_full()
        .when(active, |d| d.bg(NightPalette::surface_elevated()))
        .hover(|s| s.bg(NightPalette::surface_elevated()))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .on_click(on_click)
        .child(svg().path(icon_path).size(px(20.)).text_color(if active {
            NightPalette::accent_text()
        } else {
            NightPalette::text_secondary()
        }))
}

pub(crate) fn folder_tab_el(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .px(px(8.))
        .pt(px(5.))
        .pb(px(5.))
        .rounded_t(px(6.))
        .hover(|s| s.bg(NightPalette::surface_hover()))
        .cursor_pointer()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(5.))
        .on_click(on_click)
        .child(
            div()
                .text_xs()
                .font_weight(if active {
                    gpui::FontWeight::SEMIBOLD
                } else {
                    gpui::FontWeight::MEDIUM
                })
                .text_color(if active {
                    NightPalette::accent_text()
                } else {
                    NightPalette::text_secondary()
                })
                .child(label),
        )
        .child(div().w_full().h(px(2.)).rounded(px(1.)).bg(if active {
            NightPalette::accent()
        } else {
            gpui::rgba(0x00000000)
        }))
}

pub(crate) fn ctx_item(
    id: &'static str,
    label: &'static str,
    danger: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px(px(14.))
        .py(px(7.))
        .hover(|s| s.bg(NightPalette::surface_hover()))
        .cursor_pointer()
        .text_sm()
        .text_color(if danger {
            NightPalette::danger()
        } else {
            NightPalette::text_primary()
        })
        .on_click(on_click)
        .child(label)
}

pub(crate) fn drawer_row(
    primary: impl Into<SharedString>,
    secondary: impl Into<SharedString>,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let p: SharedString = primary.into();
    let s: SharedString = secondary.into();
    div()
        .id(p.clone())
        .px(px(12.))
        .py(px(9.))
        .rounded(px(8.))
        .hover(|st| st.bg(NightPalette::surface_hover()))
        .cursor_pointer()
        .flex()
        .flex_col()
        .gap(px(2.))
        .on_click(on_click)
        .child(
            div()
                .text_sm()
                .text_color(NightPalette::text_primary())
                .child(p),
        )
        .child(
            div()
                .text_xs()
                .text_color(NightPalette::text_secondary())
                .child(s),
        )
}

pub(crate) fn local_day_label(unix_secs: i32) -> String {
    tgrs_core::model::local_time(unix_secs)
        .strftime("%b %d")
        .to_string()
}

pub(crate) fn fit_media_box(w: i32, h: i32, is_sticker: bool) -> (f32, f32) {
    let (max_w, max_h) = if is_sticker {
        (180.0_f32, 180.0_f32)
    } else {
        (340.0_f32, 280.0_f32)
    };
    if w <= 0 || h <= 0 {
        return if is_sticker {
            (160.0, 160.0)
        } else {
            (260.0, 190.0)
        };
    }
    let wf = w as f32;
    let hf = h as f32;
    let scale = (max_w / wf).min(max_h / hf).min(1.0);
    ((wf * scale).max(64.0), (hf * scale).max(64.0))
}

pub(crate) fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

pub(crate) fn cycle_privacy_rules(
    _setting: PrivacySetting,
    mut rules: PrivacyRules,
) -> PrivacyRules {
    use tgrs_core::model::Audience;
    rules.audience = match rules.audience {
        Audience::Everybody => Audience::Contacts,
        Audience::Contacts => Audience::Nobody,
        Audience::Nobody => Audience::Everybody,
    };
    rules
}

#[cfg(test)]
mod tests;
