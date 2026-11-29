//! An image the user pasted into a composer, which goes to the assistant with their message: as
//! Claude Code's content block or Codex's input item, each the image's own bytes, never a path
//! the assistant would read itself.

use std::sync::Arc;

use base64::Engine;
use serde_json::{Value, json};

/// The kinds every road takes in (`Caps::images_in`), as each assistant's API lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Png,
    Jpeg,
    Gif,
    Webp,
}

impl Kind {
    pub fn mime(self) -> &'static str {
        match self {
            Kind::Png => "image/png",
            Kind::Jpeg => "image/jpeg",
            Kind::Gif => "image/gif",
            Kind::Webp => "image/webp",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    pub kind: Kind,
    pub bytes: Arc<[u8]>,
    /// Its file's name where it came as a copied file, which its chip says; never sent.
    pub name: Option<String>,
}

/// Its kind and size, never its bytes, as an action that carries it may reach a log.
impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} of {} bytes", self.kind, self.bytes.len())
    }
}

impl Picture {
    fn data(&self) -> String {
        base64::engine::general_purpose::STANDARD.encode(&self.bytes)
    }

    /// Claude Code's stream-json takes the Messages API's image block.
    pub fn claude_block(&self) -> Value {
        json!({
            "type": "image",
            "source": { "type": "base64", "media_type": self.kind.mime(), "data": self.data() },
        })
    }

    /// Codex's app-server takes an image input item by URL, here a data URL of its bytes.
    pub fn codex_item(&self) -> Value {
        json!({ "type": "image", "url": format!("data:{};base64,{}", self.kind.mime(), self.data()) })
    }
}

/// A message's content for Claude Code: its words alone, or its words then its images.
pub fn claude_content(text: &str, pictures: &[Picture]) -> Value {
    if pictures.is_empty() {
        return json!(text);
    }
    // An empty text block is refused, so a message of images alone has none.
    let mut blocks: Vec<Value> = (!text.is_empty())
        .then(|| json!({ "type": "text", "text": text }))
        .into_iter()
        .collect();
    blocks.extend(pictures.iter().map(Picture::claude_block));
    Value::Array(blocks)
}

/// A message's input for Codex: its words, then its images.
pub fn codex_input(text: &str, pictures: &[Picture]) -> Value {
    let mut items: Vec<Value> = (!text.is_empty() || pictures.is_empty())
        .then(|| json!({ "type": "text", "text": text }))
        .into_iter()
        .collect();
    items.extend(pictures.iter().map(Picture::codex_item));
    Value::Array(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Claude Code's message is its words alone without images, else its words' block and each
    /// image's, the words left out where there are none, as an empty block is refused.
    #[test]
    fn a_claude_message_carries_its_images_as_blocks() {
        let png = Picture {
            kind: Kind::Png,
            bytes: Arc::from(&b"png"[..]),
            name: None,
        };
        assert_eq!(claude_content("Hi", &[]), json!("Hi"));
        let image = json!({
            "type": "image",
            "source": { "type": "base64", "media_type": "image/png", "data": "cG5n" },
        });
        assert_eq!(
            claude_content("What is this", std::slice::from_ref(&png)),
            json!([{ "type": "text", "text": "What is this" }, image])
        );
        assert_eq!(claude_content("", &[png.clone()]), json!([image]));
        assert_eq!(format!("{png:?}"), "Png of 3 bytes", "never its bytes");
    }
}
