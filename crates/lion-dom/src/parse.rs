//! HTML parsing using html5ever.

use html5ever::driver::ParseOpts;
use html5ever::tendril::TendrilSink;
use html5ever::parse_document;
use html5ever::serialize::{Serialize, HtmlSerializer, TraversalScope};
use markup5ever_rcdom::{RcDom, SerializableHandle};

use crate::tree::{Document, Node};

/// Parse HTML string into a Document.
pub fn parse_html(html: &str) -> Result<Document, String> {
    let opts = ParseOpts::default();
    let dom = parse_document(RcDom::default(), opts)
        .from_utf8()
        .read_from(&mut html.as_bytes())
        .map_err(|e| format!("parse error: {e}"))?;
    let document = Document::new(Node::new(dom.document));
    Ok(document)
}

/// Serialize a document back to HTML (for debugging).
pub fn serialize_html(document: &Document) -> String {
    let mut out = Vec::new();
    let mut serializer = HtmlSerializer::new(&mut out, Default::default());
    // Find the html element (first child of document)
    let html_children = document.root.children();
    if let Some(html_elem) = html_children.iter().find(|n| n.name() == "html") {
        SerializableHandle::from(html_elem.handle().clone())
            .serialize(&mut serializer, TraversalScope::IncludeNode)
            .expect("serialize");
    }
    String::from_utf8_lossy(&out).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_simple() {
        let html = "<html><body><h1>Test</h1></body></html>";
        let doc = parse_html(html).expect("parse");
        let serialized = serialize_html(&doc);
        assert!(serialized.contains("<h1>Test</h1>"));
    }

    #[test]
    fn handles_entities() {
        let html = "<p>&amp; &lt; &gt;</p>";
        let doc = parse_html(html).expect("parse");
        let text = doc.root.find(&|n| n.is_text()).expect("text");
        assert_eq!(text.text_content(), Some("& < >".into()));
    }
}