//! The settings page the host draws for the extension.

use postil_sdk::{Choice, Section, Setting, SettingKind, SettingsSpec, Status, StatusState};

use crate::app::App;
use crate::meta::PALETTE;
use crate::settings::COLOR_NAME_PREFIX;

const CLEANUP_OPTIONS: [(&str, &str); 5] = [
    ("0", "Nunca"),
    ("7", "7 dias"),
    ("30", "30 dias"),
    ("90", "90 dias"),
    ("365", "1 ano"),
];
const COLOR_STYLE_OPTIONS: [(&str, &str); 3] = [
    ("bar", "Faixa"),
    ("both", "Faixa e fundo"),
    ("fill", "Fundo"),
];

impl App {
    pub fn settings_spec(&self) -> SettingsSpec {
        SettingsSpec {
            status: Some(self.status()),
            sections: vec![notes_section(), colors_section()],
        }
    }

    fn status(&self) -> Status {
        let (state, message) = if self.settings.notes_dir.trim().is_empty() {
            (StatusState::NeedsConfig, "Defina a pasta das notas.")
        } else if self.store.files.list("").is_err() {
            (StatusState::NeedsConfig, "A pasta das notas não existe.")
        } else {
            (StatusState::Ready, "Pasta das notas pronta.")
        };
        Status {
            state,
            message: message.to_owned(),
        }
    }
}

fn choices(options: &[(&str, &str)]) -> Vec<Choice> {
    let choices = options.iter().map(|&(value, label)| Choice {
        value: value.to_owned(),
        label: label.to_owned(),
    });
    choices.collect()
}

fn setting(
    key: &str,
    label: &str,
    description: &str,
    kind: SettingKind,
    default: Option<&str>,
) -> Setting {
    Setting {
        key: key.to_owned(),
        label: label.to_owned(),
        description: description.to_owned(),
        kind,
        default_value: default.map(str::to_owned),
    }
}

fn notes_section() -> Section {
    Section {
        label: "Notas".to_owned(),
        settings: vec![
            setting(
                "notes_dir",
                "Pasta das notas",
                "Onde ficam os arquivos markdown.",
                SettingKind::Text("~/notas".to_owned()),
                None,
            ),
            setting(
                "delete_empty",
                "Apagar notas vazias",
                "Apagar uma nota em branco a remove em vez de arquivar.",
                SettingKind::Toggle,
                Some("true"),
            ),
            setting(
                "open_formatted",
                "Abrir formatada",
                "Notas com texto abrem em leitura, não em edição.",
                SettingKind::Toggle,
                Some("false"),
            ),
            setting(
                "archive_cleanup_days",
                "Limpar o arquivo",
                "Remove do arquivo as notas mais antigas que o prazo.",
                SettingKind::Segmented(choices(&CLEANUP_OPTIONS)),
                Some("0"),
            ),
        ],
    }
}

fn colors_section() -> Section {
    let style = setting(
        "color_style",
        "Estilo da cor",
        "Como a cor da nota aparece na lista.",
        SettingKind::Segmented(choices(&COLOR_STYLE_OPTIONS)),
        Some("bar"),
    );
    let names = PALETTE.iter().map(|&id| {
        setting(
            &format!("{COLOR_NAME_PREFIX}{id}"),
            id,
            "Nome exibido para esta cor.",
            SettingKind::Text(id.to_owned()),
            None,
        )
    });
    Section {
        label: "Cores".to_owned(),
        settings: std::iter::once(style).chain(names).collect(),
    }
}
