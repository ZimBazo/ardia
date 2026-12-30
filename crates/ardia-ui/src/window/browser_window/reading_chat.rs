mod routes;
mod view;

use ardia_state::windows::WindowKind;
use gpui::{App, AppContext, Context, Entity, ScrollHandle, Subscription, Window};

use super::{BrowserWindowView, ChromeLayout, Look};
use crate::host::ExtensionCommand;
use crate::popovers::side_panel::{self, Shown};
use crate::primitives::text_input::{InputEvent, TextInput, text_field_style};
use crate::window::keyboard_claim::focus_field;
use routes::{QUESTION, Selection, Turn};

const DEFAULT_SOURCES: Selection = [true, true, false];

fn before_source_trigger(text: &str) -> Option<&str> {
    text.strip_suffix('@')
        .filter(|prefix| prefix.is_empty() || prefix.ends_with(char::is_whitespace))
}

#[derive(Clone, Copy)]
pub(super) struct Space {
    pub room: f32,
    gap: f32,
}

impl Space {
    fn fit(available: f32, saved: f32, gap: f32) -> Self {
        let limit = available - 480.0 - gap;
        if limit < side_panel::MIN_WIDTH {
            return Self {
                room: available.max(0.0),
                gap: 0.0,
            };
        }
        Self {
            room: side_panel::panel_width(saved.into()).min(limit) + gap,
            gap,
        }
    }
}

pub(super) struct Chat {
    pub(super) open: bool,
    width: f32,
    input: Entity<TextInput>,
    _events: Subscription,
    scroll: ScrollHandle,
    turns: Vec<Turn>,
    selected: Selection,
    picker: Option<usize>,
    quote: Option<(usize, usize)>,
}

impl Chat {
    fn new(window: &mut Window, cx: &mut Context<BrowserWindowView>) -> Self {
        let input = cx.new(|cx| {
            let mut field = TextInput::new("Вопрос о маршрутах", cx)
                .multiline_submit_on_enter()
                .max_len(2048);
            field.set_label("Вопрос о маршрутах");
            field
        });
        let events = cx.subscribe_in(&input, window, BrowserWindowView::on_chat_input);
        Self {
            open: true,
            width: side_panel::DEFAULT_WIDTH,
            input,
            _events: events,
            scroll: ScrollHandle::new(),
            turns: Turn::compare(QUESTION, DEFAULT_SOURCES)
                .into_iter()
                .collect(),
            selected: DEFAULT_SOURCES,
            picker: None,
            quote: None,
        }
    }

    pub(super) fn sync_style(&self, look: &Look, cx: &mut App) {
        self.input
            .update(cx, |field, cx| field.set_style(text_field_style(look), cx));
    }

    pub(super) fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.open && self.input.read(cx).is_focused(window)
    }

    fn submit(&mut self, cx: &mut App) {
        let Some(turn) = Turn::compare(self.input.read(cx).text(), self.selected) else {
            return;
        };
        self.turns.push(turn);
        self.quote = None;
        self.picker = None;
        self.input.update(cx, |field, cx| field.clear(cx));
        self.scroll.scroll_to_bottom();
    }

    fn toggle_source(&mut self, index: usize, cx: &mut App) {
        self.selected[index] = !self.selected[index];
        self.picker = None;
        self.input.update(cx, |field, cx| {
            if let Some(text) = before_source_trigger(field.text()) {
                field.set_text(text.to_owned(), false, cx);
            }
        });
    }
}

