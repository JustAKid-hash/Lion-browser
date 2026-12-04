//! Style cascade for the DOM tree.

use lion_dom::tree::Node;
use crate::computed::{ComputedStyle, StyleResolver};

/// Cascades styles through the DOM tree, returning a map of node handles to computed styles.
pub fn cascade_styles(root: &Node) -> Vec<(Node, ComputedStyle)> {
    let resolver = StyleResolver::new(16.0);
    let mut results = Vec::new();
    cascade_node(root, None, &resolver, &mut results);
    results
}

fn cascade_node(node: &Node, parent_style: Option<&ComputedStyle>, resolver: &StyleResolver, results: &mut Vec<(Node, ComputedStyle)>) {
    let style = resolver.resolve(node, parent_style);
    results.push((node.clone(), style.clone()));
    for child in node.children() {
        cascade_node(&child, Some(&style), resolver, results);
    }
}

/// Get computed style for a specific node (looks up in cascade results).
pub fn get_style<'a>(node: &Node, cascade: &'a [(Node, ComputedStyle)]) -> Option<&'a ComputedStyle> {
    cascade.iter().find(|(n, _)| std::ptr::eq(n.handle().as_ref(), node.handle().as_ref())).map(|(_, s)| s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lion_dom::parse::parse_html;

    #[test]
    fn cascades_through_tree() {
        let html = r#"
            <div style="color: amber-400; font-size: text-xl;">
                <span style="font-weight: bold;">Child</span>
            </div>
        "#;
        let doc = parse_html(html).expect("parse");
        let cascade = cascade_styles(&doc.root);
        assert!(!cascade.is_empty());

        // Root div should have amber color
        let div_style = cascade.iter().find(|(n, _)| n.name() == "div").map(|(_, s)| s).expect("div style");
        assert!(div_style.color.is_some());

        // Span should inherit color
        let span_style = cascade.iter().find(|(n, _)| n.name() == "span").map(|(_, s)| s).expect("span style");
        assert_eq!(span_style.color, div_style.color);
        assert_eq!(span_style.font_weight, 700); // explicitly set
    }
}