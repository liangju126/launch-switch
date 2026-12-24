mod i18n;
mod startup;

use std::collections::HashSet;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, Theme, ThemeMode, WindowExt as _,
    alert::Alert,
    button::{Button, ButtonVariant, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    label::Label,
    scroll::ScrollableElement as _,
    switch::Switch,
    tag::Tag,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use i18n::Language;
use startup::{StartupItem, StartupScope, load_startup_items, set_startup_item_enabled};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

struct StartupManagerApp {
    language: Language,
    items: Vec<StartupItem>,
    pending_ids: HashSet<String>,
    status_error: Option<SharedString>,
    filter_scope: Option<StartupScope>,
    search_query: String,
    search_input: Entity<InputState>,
    _subscriptions: [Subscription; 1],
}

impl StartupManagerApp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let language = Language::Zh;
        let search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(language.search_placeholder())
        });

        let search_sub = cx.subscribe(&search_input, |this, input, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.search_query = input.read(cx).value().trim().to_ascii_lowercase();
                cx.notify();
            }
        });

        Self {
            language,
            items: load_startup_items(),
            pending_ids: HashSet::new(),
            status_error: None,
            filter_scope: None,
            search_query: String::new(),
            search_input,
            _subscriptions: [search_sub],
        }
    }

    fn refresh(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.status_error = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let items = cx
                .background_executor()
                .spawn(async move { load_startup_items() })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.items = items;
                cx.notify();
            });
        })
        .detach();
    }

    fn toggle_item(&mut self, item: StartupItem, enable: bool, cx: &mut Context<Self>) {
        if self.pending_ids.contains(&item.id) {
            return;
        }
        let item_id = item.id.clone();
        let item_label = item.label.clone();
        self.pending_ids.insert(item_id.clone());
        self.status_error = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let res = set_startup_item_enabled(&item, enable);
                    let items = if res.is_ok() {
                        Some(load_startup_items())
                    } else {
                        None
                    };
                    (res, items)
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.pending_ids.remove(&item_id);
                match result {
                    (Ok(()), Some(items)) => {
                        this.items = items;
                    }
                    (Ok(()), None) => {
                        this.items = load_startup_items();
                    }
                    (Err(err), _) => {
                        let msg: SharedString = if err.contains("canceled") {
                            this.language.auth_canceled().into()
                        } else {
                            format!(
                                "{}: {} ({err})",
                                this.language.toggle_failed_prefix(),
                                item_label
                            )
                            .into()
                        };
                        this.status_error = Some(msg);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn set_scope(
        &mut self,
        scope: Option<StartupScope>,
        _: &ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.filter_scope = scope;
        cx.notify();
    }

    fn set_language(&mut self, language: Language, window: &mut Window, cx: &mut Context<Self>) {
        if self.language == language {
            return;
        }
        self.language = language;
        self.search_input.update(cx, |input, cx| {
            input.set_placeholder(language.search_placeholder(), window, cx);
        });
        cx.notify();
    }

    fn open_settings(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let app = cx.entity().clone();
        window.open_sheet(cx, move |sheet, _, cx| {
            let lang = app.read(cx).language;
            let is_dark = cx.theme().is_dark();
            let scopes = [
                StartupScope::UserAgent,
                StartupScope::GlobalAgent,
                StartupScope::GlobalDaemon,
            ];

            sheet
                .size(px(380.))
                .title(lang.settings_title())
                .child(
                    v_flex()
                        .gap_5()
                        .child(
                            v_flex()
                                .gap_2()
                                .child(Label::new(lang.language_section_title()))
                                .child(
                                    Label::new(lang.language_section_desc())
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground),
                                )
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .child(
                                            Button::new("lang-zh")
                                                .small()
                                                .with_variant(if lang == Language::Zh {
                                                    ButtonVariant::Primary
                                                } else {
                                                    ButtonVariant::Secondary
                                                })
                                                .label("简体中文")
                                                .on_click({
                                                    let app = app.clone();
                                                    move |_, window, cx| {
                                                        app.update(cx, |this, cx| {
                                                            this.set_language(
                                                                Language::Zh,
                                                                window,
                                                                cx,
                                                            );
                                                        });
                                                    }
                                                }),
                                        )
                                        .child(
                                            Button::new("lang-en")
                                                .small()
                                                .with_variant(if lang == Language::En {
                                                    ButtonVariant::Primary
                                                } else {
                                                    ButtonVariant::Secondary
                                                })
                                                .label("English")
                                                .on_click({
                                                    let app = app.clone();
                                                    move |_, window, cx| {
                                                        app.update(cx, |this, cx| {
                                                            this.set_language(
                                                                Language::En,
                                                                window,
                                                                cx,
                                                            );
                                                        });
                                                    }
                                                }),
                                        ),
                                ),
                        )
                        .child(
                            v_flex()
                                .gap_2()
                                .pt_3()
                                .border_t_1()
                                .border_color(cx.theme().border)
                                .child(Label::new(lang.theme_section_title()))
                                .child(
                                    Label::new(lang.theme_section_desc())
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground),
                                )
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .child(
                                            Button::new("theme-light")
                                                .small()
                                                .with_variant(if !is_dark {
                                                    ButtonVariant::Primary
                                                } else {
                                                    ButtonVariant::Secondary
                                                })
                                                .label(lang.theme_light())
                                                .on_click(|_, window, cx| {
                                                    Theme::change(
                                                        ThemeMode::Light,
                                                        Some(window),
                                                        cx,
                                                    );
                                                }),
                                        )
                                        .child(
                                            Button::new("theme-dark")
                                                .small()
                                                .with_variant(if is_dark {
                                                    ButtonVariant::Primary
                                                } else {
                                                    ButtonVariant::Secondary
                                                })
                                                .label(lang.theme_dark())
                                                .on_click(|_, window, cx| {
                                                    Theme::change(
                                                        ThemeMode::Dark,
                                                        Some(window),
                                                        cx,
                                                    );
                                                }),
                                        ),
                                ),
                        )
                        .child(
                            v_flex()
                                .gap_2()
                                .pt_3()
                                .border_t_1()
                                .border_color(cx.theme().border)
                                .child(Label::new(lang.scope_legend_title()))
                                .children(scopes.into_iter().enumerate().map(|(ix, scope)| {
                                    v_flex()
                                        .gap_1()
                                        .child(
                                            Tag::secondary()
                                                .small()
                                                .child(lang.scope_label(scope)),
                                        )
                                        .child(
                                            Label::new(lang.scope_description(scope))
                                                .id(("legend-desc", ix))
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground),
                                        )
                                })),
                        )
                        .child(
                            h_flex()
                                .pt_3()
                                .border_t_1()
                                .border_color(cx.theme().border)
                                .items_center()
                                .justify_between()
                                .child(
                                    Label::new(lang.version_label())
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground),
                                )
                                .child(
                                    Tag::info()
                                        .small()
                                        .child(format!("v{APP_VERSION}")),
                                ),
                        ),
                )
                .footer(
                    h_flex().w_full().justify_end().child(
                        Button::new("close-settings")
                            .primary()
                            .small()
                            .label(lang.done())
                            .on_click(|_, window, cx| {
                                window.close_sheet(cx);
                            }),
                    ),
                )
        });
    }

    fn filtered_items(&self) -> Vec<&StartupItem> {
        self.items
            .iter()
            .filter(|item| {
                if let Some(scope) = self.filter_scope
                    && item.scope != scope
                {
                    return false;
                }
                if self.search_query.is_empty() {
                    return true;
                }
                let q = self.search_query.as_str();
                item.label.to_ascii_lowercase().contains(q)
                    || item
                        .program
                        .as_deref()
                        .is_some_and(|p| p.to_ascii_lowercase().contains(q))
                    || item
                        .path
                        .to_string_lossy()
                        .to_ascii_lowercase()
                        .contains(q)
            })
            .collect()
    }
}

