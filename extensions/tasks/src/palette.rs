//! The fixed color ids and the priority names and colors.

pub const COLORS: [&str; 8] = [
    "vermelho", "laranja", "amarelo", "verde", "azul", "roxo", "rosa", "cinza",
];

pub fn is_color(id: &str) -> bool {
    COLORS.contains(&id)
}

pub fn priority_name(priority: u8) -> &'static str {
    match priority {
        1 => "Urgente",
        2 => "Alta",
        3 => "Média",
        _ => "Sem prioridade",
    }
}

/// The checkbox color of a priority; P4 has none.
pub fn priority_color(priority: u8) -> Option<&'static str> {
    match priority {
        1 => Some("vermelho"),
        2 => Some("laranja"),
        3 => Some("azul"),
        _ => None,
    }
}
