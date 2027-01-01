//! Imports use a short-lived panel. Changing provider or leaving the panel
//! drops the credential input and invalidates any outstanding preview.
use super::*;
use crate::i18n::tr;
use fitbox_core::{
    connectors::{preview_archive, preview_remote, ImportError, ImportPreview},
    CloudProvider,
};
use gpui_kit::component::Disableable as _;

pub(super) struct CloudPanel {
    provider: CloudProvider,
    id: Entity<InputState>,
    secret: Entity<InputState>,
    preview: Option<Arc<ImportPreview>>,
    saved: HashSet<usize>,
    busy: bool,
    error: Option<ImportError>,
}

impl AppView {
    pub(super) fn cloud_button(&self, id: &'static str, cx: &mut Context<Self>) -> Button {
        Button::new(id)
            .small()
            .outline()
            .label(tr(
                self.language,
                "从平台或导出包导入",
                "Import from platform or archive",
            ))
            .on_click(
                cx.listener(|this, _, window, cx| {
                    this.open_cloud(CloudProvider::Strava, window, cx)
                }),
            )
    }

    fn open_cloud(&mut self, provider: CloudProvider, window: &mut Window, cx: &mut Context<Self>) {
        self.export = None;
        self.cloud = Some(CloudPanel {
            provider,
            id: cx.new(|cx| InputState::new(window, cx)),
            secret: cx.new(|cx| InputState::new(window, cx).masked(true)),
            preview: None,
            saved: HashSet::new(),
            busy: false,
            error: None,
        });
        cx.notify();
    }