impl BrowserWindowView {
    fn move_source(&mut self, step: usize, cx: &mut Context<Self>) {
        if let Some(index) = self
            .reading_chat
            .as_mut()
            .and_then(|chat| chat.picker.as_mut())
        {
            *index = (*index + step) % routes::ROUTES.len();
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn chat_allowed(&self) -> bool {
        let id = self.window_id.as_str();
        self.state.window(id).is_some_and(|window| {
            window.kind == WindowKind::Main && !window.profile_id.is_incognito()
        }) && self
            .state
            .active_tab(id)
            .is_none_or(|tab| !tab.is_incognito())
    }

    pub(crate) fn toggle_reading_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.chat_allowed() || self.full_screen_page().is_some() {
            return;
        }
        if let Some(chat) = self.reading_chat.as_mut().filter(|chat| chat.open) {
            chat.open = false;
            chat.picker = None;
            self.refocus_page(window, cx);
        } else {
            if self.host.side_panel_wanted(&self.window_id)
                || self.host.side_panel(&self.window_id).is_some()
            {
                self.host
                    .extension_command(ExtensionCommand::CloseSidePanel(self.window_id.clone()));
            }
            let chat = self
                .reading_chat
                .get_or_insert_with(|| Chat::new(window, cx));
            chat.open = true;
            chat.sync_style(&self.look, cx);
            focus_field(&chat.input, &self.host, window, cx);
        }
        cx.notify();
    }

    pub(super) fn chat_space(
        &mut self,
        layout: &ChromeLayout,
        hidden: bool,
        extension: &Shown,
    ) -> Option<Space> {
        self.reading_chat.as_ref()?;
        if !self.chat_allowed() {
            self.reading_chat = None;
            return None;
        }
        let chat = self.reading_chat.as_mut()?;
        if extension.current {
            chat.open = false;
            chat.picker = None;
        }
        (chat.open && !hidden)
            .then(|| Space::fit(layout.card.w, chat.width, layout.frame.split_gap))
    }

    fn on_chat_input(
        &mut self,
        input: &Entity<TextInput>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(chat) = self
            .reading_chat
            .as_mut()
            .filter(|chat| chat.open && &chat.input == input)
        else {
            return;
        };
        match event {
            InputEvent::Cancel if chat.picker.take().is_none() => {
                self.toggle_reading_chat(window, cx);
                return;
            }
            InputEvent::Changed { .. } => {
                let text = input.read(cx).text();
                chat.picker = before_source_trigger(text).map(|_| 0);
            }
            InputEvent::Submit(_) => match chat.picker {
                Some(i) => chat.toggle_source(i, cx),
                None => chat.submit(cx),
            },
            _ => {}
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::support::{Browser, activate};
    use gpui::TestAppContext;

    #[gpui::test]
    fn reading_chat_replaces_the_whole_page_in_a_narrow_window(cx: &mut TestAppContext) {
        let browser = Browser::open(cx);
        activate(cx, browser.handle.into());
        let resize = |cx: &mut TestAppContext, width| {
            let visual = browser.visual(cx);
            visual.simulate_resize(gpui::size(gpui::px(width), gpui::px(720.0)));
            visual.run_until_parked();
            browser.redraw(cx);
        };
        resize(cx, 760.0);
        browser.drawn(cx, "toolbar");
        browser.run(cx, "toggleReadingChat");
        browser.drawn(cx, "reading-chat");
        assert!(browser.bounds(cx, "toolbar").is_none());
        resize(cx, 1400.0);
        browser.drawn(cx, "reading-chat");
        browser.drawn(cx, "toolbar");
        resize(cx, 760.0);
        assert!(browser.bounds(cx, "toolbar").is_none());
        browser.keys(cx, "escape");
        assert!(browser.bounds(cx, "reading-chat").is_none());
        browser.drawn(cx, "toolbar");
    }

    #[gpui::test]
    fn reading_chat_keeps_a_draft_across_tabs_and_closing(cx: &mut TestAppContext) {
        let browser = Browser::open(cx);
        activate(cx, browser.handle.into());
        browser.keys(cx, "cmd-shift-y");
        browser.drawn(cx, "reading-chat");
        browser.typed(cx, "draft");
        browser.keys(cx, "shift-enter");
        browser.typed(cx, "line");
        browser.keys(cx, "escape");
        assert!(browser.bounds(cx, "reading-chat").is_none());
        browser.keys(cx, "cmd-shift-y");
        browser.new_tab(cx, "https://second.example/");
        browser.drawn(cx, "reading-chat");
        browser.update(cx, |view, _, cx| {
            let chat = view.reading_chat.as_ref().unwrap();
            assert_eq!(chat.input.read(cx).text(), "draft\nline");
            assert_eq!(chat.turns.len(), 1);
        });
    }

    #[gpui::test]
    fn reading_chat_uses_only_the_chosen_examples(cx: &mut TestAppContext) {
        let browser = Browser::open(cx);
        activate(cx, browser.handle.into());
        browser.run(cx, "toggleReadingChat");
        browser.typed(cx, "@");
        browser.drawn(cx, "chat-sources");
        browser.keys(cx, "down");
        browser.keys(cx, "enter");
        browser.typed(cx, "Compare");
        browser.keys(cx, "enter");
        browser.update(cx, |view, _, cx| {
            let chat = view.reading_chat.as_ref().unwrap();
            assert_eq!(chat.turns.len(), 2);
            assert_eq!(chat.turns[0].sources, [0, 1]);
            assert_eq!(chat.turns[1].sources, [0]);
            assert_eq!(chat.turns[1].question, "Compare");
            assert_eq!(chat.input.read(cx).text(), "");
        });
        browser.click(cx, "chat-first-citation");
        browser.drawn(cx, "chat-quote");
        browser.click(cx, "chat-first-citation");
        assert!(browser.bounds(cx, "chat-quote").is_none());
        browser.click(cx, "chat-new");
        assert!(browser.view(cx, |view| {
            view.reading_chat.as_ref().unwrap().turns.is_empty()
        }));
    }

    #[test]
    fn trigger_requires_a_separate_word() {
        assert_eq!(before_source_trigger("@"), Some(""));
        assert_eq!(before_source_trigger("draft\n@"), Some("draft\n"));
        assert_eq!(before_source_trigger("person@"), None);
        assert_eq!(before_source_trigger("person@example.org"), None);
    }

    #[gpui::test]
    fn reading_chat_stays_out_of_private_windows(cx: &mut TestAppContext) {
        let browser = Browser::open_kind(cx, WindowKind::Incognito, |_| {});
        browser.run(cx, "toggleReadingChat");
        assert!(browser.view(cx, |view| view.reading_chat.is_none()));
        assert!(browser.bounds(cx, "url-reading-chat").is_none());
    }

    #[test]
    fn chat_width_keeps_a_readable_page_or_uses_its_area() {
        for width in 0..=1600 {
            for saved in [100.0, 320.0, 360.0, 500.0, 700.0] {
                let width = width as f32;
                let space = Space::fit(width, saved, 8.0);
                if width < 808.0 {
                    assert_eq!(space.room, width);
                    assert_eq!(space.gap, 0.0);
                } else {
                    assert!(width - space.room >= 480.0);
                    assert!((320.0..=600.0).contains(&(space.room - space.gap)));
                }
            }
        }
    }
}
