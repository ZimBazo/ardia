use ardia_state::model::EffectiveLayout;
use ardia_theme::FieldSurface;
use gpui::Context;

use super::BrowserWindowView;
use crate::msg::RenameTarget;
use crate::primitives::text_input::InputStyle;

impl BrowserWindowView {
    pub(super) fn sync_input_styles(&mut self, cx: &mut Context<Self>) {
        if let Some(chat) = &self.reading_chat {
            chat.sync_style(&self.look, cx);
        }
        if self.panel.is_open() {
            let style = crate::omnibox::view::field_style(&self.look, self.panel.variant);
            self.panel
                .input
                .update(cx, |input, cx| input.set_style(style, cx));
        }
        let find_style = self.find_style();
        self.find_input
            .update(cx, |input, cx| input.set_style(find_style, cx));
        self.replace_input
            .update(cx, |input, cx| input.set_style(find_style, cx));
        if let Some(target) = &self.ui.rename {
            let style = self.rename_style(target);
            self.rename_input
                .update(cx, |input, cx| input.set_style(style, cx));
        }
    }

    pub(super) fn find_style(&self) -> InputStyle {
        InputStyle::command(
            &self.look,
            FieldSurface::PopoverField,
            crate::content::find_bar::find_font(),
        )
    }

    pub(super) fn rename_style(&self, target: &RenameTarget) -> InputStyle {
        let on_window_surface = matches!(target, RenameTarget::Tab(tab)
            if self.state.effective_layout(self.window_id.as_str()) == EffectiveLayout::TopStrip
                && self.state.active_tab(self.window_id.as_str()).is_some_and(|active| &active.id == tab));
        let look = if on_window_surface {
            &self.look
        } else {
            self.look.ink()
        };
        let size = look.points(crate::primitives::tokens::type_size::body());
        let mut style = InputStyle::command(look, FieldSurface::Field, size);
        style.text = look.p.text;
        style
    }
}
