const OUTLINE_LAYER: i16 = 235;
pub const HIDDEN_BY_DEFAULT: [i16; 1] = [63];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LayerStyle {
    Frame,
    Outlined,
    Dashed,
    Filled,
    Cut,
}

pub fn known() -> impl Iterator<Item = i16> {
    (1..=29).filter(|&layer| freepdk45(layer).is_some())
}

pub fn name(layer: i16) -> String {
    match freepdk45(layer) {
        Some((name, _)) => name.to_string(),
        None => format!("Layer {layer}"),
    }
}

pub fn color(layer: i16) -> Option<u32> {
    freepdk45(layer).map(|(_, color)| color)
}

pub fn style(layer: i16) -> LayerStyle {
    match layer {
        OUTLINE_LAYER => LayerStyle::Frame,
        2 | 3 => LayerStyle::Outlined,
        4..=8 => LayerStyle::Dashed,
        10 | 12 | 14 | 16 | 18 | 20 | 22 | 24 | 26 | 28 => LayerStyle::Cut,
        _ => LayerStyle::Filled,
    }
}

fn freepdk45(layer: i16) -> Option<(&'static str, u32)> {
    let info = match layer {
        1 => ("active", 0x00cc66),
        2 => ("pwell", 0xff8000),
        3 => ("nwell", 0x00cc66),
        4 => ("nimplant", 0x00cc66),
        5 => ("pimplant", 0xff8000),
        6 => ("vtg", 0x0000ff),
        7 => ("vth", 0x0000ff),
        8 => ("thkox", 0xffff00),
        9 => ("poly", 0xff0000),
        10 => ("contact", 0x802626),
        11 => ("metal1", 0x0000ff),
        12 => ("via1", 0xff00ff),
        13 => ("metal2", 0xff00ff),
        14 => ("via2", 0x39bfff),
        15 => ("metal3", 0x00ffff),
        16 => ("via3", 0xffe6bf),
        17 => ("metal4", 0xffffcc),
        18 => ("via4", 0x0000ff),
        19 => ("metal5", 0x39bfff),
        20 => ("via5", 0xffff00),
        21 => ("metal6", 0xd9cc00),
        22 => ("via6", 0xff00ff),
        23 => ("metal7", 0x00ff00),
        24 => ("via7", 0x39bfff),
        25 => ("metal8", 0xffffff),
        26 => ("via8", 0xffffcc),
        27 => ("metal9", 0xffe6bf),
        28 => ("via9", 0x0000ff),
        29 => ("metal10", 0xff8000),
        63 => ("IP", 0xddff00),
        235 => ("outline", 0xffffff),
        239 => ("comment", 0x9900e6),
        _ => return None,
    };
    Some(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_layers_use_freepdk45_names_and_colors() {
        assert_eq!((name(2).as_str(), color(2)), ("pwell", Some(0xff8000)));
        assert_eq!((name(3).as_str(), color(3)), ("nwell", Some(0x00cc66)));
        assert_eq!((name(10).as_str(), color(10)), ("contact", Some(0x802626)));
        assert_eq!((name(29).as_str(), color(29)), ("metal10", Some(0xff8000)));
    }

    #[test]
    fn layers_sharing_a_color_have_different_styles() {
        for (first, second, third) in [(1, 3, 4), (13, 2, 5)] {
            assert_eq!(style(first), LayerStyle::Filled);
            assert_eq!(style(second), LayerStyle::Outlined);
            assert_eq!(style(third), LayerStyle::Dashed);
        }
    }

    #[test]
    fn contacts_and_vias_are_drawn_on_top() {
        for layer in 1..=29 {
            let name = name(layer);
            let is_cut = name == "contact" || name.starts_with("via");
            assert_eq!(style(layer) == LayerStyle::Cut, is_cut, "{name}");
            assert!(style(layer) <= LayerStyle::Cut);
        }
    }

    #[test]
    fn unknown_layers_fall_back_to_their_number() {
        assert_eq!(name(99), "Layer 99");
        assert_eq!(color(99), None);
    }
}
