//! The extension state machine: events in, one card out.

use postil_sdk::{Card, Event, Field, config_value};

use crate::clock::Local;
use crate::files::Files;
use crate::listing::Filter;
use crate::store::Store;
use crate::{view_archive, view_detail, view_list};

#[derive(Debug, Default)]
pub struct Settings {
    pub offset: i32,
    pub open_formatted: bool,
}

/// The inline form shown under the folder chips.
#[derive(Debug, Default)]
pub enum Form {
    #[default]
    Closed,
    NewFolder(String),
    RenameFolder {
        id: String,
        draft: String,
    },
    RenameNote {
        file: String,
        draft: String,
    },
}

#[derive(Debug, Default)]
pub struct Ui {
    pub query: String,
    pub filter: Filter,
    pub selected: Option<String>,
    pub form: Form,
}

#[derive(Debug)]
pub struct Open {
    pub file: String,
    pub text: String,
    pub editing: bool,
    /// What the user typed in the title input; kept so the host never overwrites it mid-typing.
    pub title_draft: String,
    /// The last write of `text` failed.
    pub dirty: bool,
    /// Just created: the title input asks for focus once.
    pub fresh: bool,
}

#[derive(Debug)]
pub enum View {
    List,
    Detail(Open),
    Archive(Option<String>),
}

pub struct App {
    pub(crate) store: Store,
    pub(crate) view: View,
    pub(crate) ui: Ui,
    pub(crate) settings: Settings,
    pub(crate) notices: Vec<String>,
    pub(crate) error: Option<String>,
    loaded: bool,
}

impl App {
    pub fn new(files: Box<dyn Files>, clock: Box<dyn Fn() -> u64>) -> Self {
        Self {
            store: Store::new(files, clock),
            view: View::List,
            ui: Ui::default(),
            settings: Settings::default(),
            notices: Vec::new(),
            error: None,
            loaded: false,
        }
    }

    pub fn update(&mut self, event: Event) -> Result<Card, String> {
        if let Event::Init(fields) = &event {
            self.configure(fields);
        }
        if !matches!(event, Event::Refresh) {
            self.error = None;
        }
        if !self.loaded {
            self.notices = self.store.load()?;
            self.loaded = true;
        }
        if let Err(error) = self.handle(event) {
            self.error = Some(error);
        }
        let card = self.card();
        self.clear_fresh();
        Ok(card)
    }

    fn configure(&mut self, fields: &[Field]) {
        self.settings = Settings {
            offset: config_value(fields, "host.utc_offset_secs")
                .and_then(|value| value.parse().ok())
                .unwrap_or(0),
            open_formatted: config_value(fields, "open_formatted") == Some("true"),
        };
        self.view = View::List;
        self.ui = Ui::default();
        self.loaded = false;
    }

    pub(crate) fn local(&self) -> Local {
        Local {
            now: self.store.now(),
            offset: self.settings.offset,
        }
    }

    fn card(&self) -> Card {
        match &self.view {
            View::List => view_list::card(self),
            View::Detail(open) => view_detail::card(self, open),
            View::Archive(selected) => view_archive::card(self, selected.as_deref()),
        }
    }

    fn handle(&mut self, event: Event) -> Result<(), String> {
        match event {
            Event::Init(_) | Event::Submitted(_) | Event::ItemToggled(_) => Ok(()),
            Event::Refresh => self.refresh(),
            Event::Action(id) => self.on_action(&id),
            Event::TextChanged(text) => self.on_text(&text),
            Event::InputChanged(field) => self.on_input_changed(&field.name, field.value),
            Event::InputSubmitted(field) => self.on_input_submitted(&field.name, field.value),
            Event::ItemClicked(id) => self.on_item_clicked(&id),
            Event::ItemMenu(field) => self.on_item_menu(&field.name, &field.value),
            Event::Dropped(drop) => self.on_dropped(&drop),
            Event::AssetPasted(asset) => self.store.save_asset(&asset.path, &asset.data),
        }
    }

    fn refresh(&mut self) -> Result<(), String> {
        let open = match &self.view {
            View::Detail(open) => Some(open.file.as_str()),
            _ => None,
        };
        let warnings = self.store.refresh(open)?;
        if !warnings.is_empty() {
            self.error = Some(warnings.join("; "));
        }
        Ok(())
    }

    fn on_action(&mut self, id: &str) -> Result<(), String> {
        match self.view {
            View::List => self.list_action(id),
            View::Detail(_) => self.detail_action(id),
            View::Archive(_) => self.archive_action(id),
        }
    }

    fn on_input_changed(&mut self, name: &str, value: String) -> Result<(), String> {
        match self.view {
            View::List => self.list_input_changed(name, value),
            View::Detail(_) => self.detail_input_changed(name, &value),
            View::Archive(_) => Ok(()),
        }
    }

    fn on_input_submitted(&mut self, name: &str, value: String) -> Result<(), String> {
        match self.view {
            View::List => self.list_input_submitted(name, &value),
            View::Detail(_) => self.detail_input_submitted(name, &value),
            View::Archive(_) => Ok(()),
        }
    }

    fn on_item_clicked(&mut self, file: &str) -> Result<(), String> {
        match self.view {
            View::List => self.open(file),
            View::Archive(_) => {
                self.view = View::Archive(Some(file.to_owned()));
                Ok(())
            }
            View::Detail(_) => Ok(()),
        }
    }

    fn on_item_menu(&mut self, file: &str, value: &str) -> Result<(), String> {
        match self.view {
            View::List => self.list_menu(file, value),
            View::Archive(_) => self.archive_menu(file, value),
            View::Detail(_) => Ok(()),
        }
    }
}
