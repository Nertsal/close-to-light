use super::*;

pub struct EditorClipboard {
    data: Option<EditorClipboardItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum EditorClipboardItem {
    Events {
        time: Time,
        events: Vec<ClipboardEvent<TimedEvent>>,
        timing: Vec<ClipboardEvent<TimingPoint>>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClipboardEvent<E> {
    pub event: E,
    pub beat_aligned: bool,
    pub beat_offset: FloatTime,
}

impl Default for EditorClipboard {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorClipboard {
    pub fn new() -> Self {
        Self { data: None }
    }

    pub fn clear(&mut self) {
        self.data = None;
    }

    pub fn copy(&mut self, item: EditorClipboardItem) {
        self.data = Some(item);
    }

    pub fn paste(&mut self) -> Option<EditorClipboardItem> {
        self.data.clone()
    }

    pub fn get(&self) -> &Option<EditorClipboardItem> {
        &self.data
    }
}
