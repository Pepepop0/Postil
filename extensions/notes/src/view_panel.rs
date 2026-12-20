//! The folder tree shown in the side panel of an expanded card.

use postil_sdk::{Node, SidePanel};

use crate::app::App;
use crate::ids;
use crate::listing::Filter;

pub fn panel(app: &App) -> SidePanel {
    let counts = app.store.counts();
    let filter = &app.ui.filter;
    let mut nodes = vec![
        node(
            ids::CHIP_ALL,
            "Todas as notas",
            counts.all,
            *filter == Filter::All,
        ),
        node(
            ids::CHIP_NONE,
            "Sem pasta",
            counts.no_folder,
            *filter == Filter::NoFolder,
        ),
    ];
    for (folder, count) in app.store.folders.iter().zip(&counts.folders) {
        let selected = *filter == Filter::Folder(folder.id.clone());
        let id = format!("{}{}", ids::CHIP_FOLDER_PREFIX, folder.id);
        nodes.push(Node {
            dot: shared_color(app, &folder.id),
            drop_target: true,
            ..node(&id, &folder.name, *count, selected)
        });
    }
    SidePanel {
        title: "Pastas".to_owned(),
        nodes,
    }
}

fn node(id: &str, label: &str, count: usize, selected: bool) -> Node {
    Node {
        id: id.to_owned(),
        label: label.to_owned(),
        depth: 0,
        count: Some(u32::try_from(count).unwrap_or(u32::MAX)),
        dot: None,
        selected,
        expanded: false,
        drop_target: false,
    }
}

/// The color every note of the folder has, when they all share one.
fn shared_color(app: &App, folder: &str) -> Option<String> {
    let mut colors = (app.store.notes.values())
        .filter(|rec| rec.meta.folder.as_deref() == Some(folder))
        .map(|rec| rec.meta.color.as_deref());
    let first = colors.next()??;
    colors
        .all(|color| color == Some(first))
        .then(|| first.to_owned())
}
