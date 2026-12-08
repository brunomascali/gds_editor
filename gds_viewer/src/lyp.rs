//! KLayout layer properties files (`.lyp`): layer names, colors and
//! visibility, keyed by GDS layer/datatype.
//!
//! ```xml
//! <layer-properties>
//!   <properties>
//!     <frame-color>#ff0000</frame-color>
//!     <fill-color>#ff0000</fill-color>
//!     <visible>true</visible>
//!     <name>metal1</name>
//!     <source>11/0@1</source>
//!   </properties>
//!   ...
//! </layer-properties>
//! ```
//!
//! A file saved with several layer tabs has `<layer-properties-tabs>` around
//! one `<layer-properties>` per tab; the tabs are merged.
//!
//! Only entries whose `source` names one concrete layer/datatype are used;
//! wildcards (`*/*@*`) and name-only sources are skipped. Groups
//! (`<group-members>`) are flattened: their members count like top-level
//! entries.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use egui::Color32;

use crate::scene::LayerKey;

/// What a `.lyp` file says about one layer. Missing values are `None`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayerProps {
    pub name: Option<String>,
    pub fill: Option<Color32>,
    pub frame: Option<Color32>,
    pub visible: bool,
}

/// A loaded `.lyp` file.
#[derive(Debug, Default)]
pub struct LayerPalette {
    /// The file it was read from.
    pub path: PathBuf,
    pub layers: BTreeMap<LayerKey, LayerProps>,
}

impl LayerPalette {
    pub fn load(path: &Path) -> Result<Self, String> {
        let xml = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let mut palette = Self::parse(&xml)?;
        palette.path = path.to_path_buf();
        Ok(palette)
    }

    pub fn parse(xml: &str) -> Result<Self, String> {
        let doc = roxmltree::Document::parse(xml).map_err(|e| format!("not valid XML: {e}"))?;
        let root = doc.root_element();
        if !matches!(root.tag_name().name(), "layer-properties" | "layer-properties-tabs") {
            return Err(format!(
                "not a KLayout layer properties file (root element is <{}>)",
                root.tag_name().name()
            ));
        }

        let mut layers = BTreeMap::new();
        for node in root.descendants().filter(|n| n.has_tag_name("properties")) {
            // Direct children only: a group's own values aren't its members'.
            let child = |tag: &str| {
                node.children()
                    .find(|c| c.has_tag_name(tag))
                    .and_then(|c| c.text())
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
            };
            let Some((key, source_name)) = child("source").and_then(parse_source) else {
                continue;
            };
            let props = LayerProps {
                name: child("name").map(str::to_owned).or(source_name),
                fill: child("fill-color").and_then(parse_color),
                frame: child("frame-color").and_then(parse_color),
                visible: child("visible") != Some("false"),
            };
            // The first entry for a layer wins, like in KLayout's layer list.
            layers.entry(key).or_insert(props);
        }
        Ok(Self { path: PathBuf::new(), layers })
    }
}

/// `"11/0@1"`, `"metal1 11/0@1"`, `"11/0"` → layer/datatype and, if given,
/// the layer name in front. `None` for wildcards or sources without numbers.
fn parse_source(source: &str) -> Option<(LayerKey, Option<String>)> {
    let mut name = None;
    for token in source.split_whitespace() {
        // Drop the layout index ("@1") and any transformation ("(r90)").
        let spec = token.split(['@', '(']).next().unwrap_or("");
        match spec.split_once('/') {
            Some((layer, datatype)) => {
                let key = LayerKey {
                    layer: layer.parse().ok()?,
                    datatype: datatype.parse().ok()?,
                };
                return Some((key, name));
            }
            None if !spec.is_empty() && !token.starts_with('@') => name = Some(spec.to_owned()),
            None => {}
        }
    }
    None
}

