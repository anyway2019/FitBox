//! Raw message table for the data tab.

use fitbox_core::model::Activity;
use gpui_kit::component::table::{Column, ColumnSort, TableDelegate, TableState};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use crate::i18n::{self, Language};

/// One field of one message, flattened for display.
pub struct RawRow {
    pub message: usize,
    pub kind: String,
    pub field: String,
    pub value: String,
}

/// Table delegate over every field of every message in a file.
pub struct RawDelegate {
    rows: Vec<RawRow>,
    columns: Vec<Column>,
    sort_column: usize,
    sort_order: ColumnSort,
}

impl RawDelegate {
    pub fn new(activity: &Activity, language: Language) -> RawDelegate {
        let mut rows = Vec::new();
        for (message, raw) in activity.raw_messages.iter().enumerate() {
            for (field, value) in &raw.fields {
                rows.push(RawRow {
                    message,
                    kind: raw.kind.clone(),
                    field: field.clone(),
                    value: value.clone(),
                });
            }
        }
        RawDelegate {
            rows,
            columns: vec![
                Column::new("message", "#").width(70.).sortable(),
                Column::new("kind", i18n::tr(language, "消息类型", "Message type"))
                    .width(150.)
                    .sortable(),
                Column::new("field", i18n::tr(language, "字段", "Field"))
                    .width(220.)
                    .sortable(),
                Column::new("value", i18n::tr(language, "值", "Value"))
                    .width(380.)
                    .sortable(),
            ],
            sort_column: 0,
            sort_order: ColumnSort::Ascending,
        }
    }
}

impl TableDelegate for RawDelegate {
    fn columns_count(&self, _cx: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _cx: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _cx: &App) -> Column {
        self.columns[col_ix].clone()
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(row) = self.rows.get(row_ix) else {
            return div().into_any_element();
        };
        let text = match col_ix {
            0 => row.message.to_string(),
            1 => row.kind.clone(),
            2 => row.field.clone(),
            _ => row.value.clone(),
        };
        div()
            .text_xs()
            .text_color(if col_ix == 2 {
                cx.theme().muted_foreground
            } else {
                cx.theme().foreground
            })
            .truncate()
            .child(text)
            .into_any_element()
    }

    fn perform_sort(
        &mut self,
        col_ix: usize,
        sort: ColumnSort,
        _window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) {
        self.sort_column = col_ix;
        self.sort_order = sort;
        let descending = matches!(sort, ColumnSort::Descending);
        match col_ix {
            0 => self.rows.sort_by_key(|row| row.message),
            1 => self.rows.sort_by(|a, b| a.kind.cmp(&b.kind)),
            2 => self.rows.sort_by(|a, b| a.field.cmp(&b.field)),
            _ => self.rows.sort_by(|a, b| a.value.cmp(&b.value)),
        }
        if descending {
            self.rows.reverse();
        }
    }
}
