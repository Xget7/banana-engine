use super::world::{LogEntry, MessageType};
use mlua::Table;
use std::collections::VecDeque;

const LIMIT: usize = 512;

#[derive(Debug, Clone)]
pub(crate) struct Row {
    pub(crate) entry: LogEntry,
    pub(crate) fields: Option<Table>,
}

#[derive(Debug, Clone)]
pub(crate) enum EventContext {
    Missing,
    Empty,
    Fields(Table),
}

#[derive(Debug)]
pub(crate) struct Message {
    pub(crate) kind: MessageType,
    pub(crate) text: String,
    pub(crate) context: EventContext,
}

#[derive(Debug, Default)]
pub(crate) struct LogHistory {
    shown: VecDeque<Row>,
    pending: VecDeque<Row>,
    undelivered: Vec<Message>,
    delivering: bool,
}

fn append(rows: &mut VecDeque<Row>, row: Row) {
    if rows.len() == LIMIT {
        rows.pop_front();
    }
    rows.push_back(row);
}

impl LogHistory {
    pub(crate) fn push(&mut self, entry: LogEntry, fields: Option<Table>) {
        if self.delivering {
            return;
        }
        append(&mut self.pending, Row { entry, fields });
    }

    pub(crate) fn announce(&mut self, kind: MessageType, text: String, context: EventContext) {
        if self.delivering {
            return;
        }
        self.undelivered.push(Message {
            kind,
            text,
            context,
        });
    }

    pub(crate) fn begin_delivery(&mut self) -> Vec<Message> {
        self.delivering = true;
        std::mem::take(&mut self.undelivered)
    }

    pub(crate) fn end_delivery(&mut self) {
        self.delivering = false;
        for row in self.pending.drain(..) {
            append(&mut self.shown, row);
        }
    }

    pub(crate) fn shown(&self) -> impl Iterator<Item = &Row> {
        self.shown.iter()
    }

    pub(crate) fn clear(&mut self) {
        self.shown.clear();
        self.pending.clear();
    }
}
