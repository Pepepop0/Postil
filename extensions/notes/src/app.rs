//! The extension state machine: events in, one card out.

use postil_sdk::{Card, Event, Field, Notice, SizeClass};

use crate::clock::Local;
use crate::files::Files;
use crate::ids;
use crate::listing::Filter;
use crate::organize::Undo;
use crate::settings::Settings;
use crate::split::is_detail_action;
use crate::store::Store;
use crate::{view_archive, view_detail, view_list, view_panel, view_split};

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
    /// Palette id of the color filter.
    pub color: Option<String>,
    /// The search input asks for focus in the next list card only.
    pub focus_search: bool,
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
    /// Toast for the card being built; taken by `update`.
    pub(crate) notice: Option<Notice>,
    /// What the toast's undo button reverts. Memory only.
    pub(crate) undo: Option<Undo>,
    pub(crate) error: Option<String>,
    /// The card fills the canvas: the list and the open note show side by side.
    pub(crate) expanded: bool,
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
            notice: None,
            undo: None,
            error: None,
            expanded: false,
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
            if let Err(error) = self.reopen_last() {
                self.error = Some(error);
            }
        }
        if let Err(error) = self.handle(event) {
            self.error = Some(error);
        }
        self.drop_unused_color();
        let mut card = self.card();
        card.notice = self.notice.take();
        card.side_panel = self.expanded.then(|| view_panel::panel(self));
        self.clear_fresh();
        self.ui.focus_search = !matches!(self.view, View::List) && !self.is_split();
        Ok(card)
    }

    /// The color filter goes away with the last note of that color.
    fn drop_unused_color(&mut self) {
        let Some(color) = &self.ui.color else {
            return;
        };
        let used = self
            .store
            .notes
            .values()
            .any(|rec| rec.meta.color.as_deref() == Some(color.as_str()));
        if !used {
            self.ui.color = None;
        }
    }

    fn configure(&mut self, fields: &[Field]) {
        self.settings = Settings::from_config(fields);
        self.reset_session();
    }

    pub(crate) fn reset_session(&mut self) {
        self.view = View::List;
        self.ui = Ui {
            focus_search: true,
            ..Ui::default()
        };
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
            View::Detail(open) if self.expanded => view_split::card(self, open),
            View::Detail(open) => view_detail::card(self, open),
            View::Archive(selected) => view_archive::card(self, selected.as_deref()),
        }
    }

    fn handle(&mut self, event: Event) -> Result<(), String> {
        match event {
            Event::Init(_)
            | Event::Submitted(_)
            | Event::ItemToggled(_)
            | Event::SettingsAction(_)
            | Event::NodeToggled(_) => Ok(()),
            Event::SettingsChanged(fields) => self.on_settings_changed(&fields),
            Event::Resized(size) => {
                self.expanded = matches!(size, SizeClass::Expanded);
                Ok(())
            }
            Event::NodeClicked(id) => self.on_node_clicked(&id),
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
        self.store
            .clean_archive(self.settings.archive_cleanup_days, self.local())
    }

    fn on_action(&mut self, id: &str) -> Result<(), String> {
        match id {
            ids::UNDO => return self.undo(),
            ids::REFRESH => return self.refresh(),
            _ => {}
        }
        match self.view {
            View::List => self.list_action(id),
            View::Detail(_) if self.expanded && !is_detail_action(id) => self.list_action(id),
            View::Detail(_) => self.detail_action(id),
            View::Archive(_) => self.archive_action(id),
        }
    }

    fn on_input_changed(&mut self, name: &str, value: String) -> Result<(), String> {
        match self.view {
            View::List => self.list_input_changed(name, value),
            View::Detail(_) if self.expanded && name != ids::INPUT_TITLE => {
                self.list_input_changed(name, value)
            }
            View::Detail(_) => self.detail_input_changed(name, &value),
            View::Archive(_) => Ok(()),
        }
    }

    fn on_input_submitted(&mut self, name: &str, value: String) -> Result<(), String> {
        match self.view {
            View::List => self.list_input_submitted(name, &value),
            View::Detail(_) if self.expanded && name != ids::INPUT_TITLE => {
                self.list_input_submitted(name, &value)
            }
            View::Detail(_) => self.detail_input_submitted(name, &value),
            View::Archive(_) => Ok(()),
        }
    }

    fn on_item_clicked(&mut self, file: &str) -> Result<(), String> {
        match self.view {
            View::List => self.open(file),
            View::Detail(_) if self.expanded => self.open(file),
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
            View::Detail(_) if self.expanded => self.list_menu(file, value),
            View::Archive(_) => self.archive_menu(file, value),
            View::Detail(_) => Ok(()),
        }
    }
}
