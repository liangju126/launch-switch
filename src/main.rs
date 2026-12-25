mod i18n;
mod startup;

use std::{collections::HashSet, path::PathBuf};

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
use startup::{
    RuntimeStatus, StartupItem, StartupScope, load_startup_items, read_plist_preview,
    remove_startup_item, reveal_in_finder, set_startup_item_enabled,
};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScopeFilter {
    All,
    Scope(StartupScope),
    Leftovers,
}

struct StartupManagerApp {
    language: Language,
    items: Vec<StartupItem>,
    is_loading: bool,
    pending_ids: HashSet<String>,
    status_error: Option<SharedString>,
    filter: ScopeFilter,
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

        let mut app = Self {
            language,
            items: Vec::new(),
            is_loading: true,
            pending_ids: HashSet::new(),
            status_error: None,
            filter: ScopeFilter::All,
            search_query: String::new(),
            search_input,
            _subscriptions: [search_sub],
        };
        app.spawn_scan(cx);
        app
    }

    fn spawn_scan(&mut self, cx: &mut Context<Self>) {
        self.is_loading = true;
        self.status_error = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let items = cx
                .background_executor()
                .spawn(async move { load_startup_items() })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.is_loading = false;
                this.items = items;
                cx.notify();
            });
        })
        .detach();
    }

    fn refresh(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.spawn_scan(cx);
    }

    fn run_item_action(
        &mut self,
        item: StartupItem,
        cx: &mut Context<Self>,
        action: impl FnOnce(&StartupItem) -> Result<(), String> + Send + 'static,
    ) {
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
                    let res = action(&item);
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

    fn toggle_item(&mut self, item: StartupItem, enable: bool, cx: &mut Context<Self>) {
        self.run_item_action(item, cx, move |item| set_startup_item_enabled(item, enable));
    }

    fn clean_item(&mut self, item: StartupItem, cx: &mut Context<Self>) {
        self.run_item_action(item, cx, remove_startup_item);
    }

    fn reveal_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { reveal_in_finder(&path) })
                .await;

            if let Err(err) = result {
                let _ = this.update(cx, |this, cx| {
                    this.status_error = Some(err.into());
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn inspect_item(&mut self, item: StartupItem, window: &mut Window, cx: &mut Context<Self>) {
        let app = cx.entity().clone();
        let preview_text: SharedString = match read_plist_preview(&item.path) {
            Ok(xml) => xml.into(),
            Err(err) => err.into(),
        };

        window.open_sheet(cx, move |sheet, _, cx| {
            let lang = app.read(cx).language;
            let accent = scope_accent_color(item.scope, cx);
            let display_name = item
                .app_name
                .clone()
                .unwrap_or_else(|| item.label.clone());
            let plist_path = item.path.clone();
            let exe_path = item.executable.as_deref().and_then(|raw| {
                if raw.starts_with('/') {
                    Some(PathBuf::from(raw))
                } else {
                    None
                }
            });
            let can_reveal_exe = !item.target_missing && exe_path.is_some();
            let label_for_copy = item.label.clone();

            sheet
                .size(px(520.))
                .title(lang.inspect_title())
                .child(
                    v_flex()
                        .gap_4()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_3()
                                .child(render_item_icon(&item, accent))
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap_1()
                                        .child(
                                            Label::new(display_name)
                                                .id("inspect-title")
                                                .text_lg(),
                                        )
                                        .child(
                                            Label::new(item.label.clone())
                                                .id("inspect-label")
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground),
                                        ),
                                ),
                        )
                        .child(
                            h_flex()
                                .flex_wrap()
                                .gap_2()
                                .child(scope_tag(item.scope, lang))
                                .child(if item.enabled {
                                    Tag::success().small().child(lang.enabled())
                                } else {
                                    Tag::secondary().outline().small().child(lang.disabled())
                                })
                                .when_some(
                                    runtime_tag(item.runtime_status, lang),
                                    |this, tag| this.child(tag),
                                )
                                .when(item.target_missing, |this| {
                                    this.child(
                                        Tag::danger().small().child(lang.target_missing_badge()),
                                    )
                                }),
                        )
                        .child(
                            h_flex()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    Button::new("inspect-reveal-plist")
                                        .secondary()
                                        .small()
                                        .label(lang.reveal_plist())
                                        .on_click({
                                            let app = app.clone();
                                            let plist_path = plist_path.clone();
                                            move |_, _, cx| {
                                                app.update(cx, |this, cx| {
                                                    this.reveal_path(plist_path.clone(), cx);
                                                });
                                            }
                                        }),
                                )
                                .child(
                                    Button::new("inspect-reveal-program")
                                        .secondary()
                                        .small()
                                        .disabled(!can_reveal_exe)
                                        .label(lang.reveal_program())
                                        .on_click({
                                            let app = app.clone();
                                            let exe_path = exe_path.clone();
                                            move |_, _, cx| {
                                                if let Some(path) = exe_path.clone() {
                                                    app.update(cx, |this, cx| {
                                                        this.reveal_path(path, cx);
                                                    });
                                                }
                                            }
                                        }),
                                )
                                .child(
                                    Button::new("inspect-copy-label")
                                        .ghost()
                                        .small()
                                        .label(lang.copy_label())
                                        .on_click(move |_, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                label_for_copy.clone(),
                                            ));
                                        }),
                                ),
                        )
                        .when_some(item.program.clone(), |this, program| {
                            this.child(
                                v_flex()
                                    .gap_1()
                                    .child(
                                        Label::new(lang.command_label())
                                            .id("inspect-cmd-title")
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground),
                                    )
                                    .child(
                                        Label::new(program)
                                            .id("inspect-cmd-val")
                                            .selectable(true)
                                            .text_xs(),
                                    ),
                            )
                        })
                        .child(
                            v_flex()
                                .gap_1()
                                .child(
                                    Label::new(lang.plist_path_label())
                                        .id("inspect-path-title")
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground),
                                )
                                .child(
                                    Label::new(item.path.display().to_string())
                                        .id("inspect-path-val")
                                        .selectable(true)
                                        .text_xs(),
                                ),
                        )
                        .child(
                            v_flex()
                                .gap_2()
                                .child(
                                    Label::new(lang.plist_content())
                                        .id("inspect-plist-title")
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .p_3()
                                        .rounded_md()
                                        .border_1()
                                        .border_color(cx.theme().border)
                                        .bg(cx.theme().secondary.opacity(0.35))
                                        .child(
                                            Label::new(preview_text.clone())
                                                .id("inspect-plist-xml")
                                                .selectable(true)
                                                .text_xs(),
                                        ),
                                ),
                        ),
                )
                .footer(
                    h_flex().w_full().justify_end().child(
                        Button::new("close-inspect")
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

    fn confirm_clean_item(&self, item: StartupItem, window: &mut Window, cx: &mut Context<Self>) {
        let app = cx.entity().clone();
        let lang = self.language;
        let desc = lang.clean_confirm_desc(
            &item.label,
            item.executable.as_deref(),
            &item.path.display().to_string(),
            item.scope.requires_admin(),
        );

        window.open_alert_dialog(cx, move |alert, _, _| {
            let app = app.clone();
            let item = item.clone();
            alert
                .confirm()
                .title(lang.clean_confirm_title())
                .description(desc.clone())
                .ok_text(lang.confirm_clean())
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(lang.cancel())
                .on_ok(move |_, _, cx| {
                    app.update(cx, |this, cx| {
                        this.clean_item(item.clone(), cx);
                    });
                    true
                })
        });
    }

    fn set_filter(
        &mut self,
        filter: ScopeFilter,
        _: &ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.filter = filter;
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
                match self.filter {
                    ScopeFilter::All => {}
                    ScopeFilter::Scope(scope) if item.scope != scope => return false,
                    ScopeFilter::Scope(_) => {}
                    ScopeFilter::Leftovers if !item.target_missing => return false,
                    ScopeFilter::Leftovers => {}
                }
                if self.search_query.is_empty() {
                    return true;
                }
                let q = self.search_query.as_str();
                item.label.to_ascii_lowercase().contains(q)
                    || item
                        .app_name
                        .as_deref()
                        .is_some_and(|name| name.to_ascii_lowercase().contains(q))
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

fn scope_accent_color(scope: StartupScope, cx: &App) -> Hsla {
    match scope {
        StartupScope::UserAgent => cx.theme().green,
        StartupScope::GlobalAgent => cx.theme().blue,
        StartupScope::GlobalDaemon => cx.theme().magenta,
    }
}

fn scope_tag(scope: StartupScope, lang: Language) -> Tag {
    match scope {
        StartupScope::UserAgent => Tag::info().small(),
        StartupScope::GlobalAgent => Tag::primary().outline().small(),
        StartupScope::GlobalDaemon => Tag::warning().outline().small(),
    }
    .child(lang.scope_label(scope))
}

fn runtime_tag(status: RuntimeStatus, lang: Language) -> Option<Tag> {
    match status {
        RuntimeStatus::Running { pid } => {
            Some(Tag::success().outline().small().child(lang.running_pid(pid)))
        }
        RuntimeStatus::Exited { code } => {
            Some(Tag::danger().outline().small().child(lang.exited_code(code)))
        }
        RuntimeStatus::Stopped => {
            Some(Tag::secondary().outline().small().child(lang.stopped()))
        }
        RuntimeStatus::Unknown => None,
    }
}

fn render_item_icon(item: &StartupItem, accent: Hsla) -> AnyElement {
    if let Some(icon_path) = &item.app_icon {
        return img(icon_path.clone())
            .size(px(34.))
            .rounded_md()
            .flex_shrink_0()
            .into_any_element();
    }

    let initial: String = item
        .app_name
        .as_deref()
        .unwrap_or(&item.label)
        .chars()
        .find(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());

    div()
        .flex()
        .size(px(34.))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded_md()
        .bg(accent.opacity(0.14))
        .text_color(accent)
        .text_sm()
        .child(initial)
        .into_any_element()
}

impl Render for StartupManagerApp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.language;
        let filtered = self.filtered_items();
        let total_count = self.items.len();
        let leftover_count = self.items.iter().filter(|item| item.target_missing).count();
        let shown_count = filtered.len();

        let filter_options: [(ScopeFilter, &'static str, SharedString); 5] = [
            (ScopeFilter::All, "filter-all", lang.filter_all().into()),
            (
                ScopeFilter::Scope(StartupScope::UserAgent),
                "filter-user",
                lang.scope_filter_label(StartupScope::UserAgent).into(),
            ),
            (
                ScopeFilter::Scope(StartupScope::GlobalAgent),
                "filter-global-agent",
                lang.scope_filter_label(StartupScope::GlobalAgent).into(),
            ),
            (
                ScopeFilter::Scope(StartupScope::GlobalDaemon),
                "filter-daemon",
                lang.scope_filter_label(StartupScope::GlobalDaemon).into(),
            ),
            (
                ScopeFilter::Leftovers,
                "filter-leftovers",
                lang.filter_leftovers(leftover_count).into(),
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
                                    .disabled(self.is_loading)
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
                            .children(filter_options.into_iter().map(|(filter, id, title)| {
                                let is_active = self.filter == filter;
                                Button::new(id)
                                    .small()
                                    .with_variant(if is_active {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Ghost
                                    })
                                    .label(title)
                                    .on_click(cx.listener(move |this, ev, window, cx| {
                                        this.set_filter(filter, ev, window, cx)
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
                    .when(self.is_loading && filtered.is_empty(), |this| {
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
                                    Label::new(lang.scanning())
                                        .id("loading-state")
                                        .text_color(cx.theme().muted_foreground),
                                ),
                        )
                    })
                    .when(!self.is_loading && filtered.is_empty(), |this| {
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
                        let switch_color = scope_accent_color(item.scope, cx);
                        let is_pending = self.pending_ids.contains(&item.id);
                        let item_for_toggle = (*item).clone();
                        let item_for_clean = (*item).clone();
                        let item_for_inspect = (*item).clone();
                        let path_for_reveal = item.path.clone();

                        let primary_title = item
                            .app_name
                            .clone()
                            .unwrap_or_else(|| item.label.clone());
                        let show_sub_label = item
                            .app_name
                            .as_deref()
                            .is_some_and(|name| name != item.label.as_str());

                        let title_id: SharedString = format!("title:{}", item.id).into();
                        let sub_label_id: SharedString = format!("sublabel:{}", item.id).into();
                        let program_id: SharedString = format!("program:{}", item.id).into();
                        let path_id: SharedString = format!("path:{}", item.id).into();
                        let switch_id: SharedString = format!("switch:{}", item.id).into();
                        let clean_id: SharedString = format!("clean:{}", item.id).into();
                        let reveal_id: SharedString = format!("reveal:{}", item.id).into();
                        let inspect_id: SharedString = format!("inspect:{}", item.id).into();

                        h_flex()
                            .w_full()
                            .p_3()
                            .gap_3()
                            .items_center()
                            .justify_between()
                            .rounded_lg()
                            .border_1()
                            .border_color(if item.target_missing {
                                cx.theme().danger.opacity(0.45)
                            } else {
                                cx.theme().border
                            })
                            .child(
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .items_center()
                                    .gap_3()
                                    .child(render_item_icon(item, switch_color))
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .gap_1()
                                            .child(
                                                h_flex()
                                                    .flex_wrap()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        Label::new(primary_title).id(title_id),
                                                    )
                                                    .child(scope_tag(item.scope, lang))
                                                    .when_some(
                                                        runtime_tag(item.runtime_status, lang),
                                                        |this, tag| this.child(tag),
                                                    )
                                                    .when(item.target_missing, |this| {
                                                        this.child(
                                                            Tag::danger()
                                                                .small()
                                                                .child(lang.target_missing_badge()),
                                                        )
                                                    })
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
                                            .when(show_sub_label, |this| {
                                                this.child(
                                                    Label::new(item.label.clone())
                                                        .id(sub_label_id)
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground),
                                                )
                                            })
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
                                    ),
                            )
                            .child(
                                h_flex()
                                    .flex_shrink_0()
                                    .items_center()
                                    .gap_2()
                                    .child(if is_pending {
                                        Tag::info().small().child(lang.toggling())
                                    } else if item.enabled {
                                        Tag::success().small().child(lang.enabled())
                                    } else {
                                        Tag::secondary().outline().small().child(lang.disabled())
                                    })
                                    .child(
                                        Button::new(reveal_id)
                                            .ghost()
                                            .small()
                                            .label(lang.reveal())
                                            .tooltip(lang.reveal_plist_tooltip())
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.reveal_path(path_for_reveal.clone(), cx);
                                            })),
                                    )
                                    .child(
                                        Button::new(inspect_id)
                                            .secondary()
                                            .small()
                                            .label(lang.inspect())
                                            .on_click(cx.listener(
                                                move |this, _, window, cx| {
                                                    this.inspect_item(
                                                        item_for_inspect.clone(),
                                                        window,
                                                        cx,
                                                    );
                                                },
                                            )),
                                    )
                                    .when(item.target_missing, |this| {
                                        this.child(
                                            Button::new(clean_id)
                                                .danger()
                                                .small()
                                                .label(lang.clean())
                                                .disabled(is_pending)
                                                .tooltip(
                                                    lang.clean_tooltip(item.scope.requires_admin()),
                                                )
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.confirm_clean_item(
                                                            item_for_clean.clone(),
                                                            window,
                                                            cx,
                                                        );
                                                    },
                                                )),
                                        )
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

            let bounds = Bounds::centered(None, size(px(980.), px(680.)), cx);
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
