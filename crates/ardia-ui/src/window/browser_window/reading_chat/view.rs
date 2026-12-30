use ardia_theme::tokens::{icon_button, radius, space};
use gpui::{
    AnyElement, App, AppContext, ClickEvent, Context, DragMoveEvent, IntoElement, ParentElement,
    Styled, Window, div, prelude::*,
};

use super::routes::{QUESTION, ROUTES, Turn};
use super::{BrowserWindowView, Chat, DEFAULT_SOURCES, Space, focus_field, side_panel};
use crate::look::Palette;
use crate::msg::Msg;
use crate::primitives::controls::{
    ButtonKind, EmptyDrag, IconButton, PushButton, multiline_field_box,
};
use crate::primitives::icons::Icon;
use crate::primitives::shapes::Divider;
use crate::primitives::text_input::{MoveDown, MoveUp};
use crate::primitives::tokens::{line_height, typography::TextRole};
use crate::scale::{points, px};
use crate::window::chrome::Chrome;
use crate::window::layout::Rect;

struct Resize;

fn edit(
    cx: &Context<BrowserWindowView>,
    change: impl Fn(&mut Chat, &mut App) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |view, _, window, cx| {
        if let Some(chat) = view.reading_chat.as_mut().filter(|chat| chat.open) {
            change(chat, cx);
            focus_field(&chat.input, &view.host, window, cx);
            cx.notify();
        }
    })
}

impl Chat {
    pub(in crate::window::browser_window) fn render(
        &self,
        chrome: &Chrome,
        card: Rect,
        space: Space,
        cx: &Context<BrowserWindowView>,
    ) -> AnyElement {
        let p = chrome.p;
        let width = space.room - space.gap;
        let right = card.right() + space.room;
        let header = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(space::M))
            .h(px(side_panel::HEADER))
            .pl(px(space::XL))
            .pr(px(space::M))
            .child(TextRole::Label.apply(div()).child("Чат"))
            .child(
                TextRole::Supporting
                    .apply(div())
                    .flex_1()
                    .text_color(p.text_secondary)
                    .child("Демо"),
            )
            .child(
                IconButton::new("chat-new", Icon::Plus, p)
                    .selector("chat-new")
                    .size(icon_button::S)
                    .tooltip("Новый чат", p)
                    .on_click(edit(cx, |chat, cx| {
                        chat.turns.clear();
                        chat.selected = DEFAULT_SOURCES;
                        chat.picker = None;
                        chat.quote = None;
                        chat.input.update(cx, |field, cx| field.clear(cx));
                    })),
            )
            .child(
                IconButton::new("chat-close", Icon::XMark, p)
                    .selector("chat-close")
                    .size(icon_button::S)
                    .tooltip("Закрыть чат", p)
                    .on_click(chrome.emit.click(Msg::command("toggleReadingChat"))),
            );

