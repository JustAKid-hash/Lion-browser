//! DOM tree representation.

use std::cell::RefCell;
use std::rc::Rc;

use markup5ever_rcdom::{Handle, NodeData as RcdomNodeData};
use selectors::attr::CaseSensitivity;

/// A DOM node with a simplified API over the rcdom handle.
#[derive(Clone, Debug)]
pub struct Node {
    handle: Handle,
}

impl Node {
    pub fn new(handle: Handle) -> Self {
        Self { handle }
    }

    /// Get the underlying rcdom handle.
    pub fn handle(&self) -> &Handle {
        &self.handle
    }

    /// Get the node's name (tag name for elements).
    pub fn name(&self) -> String {
        match &self.handle.data {
            RcdomNodeData::Element { name, .. } => name.local.to_string(),
            RcdomNodeData::Document => "document".into(),
            RcdomNodeData::Text { contents } => format!("#text:{}", contents.borrow().chars().take(20).collect::<String>()),
            RcdomNodeData::Comment { contents } => format!("#comment:{}", contents.chars().take(20).collect::<String>()),
            other => format!("{:?}", other),
        }
    }

    /// Get an attribute value.
    pub fn get_attribute(&self, name: &str) -> Option<String> {
        match &self.handle.data {
            RcdomNodeData::Element { attrs, .. } => {
                let attrs_ref = attrs.borrow();
                attrs_ref.iter().find(|a| a.name.local.to_string() == name).map(|a| a.value.to_string())
            }
            _ => None,
        }
    }

    /// Get all attributes as a vector of (name, value).
    pub fn attributes(&self) -> Vec<(String, String)> {
        match &self.handle.data {
            RcdomNodeData::Element { attrs, .. } => attrs
                .borrow()
                .iter()
                .map(|a| (a.name.local.to_string(), a.value.to_string()))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Get child nodes.
    pub fn children(&self) -> Vec<Node> {
        self.handle
            .children
            .borrow()
            .iter()
            .cloned()
            .map(Node::new)
            .collect()
    }

    /// Get the parent node.
    pub fn parent(&self) -> Option<Node> {
        let parent = self.handle.parent.take();
        self.handle.parent.set(parent.clone());
        parent?.upgrade().map(Node::new)
    }

    /// Get text content (for text nodes).
    pub fn text_content(&self) -> Option<String> {
        match &self.handle.data {
            RcdomNodeData::Text { contents } => Some(contents.borrow().to_string()),
            _ => None,
        }
    }

    /// Find first descendant matching a predicate.
    pub fn find(&self, f: &dyn Fn(&Node) -> bool) -> Option<Node> {
        if f(self) {
            return Some(self.clone());
        }
        for child in self.children() {
            if let Some(found) = child.find(f) {
                return Some(found);
            }
        }
        None
    }

    /// Find all descendants matching a predicate.
    pub fn find_all(&self, f: &dyn Fn(&Node) -> bool) -> Vec<Node> {
        let mut results = Vec::new();
        if f(self) {
            results.push(self.clone());
        }
        for child in self.children() {
            results.extend(child.find_all(f));
        }
        results
    }

    /// Find elements by tag name.
    pub fn elements_by_tag(&self, tag: &str) -> Vec<Node> {
        self.find_all(&|n| n.name() == tag)
    }

    /// Find element by ID.
    pub fn element_by_id(&self, id: &str) -> Option<Node> {
        self.find(&|n| n.get_attribute("id").as_deref() == Some(id))
    }

    /// Check if this is an element node.
    pub fn is_element(&self) -> bool {
        matches!(self.handle.data, RcdomNodeData::Element { .. })
    }

    /// Check if this is a text node.
    pub fn is_text(&self) -> bool {
        matches!(self.handle.data, RcdomNodeData::Text { .. })
    }
}

/// Document wrapper.
#[derive(Clone, Debug)]
pub struct Document {
    pub root: Node,
}

impl Document {
    pub fn new(root: Node) -> Self {
        Self { root }
    }
}

/// Element-specific data extracted from a node.
#[derive(Clone, Debug)]
pub struct ElementData {
    pub tag: String,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub attributes: Vec<(String, String)>,
    pub style: Option<String>,
}

impl ElementData {
    pub fn from_node(node: &Node) -> Option<Self> {
        if !node.is_element() {
            return None;
        }
        let attrs = node.attributes();
        let id = node.get_attribute("id");
        let classes = node
            .get_attribute("class")
            .map(|c| c.split_whitespace().map(String::from).collect())
            .unwrap_or_default();
        let style = node.get_attribute("style");
        Some(Self {
            tag: node.name(),
            id,
            classes,
            attributes: attrs,
            style,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_html;

    #[test]
    fn node_name_and_attributes() {
        let html = r#"<div id="main" class="container" style="color: red;"></div>"#;
        let doc = parse_html(html).expect("parse ok");
        let div = doc.root.find(&|n| n.name() == "div").expect("div found");
        let elem = ElementData::from_node(&div).expect("element data");
        assert_eq!(elem.tag, "div");
        assert_eq!(elem.id, Some("main".into()));
        assert_eq!(elem.classes, vec!["container"]);
        assert_eq!(elem.style, Some("color: red;".into()));
    }

    #[test]
    fn text_node_content() {
        let html = r#"<p>Hello world</p>"#;
        let doc = parse_html(html).expect("parse ok");
        let text = doc.root.find(&|n| n.is_text()).expect("text node");
        assert_eq!(text.text_content(), Some("Hello world".into()));
    }
}