/// `"#rrggbb"` (also `"#aarrggbb"`, alpha ignored) → color.
fn parse_color(text: &str) -> Option<Color32> {
    let hex = text.strip_prefix('#')?;
    let rgb = match hex.len() {
        6 => hex,
        8 => &hex[2..],
        _ => return None,
    };
    let v = u32::from_str_radix(rgb, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LYP: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<layer-properties>
 <properties>
  <frame-color>#0000ff</frame-color>
  <fill-color>#8080ff</fill-color>
  <visible>true</visible>
  <name>metal1</name>
  <source>11/0@1</source>
 </properties>
 <properties>
  <frame-color>#ff0000</frame-color>
  <fill-color/>
  <visible>false</visible>
  <source>poly 9/0@1</source>
 </properties>
 <properties>
  <name>wells</name>
  <frame-color>#00ff00</frame-color>
  <source>*/*@*</source>
  <group-members>
   <frame-color>#ff00ff</frame-color>
   <properties>
    <frame-color>#ffff00</frame-color>
    <name>nwell</name>
    <source>3/0@1</source>
   </properties>
  </group-members>
 </properties>
 <properties>
  <frame-color>#123456</frame-color>
  <name>metal1 again</name>
  <source>11/0@1</source>
 </properties>
 <properties>
  <name>by name only</name>
  <source>metal5@1</source>
 </properties>
</layer-properties>"##;

    fn key(layer: i16, datatype: i16) -> LayerKey {
        LayerKey { layer, datatype }
    }

    #[test]
    fn reads_names_colors_and_visibility() {
        let p = LayerPalette::parse(LYP).unwrap();
        assert_eq!(p.layers.keys().copied().collect::<Vec<_>>(), [key(3, 0), key(9, 0), key(11, 0)]);

        let metal1 = &p.layers[&key(11, 0)]; // first entry wins over "metal1 again"
        assert_eq!(metal1.name.as_deref(), Some("metal1"));
        assert_eq!(metal1.frame, Some(Color32::from_rgb(0, 0, 255)));
        assert_eq!(metal1.fill, Some(Color32::from_rgb(0x80, 0x80, 0xff)));
        assert!(metal1.visible);

        let poly = &p.layers[&key(9, 0)];
        assert_eq!(poly.name.as_deref(), Some("poly"), "name taken from the source");
        assert_eq!(poly.fill, None, "empty fill color");
        assert!(!poly.visible);

        let nwell = &p.layers[&key(3, 0)]; // group member, with its own color
        assert_eq!(nwell.name.as_deref(), Some("nwell"));
        assert_eq!(nwell.frame, Some(Color32::from_rgb(255, 255, 0)));
    }

    #[test]
    fn source_and_color_formats() {
        assert_eq!(parse_source("11/0"), Some((key(11, 0), None)));
        assert_eq!(parse_source("11/0@2"), Some((key(11, 0), None)));
        assert_eq!(parse_source("m1 11/2@1"), Some((key(11, 2), Some("m1".into()))));
        assert_eq!(parse_source("11/0@1 (r90 *2)"), Some((key(11, 0), None)));
        assert_eq!(parse_source("*/*@*"), None);
        assert_eq!(parse_source("11/*@1"), None);
        assert_eq!(parse_source("metal1@1"), None);

        assert_eq!(parse_color("#80ff00"), Some(Color32::from_rgb(0x80, 0xff, 0)));
        assert_eq!(parse_color("#ff80ff00"), Some(Color32::from_rgb(0x80, 0xff, 0)));
        assert_eq!(parse_color("80ff00"), None);
        assert_eq!(parse_color("#zzzzzz"), None);
    }

    #[test]
    fn reads_multi_tab_files() {
        let lyp = r#"<layer-properties-tabs>
              <layer-properties>
                <properties><name>metal1.drawing - 11/0</name><frame-color>#0000ff</frame-color><source>11/0@1</source></properties>
                <name>GDS Layers</name>
              </layer-properties>
              <layer-properties>
                <properties><name>m1 again</name><source>11/0@1</source></properties>
                <properties><name>poly</name><source>9/0@1</source></properties>
              </layer-properties>
            </layer-properties-tabs>"#;
        let p = LayerPalette::parse(lyp).unwrap();
        assert_eq!(p.layers[&key(11, 0)].name.as_deref(), Some("metal1.drawing - 11/0"));
        assert_eq!(p.layers[&key(9, 0)].name.as_deref(), Some("poly"));
    }

    #[test]
    fn reads_the_freepdk45_file() {
        let p = LayerPalette::load(Path::new("testdata/FreePDK45.lyp")).unwrap();
        let metal1 = &p.layers[&key(11, 0)];
        assert_eq!(metal1.name.as_deref(), Some("metal1.drawing - 11/0"));
        assert_eq!(metal1.frame, Some(Color32::from_rgb(0, 0, 255)));
        let via1 = &p.layers[&key(12, 0)]; // different frame and fill
        assert_eq!(via1.frame, Some(Color32::from_rgb(0x33, 0x33, 0x99)));
        assert_eq!(via1.fill, Some(Color32::from_rgb(0xff, 0, 0xff)));
        assert_eq!(p.layers[&key(3, 1)].name.as_deref(), Some("metal1.LABEL"), "name from source");
        assert_eq!(p.layers[&key(19, 1)].name, None, "empty <name/>");
        assert_eq!(p.layers[&key(235, 0)].fill, None);
    }

    #[test]
    fn rejects_files_that_are_not_lyp() {
        assert!(LayerPalette::parse("<svg></svg>").unwrap_err().contains("<svg>"));
        assert!(LayerPalette::parse("not xml").is_err());
    }
}
