use super::*;

use ctl_assets::CustomTheme;

#[derive(Clone)]
pub struct Clipboard {
    #[cfg(not(target_arch = "wasm32"))]
    inner: Option<Rc<RefCell<arboard::Clipboard>>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClipboardItem {
    Raw(String),
    CustomTheme(CustomTheme),
}

const VERSION: usize = 0;

impl Display for ClipboardItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", VERSION)?;
        match self {
            ClipboardItem::Raw(text) => write!(f, "{}", text),
            ClipboardItem::CustomTheme(theme) => {
                write!(f, "T")?;
                write!(f, "{}", theme.name)?;
                let p = theme.palette;
                for mut color in [p.dark, p.light, p.danger, p.highlight] {
                    color.a = 1.0;
                    write!(f, "{color}")?;
                }
                Ok(())
            }
        }
    }
}

#[derive(thiserror::Error, Debug)]
pub enum ClipboardItemParseError {
    #[error("Not a valid ctl clipboard item format")]
    Invalid,
}

impl std::str::FromStr for ClipboardItem {
    type Err = ClipboardItemParseError;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        let (v, s) = s
            .split_at_checked(1)
            .ok_or(ClipboardItemParseError::Invalid)?;

        assert_eq!(VERSION, 0);
        if v != "0" {
            return Err(ClipboardItemParseError::Invalid);
        }

        let (ty, s) = s
            .split_at_checked(1)
            .ok_or(ClipboardItemParseError::Invalid)?;

        match ty {
            "T" => {
                // custom Theme
                let (name, mut s) = s.split_once('#').ok_or(ClipboardItemParseError::Invalid)?;
                let mut palette = ctl_assets::Theme::default();
                for color in [
                    &mut palette.dark,
                    &mut palette.light,
                    &mut palette.danger,
                    &mut palette.highlight,
                ] {
                    let (c, ns) = match s.split_once('#') {
                        Some(v) => v,
                        None => (s, ""),
                    };
                    let c = format!("#{}", c); // TODO: avoid this allocation by doing proper slicing
                    *color =
                        Rgba::try_from(c.as_str()).map_err(|_| ClipboardItemParseError::Invalid)?;
                    s = ns;
                }
                Ok(ClipboardItem::CustomTheme(CustomTheme {
                    name: name.into(),
                    palette,
                }))
            }
            _ => Err(ClipboardItemParseError::Invalid),
        }
    }
}

impl Default for Clipboard {
    fn default() -> Self {
        Self::new()
    }
}

impl Clipboard {
    pub fn new() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let clipboard = match arboard::Clipboard::new() {
            Ok(c) => Some(c),
            Err(err) => {
                log::error!("Could not connect to OS clipboard: {:?}", err);
                None
            }
        };
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            inner: clipboard.map(|c| Rc::new(RefCell::new(c))),
        }
    }

    pub fn set(&self, item: ClipboardItem) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(clipboard) = self.inner.as_ref() else {
                return;
            };
            let mut clipboard = clipboard.borrow_mut();

            let text = item.to_string();
            log::debug!("Set clipboard to: {}", text);
            if let Err(err) = clipboard.set_text(text) {
                log::error!("Failed to set clipboard content: {:?}", err);
            }
        }
    }

    pub fn get(&self) -> Option<ClipboardItem> {
        #[cfg(target_arch = "wasm32")]
        {
            None
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let clipboard = self.inner.as_ref()?;
            let mut clipboard = clipboard.borrow_mut();
            let text = clipboard.get_text().ok()?;
            let item = text
                .parse::<ClipboardItem>()
                .unwrap_or(ClipboardItem::Raw(text));
            log::debug!("Retrieved from clipboard: {:?}", item);
            Some(item)
        }
    }
}

#[test]
fn test_clipboard_theme_ser_de() -> Result<()> {
    let theme = CustomTheme {
        name: "Custom".into(),
        palette: ctl_assets::Theme::default(),
    };
    let item = ClipboardItem::CustomTheme(theme);
    let text = item.to_string();
    println!("{}", text);
    let parsed = text.parse::<ClipboardItem>()?;
    assert_eq!(item, parsed);
    Ok(())
}
