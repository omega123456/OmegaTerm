use gpui::Context;
use omegaterm_engine::contract::layout::Layout;
use omegaterm_engine::contract::stored_layouts::{LayoutsRequest, NamedLayout, StoredLayoutId};
use omegaterm_engine::workspace::stored::free_layout_id;

use crate::stored_layouts::moment_texts::suggested_name;

use super::events::ApplicationEvent;
use super::state::Application;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LayoutSource {
    OpenTabs,
    Snapshot(StoredLayoutId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayoutToName {
    pub source: LayoutSource,
    pub suggested_name: String,
}

impl Application {
    pub const fn layout_to_name(&self) -> Option<&LayoutToName> {
        self.layout_to_name.as_ref()
    }

    pub fn ask_for_layout_name(&mut self, source: LayoutSource, cx: &mut Context<Self>) {
        let taken = match &source {
            LayoutSource::OpenTabs => Some(self.system.local_time()),
            LayoutSource::Snapshot(id) => self
                .stored_layouts
                .snapshot(id)
                .map(|snapshot| snapshot.taken),
        };
        let Some(taken) = taken else {
            return;
        };
        self.layout_to_name = Some(LayoutToName {
            source,
            suggested_name: suggested_name(taken),
        });
        cx.emit(ApplicationEvent::LayoutNameWanted);
        cx.notify();
    }

    pub fn stop_naming_layout(&mut self, cx: &mut Context<Self>) {
        self.layout_to_name = None;
        self.give_keyboard_back(cx);
        cx.notify();
    }

    pub fn save_layout_as(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(LayoutToName {
            source,
            suggested_name,
        }) = self.layout_to_name.clone()
        else {
            return;
        };
        self.stop_naming_layout(cx);
        let Some(layout) = self.layout_from(&source) else {
            return;
        };
        let name = match name.trim() {
            "" => suggested_name,
            typed => typed.to_owned(),
        };
        let id = self.id_for_layout_called(&name);
        if source == LayoutSource::OpenTabs {
            self.change_workspace(self.workspace.with_loaded_from(Some(&id)), cx);
        }
        self.show_note(format!("{name} saved"), cx);
        self.change_layouts(LayoutsRequest::Save(NamedLayout { id, name, layout }));
    }

    fn layout_from(&self, source: &LayoutSource) -> Option<Layout> {
        match source {
            LayoutSource::OpenTabs => Some(self.workspace.layout().clone()),
            LayoutSource::Snapshot(id) => self
                .stored_layouts
                .snapshot(id)
                .map(|snapshot| snapshot.layout.clone()),
        }
    }

    fn id_for_layout_called(&self, name: &str) -> StoredLayoutId {
        let layouts = self.stored_layouts.layouts();
        self.stored_layouts.layout_called(name).map_or_else(
            || free_layout_id(name, layouts.iter().map(|layout| &layout.id)),
            |layout| layout.id.clone(),
        )
    }
}
