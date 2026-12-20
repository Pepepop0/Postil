use postil_app::theme;

/// Name, `#RRGGBB`, alpha in percent and the constant, copied from the mockup README (Tokens).
/// Where the README gives a range, the table holds the value chosen inside it.
const TABLE: &[(&str, &str, f64, u32)] = &[
    ("bg.app", "#0A0A0C", 100.0, theme::BG_APP),
    ("bg.card", "#121215", 100.0, theme::BG_CARD),
    ("bg.nav", "#0E0E11", 100.0, theme::BG_NAV),
    ("bg.input", "#FFFFFF", 3.0, theme::BG_INPUT),
    ("bg.field", "#000000", 28.0, theme::BG_FIELD),
    ("bg.popover", "#1B1B20", 100.0, theme::BG_POPOVER),
    ("backdrop", "#040406", 62.0, theme::BACKDROP),
    ("state.hover", "#FFFFFF", 4.0, theme::STATE_HOVER),
    ("state.selected", "#FFFFFF", 7.0, theme::STATE_SELECTED),
    ("state.active", "#FFFFFF", 10.0, theme::STATE_ACTIVE),
    ("border", "#FFFFFF", 8.0, theme::BORDER),
    ("border.strong", "#FFFFFF", 14.0, theme::BORDER_STRONG),
    ("divider", "#FFFFFF", 5.0, theme::DIVIDER),
    ("text.1", "#EDEDF0", 100.0, theme::TEXT_1),
    ("text.2", "#A9A9B2", 100.0, theme::TEXT_2),
    ("text.3", "#7C7C87", 100.0, theme::TEXT_3),
    ("text.4", "#55555F", 100.0, theme::TEXT_4),
    ("accent", "#F59A52", 100.0, theme::ACCENT),
    ("accent.on", "#1B1008", 100.0, theme::ACCENT_ON),
    ("accent.soft (10-16%)", "#F59A52", 12.0, theme::ACCENT_SOFT),
    (
        "accent.soft border (30-45%)",
        "#F59A52",
        40.0,
        theme::ACCENT_SOFT_BORDER,
    ),
    ("ok", "#5BC98C", 100.0, theme::OK),
    ("warn", "#E9C046", 100.0, theme::WARN),
    ("err", "#F0616D", 100.0, theme::ERR),
    ("info", "#5B9DF5", 100.0, theme::INFO),
];

/// The note colors (vermelho ... cinza) of the README.
const NOTE_COLORS: &[(&str, &str)] = &[
    ("vermelho", "#F0616D"),
    ("laranja", "#F08A4B"),
    ("amarelo", "#E9C046"),
    ("verde", "#5BC98C"),
    ("azul", "#5B9DF5"),
    ("roxo", "#A48BF7"),
    ("rosa", "#EE7FB8"),
    ("cinza", "#8C8C98"),
];

fn rgb(hex: &str) -> u32 {
    u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap()
}

#[test]
fn colors_match_mockup_tokens() {
    for (name, hex, percent, value) in TABLE {
        let alpha = (percent * 255.0 / 100.0).round() as u32;
        assert_eq!(*value, rgb(hex) << 8 | alpha, "{name}");
    }
    for (id, hex) in NOTE_COLORS {
        let color = theme::palette_color(id).unwrap_or_else(|| panic!("{id} is in the palette"));
        let expected = gpui::rgba(rgb(hex) << 8 | 0xff);
        assert_eq!(color, expected, "{id}");
    }
    assert!(theme::palette_color("magenta").is_none());
}

#[test]
fn the_color_functions_return_the_tokens() {
    assert_eq!(theme::bg_card(), gpui::rgba(theme::BG_CARD));
    assert_eq!(theme::border_strong(), gpui::rgba(theme::BORDER_STRONG));
    assert_eq!(
        theme::accent_soft_border(),
        gpui::rgba(theme::ACCENT_SOFT_BORDER)
    );
}