    fn preview_cloud(&mut self, local: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.cloud.as_mut().filter(|p| !p.busy) else {
            return;
        };
        let provider = panel.provider;
        let request = panel.id.entity_id();
        let auth = (!local).then(|| (panel.id.read(cx).value(), panel.secret.read(cx).value()));
        // Discard the editor as well as its undo history.
        panel.secret = cx.new(|cx| InputState::new(window, cx).masked(true));
        panel.busy = true;
        panel.error = None;
        let lang = self.language;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    if let Some((id, token)) = auth {
                        Some(preview_remote(provider, &id, &token))
                    } else {
                        let path = rfd::FileDialog::new()
                            .set_title(tr(lang, "打开平台导出包", "Open platform export"))
                            .add_filter("FIT / FIT.GZ / ZIP", &["fit", "gz", "zip"])
                            .pick_file()?;
                        Some(preview_archive(provider, &path))
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                if let Some(panel) = this.cloud.as_mut().filter(|p| p.id.entity_id() == request) {
                    panel.busy = false;
                    match outcome {
                        None => (),
                        Some(Err(error)) => panel.error = Some(error),
                        Some(Ok(items)) => panel.preview = Some(Arc::new(items)),
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn save_import(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(panel) = self.cloud.as_mut().filter(|p| !p.busy) else {
            return;
        };
        let Some(preview) = panel.preview.clone() else {
            return;
        };
        let Some(library) = self.library_path.clone() else {
            panel.error = Some(ImportError::Storage);
            cx.notify();
            return;
        };
        let request = panel.id.entity_id();
        panel.busy = true;
        panel.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let directory = library.with_file_name("imports");
            let result = cx
                .background_executor()
                .spawn(async move { preview.items[index].save(&directory) })
                .await;
            this.update(cx, |this, cx| {
                let result = result.and_then(|(path, activity)| {
                    let mut next = this.library_index.clone();
                    fitbox_core::upsert_activity(&mut next, &path, &activity);
                    fitbox_core::save_library(&next, &library).map_err(|_| ImportError::Storage)?;
                    this.library_index = next;
                    Ok(activity)
                });
                let Some(panel) = this.cloud.as_mut().filter(|p| p.id.entity_id() == request)
                else {
                    if let Err(e) = result {
                        this.error = Some(error_label(this.language, &e));
                    }
                    cx.notify();
                    return;
                };
                panel.busy = false;
                match result {
                    Err(e) => panel.error = Some(e),
                    Ok(activity) => {
                        panel.saved.insert(index);
                        let more = panel
                            .preview
                            .as_ref()
                            .is_some_and(|p| p.items.len() > panel.saved.len());
                        let resume = this.cloud.take().filter(|_| more);
                        if let Some(i) = this
                            .sessions
                            .iter()
                            .position(|s| s.activity.file_name == activity.file_name)
                        {
                            this.select(i, cx);
                        } else {
                            this.push_activity(activity, cx);
                        }
                        this.cloud = resume;
                        this.tab = Tab::Overview;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

fn error_label(lang: Language, error: &ImportError) -> String {
    if lang == Language::English {
        return error.to_string();
    }
    match error {
        ImportError::InvalidInput => "请检查活动 ID 和访问令牌或 API Key。",
        ImportError::Unauthorized => "授权失败，请检查凭据、有效期和活动读取权限。",
        ImportError::NotFound => "未找到活动，或当前账号无法读取。",
        ImportError::RateLimited => "已达到平台请求上限，请稍后再试。",
        ImportError::Network => "平台暂时不可用，可改用本地导出包。",
        ImportError::NoActivity => "没有可读取的活动。请使用包含有效 FIT 记录的原始导出包。",
        ImportError::InvalidData => "文件损坏、格式不支持或数据流不一致。",
        ImportError::TooLarge => "超过导入上限。单项 32 MiB，压缩包与解压总量各 128 MiB。",
        ImportError::Storage => "文件或活动库读写失败，请检查权限和剩余空间。",
    }
    .into()
}

impl CloudPanel {
    pub(super) fn render(
        &self,
        lang: Language,
        offset: i32,
        cx: &mut Context<AppView>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let note = |text: &'static str| div().text_sm().text_color(muted).child(text);
        let mut tabs = h_flex().items_center().gap_2().flex_wrap();
        for connector in fitbox_core::available_connectors() {
            let p = connector.provider;
            let btn = Button::new(p.code()).label(p.label()).small();
            tabs = tabs.child(
                if p == self.provider {
                    btn.primary()
                } else {
                    btn.outline()
                }
                .on_click(cx.listener(move |this, _, window, cx| this.open_cloud(p, window, cx))),
            );
        }
        let mut panel = v_flex().id("import-platform").flex_1().min_h_0().overflow_y_scroll().gap_4().p_4()
            .child(h_flex().w_full().justify_between().items_center()
                .child(div().text_lg().font_semibold().child(tr(lang,"导入活动","Import activity")))
                .child(Button::new("close-import").small().outline().label(tr(lang,"返回","Back"))
                    .on_click(cx.listener(|this,_,_,cx| {this.cloud=None;cx.notify();}))))
            .child(tabs)
            .child(note(tr(lang,"默认离线。确认后仅在本机保存活动，可能包含时间和 GPS。不会上传文件或保存访问凭据。",
                "Offline by default. Confirm to save locally, including timestamps and GPS if present. No uploads or saved credentials.")));
        if let Some(preview) = &self.preview {
            let count = preview.items.len();
            let skipped = preview.skipped;
            let summary = if lang == Language::Chinese {
                format!("{count} 项活动 · 跳过 {skipped} 项无效或重复记录")
            } else {
                format!("{count} activities · {skipped} invalid or duplicate entries skipped")
            };
            panel = panel.child(div().text_sm().font_semibold().child(summary));
            for (i, item) in preview.items.iter().enumerate() {
                let date = item
                    .start
                    .map(|t| format::datetime(t, offset))
                    .unwrap_or_else(|| "--".into());
                let sport = if item.sessions > 1 {
                    tr(lang, "多运动", "Multisport")
                } else {
                    i18n::sport_label(lang, item.sport)
                };
                let kind = if item.is_stream() {
                    tr(lang, "Strava 数据流", "Strava streams")
                } else {
                    "FIT"
                };
                let gps = if item.gps { " · GPS" } else { "" };
                let detail = format!(
                    "{date} · {sport} · {kind} · {} {}{gps}",
                    item.records,
                    tr(lang, "条记录", "records")
                );
                let saved = self.saved.contains(&i);
                panel = panel.child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .p_3()
                        .rounded_md()
                        .bg(cx.theme().tab_bar)
                        .child(div().text_sm().child(detail))
                        .child(
                            Button::new(("confirm-import", i))
                                .small()
                                .primary()
                                .disabled(self.busy || saved)
                                .label(if saved {
                                    tr(lang, "已导入", "Imported")
                                } else {
                                    tr(lang, "确认导入", "Confirm import")
                                })
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.save_import(i, cx)),
                                ),
                        ),
                );
            }
        } else {
            let (id, secret, help) = match self.provider {
                CloudProvider::GarminConnect => (tr(lang,"活动文件 ID","Activity file ID"),tr(lang,"访问令牌","Access token"),
                    tr(lang,"需要 Garmin 开发者计划授权及 activityFile 的文件 ID。个人用户可直接打开原始导出包。",
                        "Requires Garmin developer access and the activityFile ID. Personal users can open an original export.")),
                CloudProvider::IntervalsIcu => (tr(lang,"活动 ID（如 i123）","Activity ID (e.g. i123)"),"API Key",
                    tr(lang,"使用个人 API Key 读取原始 FIT。","Use a personal API key to read the original FIT.")),
                CloudProvider::Strava => (tr(lang,"活动 ID","Activity ID"),tr(lang,"访问令牌","Access token"),
                    tr(lang,"使用有活动读取权限的令牌读取 Strava 数据流。需要原始 FIT 时，请打开平台导出包。",
                        "Use an access token with activity read permission for Strava streams. Open a platform export for the original FIT.")),
            };
            panel = panel
                .child(
                    v_flex()
                        .gap_2()
                        .p_4()
                        .rounded_md()
                        .bg(cx.theme().tab_bar)
                        .child(
                            h_flex()
                                .gap_3()
                                .items_center()
                                .child(
                                    Button::new("archive-open")
                                        .small()
                                        .primary()
                                        .disabled(self.busy)
                                        .label(tr(lang, "打开本地导出包", "Open local export"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.preview_cloud(true, window, cx)
                                        })),
                                )
                                .child(note("FIT  /  FIT.GZ  /  ZIP")),
                        ),
                )
                .child(
                    v_flex()
                        .gap_3()
                        .p_4()
                        .rounded_md()
                        .bg(cx.theme().tab_bar)
                        .child(div().font_semibold().child(tr(
                            lang,
                            "在线读取单次活动",
                            "Read one activity online",
                        )))
                        .child(note(help))
                        .child(
                            h_flex()
                                .gap_3()
                                .items_end()
                                .child(
                                    v_flex().gap_1().flex_1().min_w_0().child(note(id)).child(
                                        Input::new(&self.id)
                                            .aria_label(id)
                                            .disabled(self.busy)
                                            .w_full(),
                                    ),
                                )
                                .child(
                                    v_flex()
                                        .gap_1()
                                        .flex_1()
                                        .min_w_0()
                                        .child(note(secret))
                                        .child(
                                            Input::new(&self.secret)
                                                .aria_label(secret)
                                                .disabled(self.busy)
                                                .w_full(),
                                        ),
                                )
                                .child(
                                    Button::new("remote-preview")
                                        .outline()
                                        .disabled(self.busy)
                                        .label(tr(lang, "读取预览", "Fetch preview"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.preview_cloud(false, window, cx)
                                        })),
                                ),
                        ),
                );
        }
        if self.busy {
            panel = panel.child(note(tr(lang, "处理中…", "Working…")));
        }
        if let Some(err) = &self.error {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(theme::hex(theme::HEART_RATE))
                    .child(error_label(lang, err)),
            );
        }
        panel.into_any_element()
    }
}
