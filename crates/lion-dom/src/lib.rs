//! Lion DOM — HTML5 parser and DOM tree.
//!
//! Uses `html5ever` for spec-compliant parsing, then exposes a simpler
//! tree API for the layout engine.

#![forbid(unsafe_code)]

pub mod tree;
pub mod parse;
pub mod style_attr;

pub use tree::{Node, ElementData, Document};
pub use parse::parse_html;
pub use style_attr::{parse_style_attribute, StyleDecls, FontSize, FontStyle, TextAlign, Display, FlexDirection, JustifyContent, AlignItems, Spacing, Border, BorderStyle, Dimension, Position, Overflow, WhiteSpace, TextOverflow};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_document() {
        let html = r#"<html><body><h1>Hello</h1></body></html>"#;
        let doc = parse_html(html).expect("parse ok");
        // Root is Document, html is first child
        let html_children = doc.root.children();
        let html_elem = html_children.iter().find(|n| n.name() == "html").expect("html exists");
        assert_eq!(html_elem.name(), "html");
    }

    #[test]
    fn parses_style_attributes() {
        let html = r#"<div style="color: amber-400; font-size: text-xl;"></div>"#;
        let doc = parse_html(html).expect("parse ok");
        // Parser creates html -> body -> div
        let html_children = doc.root.children();
        let html_elem = html_children.iter().find(|n| n.name() == "html").expect("html exists");
        let body_children = html_elem.children();
        let body = body_children.iter().find(|n| n.name() == "body").expect("body exists");
        let div_children = body.children();
        let div = div_children.iter().find(|n| n.name() == "div").expect("div exists");
        let style = div.get_attribute("style").expect("style attr");
        assert!(style.contains("amber-400"));
        assert!(style.contains("text-xl"));
    }
}