        let history = div()
            .id("chat-history")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(space::XL))
            .py(px(space::L))
            .when(self.turns.is_empty(), |empty| {
                empty
                    .child(
                        TextRole::Body
                            .apply(div())
                            .child("В демо можно сравнить время на трёх маршрутах."),
                    )
                    .child(
                        PushButton::new("chat-example", "Подставить вопрос", p)
                            .kind(ButtonKind::Link)
                            .on_click(edit(cx, |chat, cx| {
                                chat.input
                                    .update(cx, |field, cx| field.set_text(QUESTION, false, cx));
                                chat.picker = None;
                            })),
                    )
            })
            .children(
                self.turns
                    .iter()
                    .enumerate()
                    .map(|(i, turn)| self.turn(i, turn, p, cx)),
            );

        div()
            .id("reading-chat")
            .debug_selector(|| "reading-chat".into())
            .absolute()
            .left(px(right - width))
            .top(px(card.y))
            .w(px(width))
            .h(px(card.h))
            .rounded(px(chrome.layout.frame.radius))
            .bg(p.card)
            .text_color(p.text)
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(header)
            .child(Divider::horizontal(p))
            .child(history)
            .when_some(self.picker, |panel, active| {
                panel.child(self.sources(active, p, cx))
            })
            .child(self.composer(p, cx))
            .when(space.gap > 0.0, |panel| {
                panel.child(
                    Divider::resize_handle("chat-resize", p)
                        .debug_selector(|| "chat-resize".into())
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(px(space::S))
                        .cursor_col_resize()
                        .on_drag(Resize, |_, _, _, cx| cx.new(|_| EmptyDrag))
                        .on_drag_move(cx.listener(
                            move |view, event: &DragMoveEvent<Resize>, _, cx| {
                                if let Some(chat) = view.reading_chat.as_mut() {
                                    let wanted = right - points(event.event.position.x);
                                    chat.width = side_panel::panel_width(wanted.into());
                                    cx.notify();
                                }
                            },
                        )),
                )
            })
            .into_any_element()
    }

    fn turn(
        &self,
        i: usize,
        turn: &Turn,
        p: &Palette,
        cx: &Context<BrowserWindowView>,
    ) -> AnyElement {
        let links = div().flex().flex_wrap().gap(px(space::L)).children(
            turn.sources.iter().enumerate().map(|(n, &route)| {
                PushButton::new(
                    ("chat-cite", i * ROUTES.len() + route),
                    format!("{}. {}", n + 1, ROUTES[route].title),
                    p,
                )
                .kind(ButtonKind::Link)
                .caption()
                .when(i == 0 && n == 0, |link| {
                    link.selector("chat-first-citation")
                })
                .on_click(edit(cx, move |chat, _| {
                    let key = (i, route);
                    chat.quote = (chat.quote != Some(key)).then_some(key);
                    if i + 1 == chat.turns.len() {
                        chat.scroll.scroll_to_bottom();
                    }
                }))
            }),
        );
        div()
            .flex()
            .flex_col()
            .gap(px(space::M))
            .mb(px(space::XXL))
            .child(
                div().flex().justify_end().child(
                    TextRole::Body
                        .apply(div())
                        .min_w_0()
                        .bg(p.toolbar_hover)
                        .rounded(px(radius::card()))
                        .px(px(space::L))
                        .py(px(space::M))
                        .child(turn.question.clone()),
                ),
            )
            .child(
                TextRole::Body
                    .apply(div())
                    .line_height(px(line_height::PROSE_BODY))
                    .child(turn.answer.clone()),
            )
            .child(links)
            .when_some(
                self.quote.filter(|(index, _)| *index == i),
                |body, (_, route)| {
                    body.child(
                        TextRole::Supporting
                            .apply(div())
                            .text_color(p.text_secondary)
                            .debug_selector(|| "chat-quote".into())
                            .child(format!("«{}»", ROUTES[route].quote)),
                    )
                },
            )
            .into_any_element()
    }

    fn sources(&self, active: usize, p: &Palette, cx: &Context<BrowserWindowView>) -> AnyElement {
        div()
            .id("chat-sources")
            .debug_selector(|| "chat-sources".into())
            .flex_none()
            .px(px(space::L))
            .pb(px(space::M))
            .child(Divider::horizontal(p))
            .children(ROUTES.iter().enumerate().map(|(index, route)| {
                let label = if self.selected[index] {
                    "Убрать"
                } else {
                    "Добавить"
                };
                div()
                    .flex()
                    .items_center()
                    .px(px(space::M))
                    .rounded(px(radius::control()))
                    .when(index == active, |row| row.bg(p.row_selected))
                    .child(
                        TextRole::Body
                            .apply(div())
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(route.title),
                    )
                    .child(
                        PushButton::new(("chat-source", index), label, p)
                            .kind(ButtonKind::Link)
                            .on_click(edit(cx, move |chat, cx| chat.toggle_source(index, cx))),
                    )
            }))
            .into_any_element()
    }

    fn composer(&self, p: &Palette, cx: &Context<BrowserWindowView>) -> AnyElement {
        let count = self.selected.iter().filter(|&&selected| selected).count();
        let can_submit_question = count > 0 && !self.input.read(cx).text().trim().is_empty();
        let label = if count == 0 {
            "@  Добавить источник".to_owned()
        } else {
            format!("@  Источники ({count})")
        };
        div()
            .flex_none()
            .px(px(space::L))
            .pb(px(space::L))
            .capture_action(cx.listener(|view, _: &MoveUp, _, cx| {
                view.move_source(ROUTES.len() - 1, cx);
            }))
            .capture_action(cx.listener(|view, _: &MoveDown, _, cx| {
                view.move_source(1, cx);
            }))
            .child(
                multiline_field_box(&self.input, p, false)
                    .debug_selector(|| "chat-input".into())
                    .flex_col()
                    .child(div().w_full().flex_1().min_h_0().child(self.input.clone()))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_between()
                            .child(
                                PushButton::new("chat-picker", label, p)
                                    .selector("chat-picker")
                                    .kind(ButtonKind::QuietLink)
                                    .on_click(edit(cx, |chat, _| {
                                        chat.picker = chat.picker.is_none().then_some(0)
                                    })),
                            )
                            .child(
                                IconButton::new("chat-send", Icon::ArrowUp, p)
                                    .selector("chat-send")
                                    .color(p.accent)
                                    .disabled(!can_submit_question || self.picker.is_some())
                                    .tooltip("Сравнить маршруты", p)
                                    .on_click(edit(cx, Chat::submit)),
                            ),
                    ),
            )
            .into_any_element()
    }
}