impl Render for StartupManagerApp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.language;
        let filtered = self.filtered_items();
        let total_count = self.items.len();
        let shown_count = filtered.len();

        let filter_options: [(Option<StartupScope>, &'static str, &'static str); 4] = [
            (None, "filter-all", lang.filter_all()),
            (
                Some(StartupScope::UserAgent),
                "filter-user",
                lang.scope_filter_label(StartupScope::UserAgent),
            ),
            (
                Some(StartupScope::GlobalAgent),
                "filter-global-agent",
                lang.scope_filter_label(StartupScope::GlobalAgent),
            ),
            (
                Some(StartupScope::GlobalDaemon),
                "filter-daemon",
                lang.scope_filter_label(StartupScope::GlobalDaemon),
            ),
        ];

        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .p_5()
            .gap_4()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .pb_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(Label::new(lang.app_title()).text_xl())
                            .child(Tag::info().small().child(format!("v{APP_VERSION}")))
                            .child(Tag::primary().small().child("macOS"))
                            .child(
                                Tag::secondary()
                                    .small()
                                    .child(format!("{shown_count} / {total_count}")),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("refresh")
                                    .secondary()
                                    .small()
                                    .label(lang.refresh())
                                    .on_click(cx.listener(Self::refresh)),
                            )
                            .child(
                                Button::new("settings")
                                    .secondary()
                                    .small()
                                    .label(lang.settings())
                                    .on_click(cx.listener(Self::open_settings)),
                            ),
                    ),
            )
            .when_some(self.status_error.clone(), |this, err| {
                this.child(
                    Alert::error("status-error", err).on_close(cx.listener(|this, _, _, cx| {
                        this.status_error = None;
                        cx.notify();
                    })),
                )
            })
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_3()
                    .child(div().flex_1().child(Input::new(&self.search_input)))
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1()
                            .children(filter_options.into_iter().map(|(scope, id, title)| {
                                let is_active = self.filter_scope == scope;
                                Button::new(id)
                                    .small()
                                    .with_variant(if is_active {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Ghost
                                    })
                                    .label(title)
                                    .on_click(cx.listener(move |this, ev, window, cx| {
                                        this.set_scope(scope, ev, window, cx)
                                    }))
                            })),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .gap_2()
                    .overflow_y_scrollbar()
                    .when(filtered.is_empty(), |this| {
                        this.child(
                            v_flex()
                                .w_full()
                                .p_6()
                                .items_center()
                                .justify_center()
                                .rounded_lg()
                                .border_1()
                                .border_color(cx.theme().border)
                                .child(
                                    Label::new(lang.empty_state())
                                        .id("empty-state")
                                        .text_color(cx.theme().muted_foreground),
                                ),
                        )
                    })
                    .children(filtered.into_iter().map(|item| {
                        let scope_tag = match item.scope {
                            StartupScope::UserAgent => Tag::info().small(),
                            StartupScope::GlobalAgent => Tag::primary().outline().small(),
                            StartupScope::GlobalDaemon => Tag::warning().outline().small(),
                        }
                        .child(lang.scope_label(item.scope));

                        let switch_color = match item.scope {
                            StartupScope::UserAgent => cx.theme().green,
                            StartupScope::GlobalAgent => cx.theme().blue,
                            StartupScope::GlobalDaemon => cx.theme().magenta,
                        };
                        let is_pending = self.pending_ids.contains(&item.id);
                        let item_for_toggle = (*item).clone();

                        let label_id: SharedString = format!("label:{}", item.id).into();
                        let program_id: SharedString = format!("program:{}", item.id).into();
                        let path_id: SharedString = format!("path:{}", item.id).into();
                        let switch_id: SharedString = format!("switch:{}", item.id).into();

                        h_flex()
                            .w_full()
                            .p_3()
                            .gap_4()
                            .items_center()
                            .justify_between()
                            .rounded_lg()
                            .border_1()
                            .border_color(cx.theme().border)
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                Label::new(item.label.clone()).id(label_id),
                                            )
                                            .child(scope_tag)
                                            .when(item.scope.requires_admin(), |this| {
                                                this.child(
                                                    Tag::warning()
                                                        .small()
                                                        .child(lang.admin_required()),
                                                )
                                            })
                                            .when(item.run_at_load, |this| {
                                                this.child(
                                                    Tag::secondary()
                                                        .small()
                                                        .child(lang.run_at_load()),
                                                )
                                            }),
                                    )
                                    .when_some(item.program.clone(), |this, program| {
                                        this.child(
                                            Label::new(program)
                                                .id(program_id)
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground),
                                        )
                                    })
                                    .child(
                                        Label::new(item.path.display().to_string())
                                            .id(path_id)
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_3()
                                    .child(if is_pending {
                                        Tag::info().small().child(lang.toggling())
                                    } else if item.enabled {
                                        Tag::success().small().child(lang.enabled())
                                    } else {
                                        Tag::secondary().outline().small().child(lang.disabled())
                                    })
                                    .child(
                                        Switch::new(switch_id)
                                            .checked(item.enabled)
                                            .color(switch_color)
                                            .disabled(is_pending)
                                            .tooltip(lang.switch_tooltip(item.scope.requires_admin()))
                                            .on_change(cx.listener(
                                                move |this, next_enabled, _, cx| {
                                                    this.toggle_item(
                                                        item_for_toggle.clone(),
                                                        *next_enabled,
                                                        cx,
                                                    );
                                                },
                                            )),
                                    ),
                            )
                    })),
            )
    }
}

fn main() {
    application()
        .with_assets(assets::Assets)
        .run(|cx| {
            init(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let bounds = Bounds::centered(None, size(px(900.), px(640.)), cx);
            open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("LaunchSwitch".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| StartupManagerApp::new(window, cx)),
            )
            .detach_and_log_err(cx);
        });
}
