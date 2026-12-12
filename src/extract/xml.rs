use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use super::ExtractError;

/// A lightweight, owned XML element tree parsed from an OOXML part.
#[derive(Debug, Clone)]
pub(super) struct XmlElement {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<XmlNode>,
}

#[derive(Debug, Clone)]
pub(super) enum XmlNode {
    Element(XmlElement),
    Text(String),
}

impl XmlElement {
    pub(super) fn parse(part: &str, xml: &str) -> Result<Self, ExtractError> {
        let mut reader = Reader::from_str(xml);
        reader.config_mut().trim_text(false);
        let mut stack: Vec<XmlElement> = Vec::new();
        let mut root: Option<XmlElement> = None;

        loop {
            match reader.read_event() {
                Ok(Event::Start(start)) => {
                    let elem = Self::from_start(part, &start)?;
                    stack.push(elem);
                }
                Ok(Event::Empty(start)) => {
                    let elem = Self::from_start(part, &start)?;
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(XmlNode::Element(elem));
                    } else if root.is_none() {
                        root = Some(elem);
                    }
                }
                Ok(Event::End(_)) => {
                    let Some(finished) = stack.pop() else {
                        return Err(ExtractError::MalformedXml {
                            part: part.to_owned(),
                            detail: "unexpected closing XML tag".to_owned(),
                        });
                    };
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(XmlNode::Element(finished));
                    } else {
                        root = Some(finished);
                    }
                }
                Ok(Event::Text(text)) => {
                    if let Some(parent) = stack.last_mut() {
                        let unescaped =
                            quick_xml::escape::unescape(text.as_ref()).map_err(|err| {
                                ExtractError::MalformedXml {
                                    part: part.to_owned(),
                                    detail: err.to_string(),
                                }
                            })?;
                        parent.children.push(XmlNode::Text(unescaped.into_owned()));
                    }
                }
                Ok(Event::CData(cdata)) => {
                    if let Some(parent) = stack.last_mut() {
                        parent
                            .children
                            .push(XmlNode::Text(cdata.as_ref().to_owned()));
                    }
                }
                Ok(Event::GeneralRef(entity)) => {
                    if let Some(parent) = stack.last_mut() {
                        let resolved = entity
                            .resolve_char_ref()
                            .ok()
                            .flatten()
                            .map(|ch| ch.to_string())
                            .or_else(|| {
                                quick_xml::escape::resolve_xml_entity(entity.as_ref())
                                    .map(str::to_owned)
                            });
                        if let Some(text) = resolved {
                            parent.children.push(XmlNode::Text(text));
                        }
                    }
                }
                Ok(Event::Eof) => break,
                Ok(Event::Decl(_) | Event::Comment(_) | Event::PI(_) | Event::DocType(_)) => {}
                Err(err) => {
                    return Err(ExtractError::MalformedXml {
                        part: part.to_owned(),
                        detail: err.to_string(),
                    });
                }
            }
        }

        root.ok_or_else(|| ExtractError::MalformedXml {
            part: part.to_owned(),
            detail: "XML document has no root element".to_owned(),
        })
    }

    fn from_start(part: &str, start: &BytesStart<'_>) -> Result<Self, ExtractError> {
        let name = start.name().as_ref().to_owned();
        let mut attrs = Vec::new();
        for attr in start.attributes() {
            let attr = attr.map_err(|err| ExtractError::MalformedXml {
                part: part.to_owned(),
                detail: err.to_string(),
            })?;
            let key = attr.key.as_ref().to_owned();
            let value = attr
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|err| ExtractError::MalformedXml {
                    part: part.to_owned(),
                    detail: err.to_string(),
                })?
                .into_owned();
            attrs.push((key, value));
        }
        Ok(Self {
            name,
            attrs,
            children: Vec::new(),
        })
    }

    pub(super) fn local_name(&self) -> &str {
        self.name
            .rsplit_once(':')
            .map_or(self.name.as_str(), |(_, local)| local)
    }

    pub(super) fn children(&self) -> &[XmlNode] {
        &self.children
    }

    pub(super) fn child_elements(&self) -> impl Iterator<Item = &XmlElement> {
        self.children.iter().filter_map(|node| match node {
            XmlNode::Element(elem) => Some(elem),
            XmlNode::Text(_) => None,
        })
    }

    pub(super) fn child(&self, local: &str) -> Option<&XmlElement> {
        self.child_elements()
            .find(|elem| elem.local_name() == local)
    }

    pub(super) fn children_named<'a>(
        &'a self,
        local: &'a str,
    ) -> impl Iterator<Item = &'a XmlElement> {
        self.child_elements()
            .filter(move |elem| elem.local_name() == local)
    }

    pub(super) fn attr(&self, local: &str) -> Option<&str> {
        self.attrs.iter().find_map(|(key, value)| {
            let key_local = key.rsplit_once(':').map_or(key.as_str(), |(_, l)| l);
            (key_local == local).then_some(value.as_str())
        })
    }

    pub(super) fn val_attr(&self) -> Option<&str> {
        self.attr("val")
    }

    pub(super) fn i32_attr(&self, local: &str) -> Option<i32> {
        self.attr(local)?.trim().parse::<i32>().ok()
    }

    pub(super) fn u32_attr(&self, local: &str) -> Option<u32> {
        self.attr(local)?.trim().parse::<u32>().ok()
    }

    pub(super) fn u16_attr(&self, local: &str) -> Option<u16> {
        self.attr(local)?.trim().parse::<u16>().ok()
    }

    /// Parses an OOXML `CT_OnOff` element (`<w:b/>` -> true, `w:val="0"|"false"|"off"` -> false).
    pub(super) fn on_off(&self) -> bool {
        match self.val_attr().map(str::trim) {
            None => true,
            Some(v) => !matches!(v.to_ascii_lowercase().as_str(), "0" | "false" | "off"),
        }
    }

    pub(super) fn child_on_off(&self, local: &str) -> Option<bool> {
        self.child(local).map(Self::on_off)
    }

    pub(super) fn text_content(&self) -> String {
        let mut out = String::new();
        self.collect_text(&mut out);
        out
    }

    fn collect_text(&self, out: &mut String) {
        for node in &self.children {
            match node {
                XmlNode::Text(t) => out.push_str(t),
                XmlNode::Element(e) => e.collect_text(out),
            }
        }
    }

    /// Creates a synthetic `<w:p>` wrapper containing inline child elements of an `sdtContent`.
    pub(super) fn from_children_like(source: &Self) -> Self {
        Self {
            name: "w:p".to_owned(),
            attrs: Vec::new(),
            children: source
                .children()
                .iter()
                .filter(|node| match node {
                    XmlNode::Element(e) => e.local_name() != "pPr",
                    XmlNode::Text(_) => false,
                })
                .cloned()
                .collect(),
        }
    }
}
